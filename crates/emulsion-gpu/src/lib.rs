//! The GPU twin of [`emulsion_core::render`]: a [`Plan`] executed in
//! WGSL compute shaders through wgpu.
//!
//! [`Renderer`] runs the four stages of the CPU reference (expose,
//! scatter, develop, print) with the same arithmetic in the same
//! order, on 32-bit float textures, and is tested against it stage by
//! stage. What differs is the last bits: a GPU fuses multiply-adds,
//! divides through reciprocals and has its own `exp`, `log` and `cos`.
//!
//! Inside:
//!
//! - `stages.rs` is the pipeline, to read next to `render.rs`;
//! - `shaders/` holds one WGSL file per pass, each naming the
//!   reference function it mirrors;
//! - `passes.rs` compiles them, `params.rs` lays out what they read;
//! - `session.rs` moves images to the GPU and back and runs passes
//!   on them, a strip of rows per submission.

mod params;
mod passes;
mod session;
mod stages;

use std::time::{Duration, Instant};

use emulsion_core::{Image, Plan};

use crate::passes::Passes;
use crate::session::{Budget, GpuImage, Session};

/// What can stop a GPU render.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// No adapter can run the pipeline.
    #[error("no usable GPU: {0}")]
    NoAdapter(String),

    /// The adapter gave no device.
    #[error("GPU device: {0}")]
    Device(#[from] wgpu::RequestDeviceError),

    /// The image does not fit a texture of this device.
    #[error(
        "an image of {width} × {height} px exceeds this GPU's \
         limit of {limit} px a side"
    )]
    TooLarge {
        width: usize,
        height: usize,
        limit: u32,
    },

    /// The device reported an error: out of memory, most likely.
    #[error("GPU: {0}")]
    Gpu(String),
}

/// Wall time of each step of a render, GPU work included.
#[derive(Clone, Copy, Debug, Default)]
pub struct Timings {
    pub upload: Duration,
    pub expose: Duration,
    pub scatter: Duration,
    pub develop: Duration,
    pub print: Duration,
    pub download: Duration,
}

impl Timings {
    /// The whole render.
    pub fn total(&self) -> Duration {
        self.upload
            + self.expose
            + self.scatter
            + self.develop
            + self.print
            + self.download
    }
}

/// Executes [`Plan`]s on a GPU.
///
/// Creating one compiles the shaders; keep it for as many renders as
/// there are. Every method gives what its namesake in
/// [`emulsion_core::render`] gives, to float precision.
pub struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    passes: Passes,
    budget: Budget,
    info: wgpu::AdapterInfo,
}

impl Renderer {
    /// A renderer on the best adapter of this machine: a discrete GPU
    /// before an integrated one before a software rasterizer.
    ///
    /// `WGPU_ADAPTER_NAME` picks an adapter by a part of its name;
    /// wgpu's other variables (`WGPU_BACKEND`, ...) apply too.
    pub fn new() -> Result<Self, Error> {
        let instance = wgpu::Instance::new(
            wgpu::InstanceDescriptor::new_without_display_handle_from_env(),
        );
        let adapter = adapter(&instance)?;

        // Every limit the adapter has: images as large as it can hold
        let request = adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("emulsion"),
            required_limits: adapter.limits(),
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            ..Default::default()
        });
        let (device, queue) = pollster::block_on(request)?;

        let passes = guarded(&device, || Ok(Passes::new(&device)))?;

        Ok(Self {
            device,
            queue,
            passes,
            budget: Budget::default(),
            info: adapter.get_info(),
        })
    }

    /// The adapter in use and its backend, e.g. `llvmpipe (vulkan)`.
    pub fn adapter(&self) -> String {
        format!("{} ({})", self.info.name, self.info.backend)
    }

    // -----------------------------------------------------------------
    // The pipeline
    // -----------------------------------------------------------------

    /// Run the whole pipeline: scene-linear input → encoded output.
    pub fn render(&self, plan: &Plan, input: &Image) -> Result<Image, Error> {
        self.render_timed(plan, input).map(|(output, _)| output)
    }

    /// [`Renderer::render`], and how long each step took.
    ///
    /// Intermediates stay on the GPU; only the output is read back.
    pub fn render_timed(
        &self,
        plan: &Plan,
        input: &Image,
    ) -> Result<(Image, Timings), Error> {
        guarded(&self.device, || {
            let mut session = self.session(input)?;
            let session = &mut session;

            let (source, upload) = timed(session, |s| s.upload(input))?;

            let (exposure, expose) =
                timed(session, |s| s.expose(plan, source))?;
            let (exposure, scatter) =
                timed(session, |s| s.scatter(plan, exposure))?;
            let (negative, develop) =
                timed(session, |s| s.develop(plan, exposure))?;
            let (output, print) = timed(session, |s| s.print(plan, negative))?;

            let (image, download) = timed(session, |s| s.download(&output))?;

            let timings = Timings {
                upload,
                expose,
                scatter,
                develop,
                print,
                download,
            };
            Ok((image?, timings))
        })
    }

    // -----------------------------------------------------------------
    // Single stages, for testing against the reference
    // -----------------------------------------------------------------

    /// Scene-linear RGB → exposure of the three records.
    pub fn expose(&self, plan: &Plan, input: &Image) -> Result<Image, Error> {
        self.stage(input, |session, image| session.expose(plan, image))
    }

    /// Light scatter in the emulsion, then halation off the base.
    pub fn scatter(
        &self,
        plan: &Plan,
        exposure: &Image,
    ) -> Result<Image, Error> {
        self.stage(exposure, |session, image| session.scatter(plan, image))
    }

    /// Exposure → dye amounts of the negative, grain included.
    pub fn develop(
        &self,
        plan: &Plan,
        exposure: &Image,
    ) -> Result<Image, Error> {
        self.stage(exposure, |session, image| session.develop(plan, image))
    }

    /// Dye amounts of the negative → encoded output RGB.
    pub fn print(&self, plan: &Plan, negative: &Image) -> Result<Image, Error> {
        self.stage(negative, |session, image| session.print(plan, image))
    }

    /// Upload `input`, run one stage on it, read the result back.
    fn stage(
        &self,
        input: &Image,
        stage: impl FnOnce(&mut Session, GpuImage) -> GpuImage,
    ) -> Result<Image, Error> {
        guarded(&self.device, || {
            let mut session = self.session(input)?;

            let source = session.upload(input);
            let output = stage(&mut session, source);

            session.download(&output)
        })
    }

    /// A session for an image the size of `input`, if the device can
    /// hold one.
    fn session(&self, input: &Image) -> Result<Session<'_>, Error> {
        let limit = self.device.limits().max_texture_dimension_2d;
        if input.width.max(input.height) > limit as usize {
            return Err(Error::TooLarge {
                width: input.width,
                height: input.height,
                limit,
            });
        }

        Ok(Session::new(
            &self.device,
            &self.queue,
            &self.passes,
            self.budget,
        ))
    }
}

/// The adapter to render on: the one `WGPU_ADAPTER_NAME` names, else
/// the first of the most capable kind.
fn adapter(instance: &wgpu::Instance) -> Result<wgpu::Adapter, Error> {
    let wanted = std::env::var("WGPU_ADAPTER_NAME")
        .ok()
        .map(|name| name.to_lowercase());
    let named = |adapter: &wgpu::Adapter| {
        let name = adapter.get_info().name.to_lowercase();
        wanted.as_ref().is_none_or(|wanted| name.contains(wanted))
    };

    // Hardware before software; unknowns in between
    let rank = |adapter: &wgpu::Adapter| match adapter.get_info().device_type {
        wgpu::DeviceType::DiscreteGpu => 0,
        wgpu::DeviceType::IntegratedGpu => 1,
        wgpu::DeviceType::Other => 2,
        wgpu::DeviceType::VirtualGpu => 3,
        wgpu::DeviceType::Cpu => 4,
    };

    let adapters = instance.enumerate_adapters(wgpu::Backends::all());
    pollster::block_on(adapters)
        .into_iter()
        .filter(usable)
        .filter(named)
        .min_by_key(rank)
        .ok_or_else(|| {
            let wanted = match &wanted {
                Some(name) => format!(" named {name:?}"),
                None => String::new(),
            };

            Error::NoAdapter(format!(
                "no adapter{wanted} with compute shaders and \
                 32-bit float storage textures"
            ))
        })
}

/// Whether an adapter can run the pipeline.
fn usable(adapter: &wgpu::Adapter) -> bool {
    let compute = adapter
        .get_downlevel_capabilities()
        .flags
        .contains(wgpu::DownlevelFlags::COMPUTE_SHADERS);

    compute && session::supports_images(adapter)
}

/// Run `work` with the device's errors (out of memory, validation,
/// internal) returned instead of panicking.
fn guarded<T>(
    device: &wgpu::Device,
    work: impl FnOnce() -> Result<T, Error>,
) -> Result<T, Error> {
    // Running out of memory invalidates what follows: it is pushed
    // first, popped last, and reported over the errors it causes
    let filters = [
        wgpu::ErrorFilter::OutOfMemory,
        wgpu::ErrorFilter::Internal,
        wgpu::ErrorFilter::Validation,
    ];
    let scopes = filters.map(|filter| device.push_error_scope(filter));

    let result = work();

    let mut caught = None;
    for scope in scopes.into_iter().rev() {
        caught = pollster::block_on(scope.pop()).or(caught);
    }

    match caught {
        Some(error) => Err(Error::Gpu(error.to_string())),
        None => result,
    }
}

/// Run `step` and wait for the GPU to finish what it submitted.
fn timed<T>(
    session: &mut Session,
    step: impl FnOnce(&mut Session) -> T,
) -> Result<(T, Duration), Error> {
    let start = Instant::now();

    let value = step(session);
    session.wait()?;

    Ok((value, start.elapsed()))
}

#[cfg(test)]
mod tests {
    use emulsion_core::colorimetry::RgbSpace;
    use emulsion_core::{Library, Recipe, chart};

    use super::*;

    /// A render in strips of a few rows, moved a few rows at a time,
    /// is the render done in one piece, bit for bit.
    #[test]
    fn strips_tile_the_image() {
        let mut renderer = match Renderer::new() {
            Ok(renderer) => renderer,
            Err(error) => return println!("skipped: {error}"),
        };

        // Pixels fine enough for every pass to run
        let mut recipe =
            Recipe::new("kodak_vision3_500t_5219", "kodak_vision_2383");
        recipe.film.format = "0.4".into();

        let srgb = RgbSpace::parse("srgb").expect("built in");
        let linear = RgbSpace::parse("linear-srgb").expect("built in");
        let input =
            chart::chart(&Library::Embedded, &linear, 93).expect("chart data");
        let plan = Plan::new(
            &Library::Embedded,
            &recipe,
            &srgb,
            &srgb,
            input.width,
            input.height,
        )
        .expect("the recipe resolves");

        let whole = renderer.render(&plan, &input).expect("renders");

        // One row of workgroups per submission, two rows per transfer
        renderer.budget = Budget {
            submit_work: 1,
            transfer_bytes: 2 * 93 * 16,
        };
        let strips = renderer.render(&plan, &input).expect("renders");

        assert!(plan.halation.is_some() && plan.grain.is_some());
        assert_eq!(whole, strips);
    }
}
