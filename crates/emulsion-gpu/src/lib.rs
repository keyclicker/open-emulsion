//! The GPU twin of [`emulsion_core::render`]: a [`Plan`] executed in
//! WGSL compute shaders through wgpu.
//!
//! [`Renderer`] runs the stages of the CPU reference (expose,
//! scatter, develop, grain, print) with the same arithmetic in the same
//! order, on 32-bit float textures, and is tested against it stage by
//! stage. What differs is the last bits: a GPU fuses multiply-adds,
//! divides through reciprocals and has its own `exp`, `log` and `cos`.
//!
//! [`Renderer`] is async, because a browser's GPU answers only between
//! tasks and nothing there may block. Programs that may block use
//! [`blocking::Renderer`]: the same renderer, each call waited for.
//!
//! Inside:
//!
//! - `stages.rs` is the pipeline, to read next to `render.rs`;
//! - `shaders/` holds one WGSL file per pass, each naming the
//!   reference function it mirrors;
//! - `passes.rs` compiles them, `params.rs` lays out what they read;
//! - `session.rs` moves images to the GPU and back and runs passes
//!   on them, a strip of rows per submission.

#[cfg(not(target_family = "wasm"))]
pub mod blocking;
mod params;
mod passes;
mod session;
mod stages;

use std::convert::Infallible;
use std::future::Future;
use std::time::Duration;

use emulsion_core::image::Rows;
use emulsion_core::{Image, Plan};
// `std::time::Instant` where there is one, the browser's clock where
// there is not
use web_time::Instant;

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

/// What cannot go wrong, for rows that cannot fail.
impl From<Infallible> for Error {
    fn from(never: Infallible) -> Self {
        match never {}
    }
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
    /// wgpu's other variables (`WGPU_BACKEND`, ...) apply too. A
    /// browser has one adapter to offer, and no environment.
    pub async fn new() -> Result<Self, Error> {
        let instance = wgpu::Instance::new(
            wgpu::InstanceDescriptor::new_without_display_handle_from_env(),
        );
        let adapter = adapter(&instance).await?;

        // Every limit the adapter has: images as large as it can hold
        let request = adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("emulsion"),
            required_limits: adapter.limits(),
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            ..Default::default()
        });
        let (device, queue) = request.await?;

        let passes =
            guarded(&device, async { Ok::<_, Error>(Passes::new(&device)) })
                .await?;

        Ok(Self {
            device,
            queue,
            passes,
            budget: Budget::default(),
            info: adapter.get_info(),
        })
    }

    /// The adapter in use and its backend, e.g. `llvmpipe (vulkan)`.
    /// A browser may keep the name to itself: then the backend alone.
    pub fn adapter(&self) -> String {
        match self.info.name.as_str() {
            "" => self.info.backend.to_string(),
            name => format!("{name} ({})", self.info.backend),
        }
    }

    // -----------------------------------------------------------------
    // The pipeline
    // -----------------------------------------------------------------

    /// Run the whole pipeline: scene-linear input → encoded output.
    pub async fn render(
        &self,
        plan: &Plan,
        input: &Image,
    ) -> Result<Image, Error> {
        let (output, _) = self.render_timed(plan, input).await?;

        Ok(output)
    }

    /// [`Renderer::render`], and how long each step took.
    ///
    /// Intermediates stay on the GPU; only the output is read back.
    pub async fn render_timed(
        &self,
        plan: &Plan,
        input: &Image,
    ) -> Result<(Image, Timings), Error> {
        self.pipeline(plan, input, async |session, output| {
            session.download(output).await
        })
        .await
    }

    /// [`Renderer::render_timed`] with the output handed to `rows` a
    /// row at a time as it is read back: the output is never held whole
    /// on this side. `rows`' first error stops the render.
    ///
    /// The `download` step includes the time `rows` takes.
    pub async fn render_rows<R, E>(
        &self,
        plan: &Plan,
        input: &Image,
        rows: &mut R,
    ) -> Result<Timings, E>
    where
        R: Rows,
        E: From<Error> + From<R::Error>,
    {
        let read = async |session: &Session<'_>, output: &GpuImage<'_>| {
            session.read_rows::<R, E>(output, rows).await
        };
        let ((), timings) = self.pipeline(plan, input, read).await?;

        Ok(timings)
    }

    /// Run the whole pipeline on `input` and `read` its output off the
    /// GPU, timing each step.
    async fn pipeline<T, E: From<Error>>(
        &self,
        plan: &Plan,
        input: &Image,
        read: impl AsyncFnOnce(&Session<'_>, &GpuImage<'_>) -> Result<T, E>,
    ) -> Result<(T, Timings), E> {
        let work = async {
            let session = self.session(input)?;
            let mut clock = Stopwatch::start();

            let source = session.upload(input);
            let upload = clock.lap(&session).await?;

            let exposure = session.expose(plan, source);
            let expose = clock.lap(&session).await?;

            let exposure = session.scatter(plan, exposure);
            let scatter = clock.lap(&session).await?;

            let negative = session.develop(plan, exposure);
            let grain = session.grain(plan, &negative);
            let develop = clock.lap(&session).await?;

            let output = session.print(plan, negative, grain);
            let print = clock.lap(&session).await?;

            let value = read(&session, &output).await?;
            let download = clock.lap(&session).await?;

            let timings = Timings {
                upload,
                expose,
                scatter,
                develop,
                print,
                download,
            };
            Ok((value, timings))
        };

        guarded(&self.device, work).await
    }

    // -----------------------------------------------------------------
    // Single stages, for testing against the reference
    // -----------------------------------------------------------------

    /// Scene-linear RGB → exposure of the three records.
    pub async fn expose(
        &self,
        plan: &Plan,
        input: &Image,
    ) -> Result<Image, Error> {
        self.stage([input], |session, [image]| session.expose(plan, image))
            .await
    }

    /// Light scatter in the emulsion, then halation off the base.
    pub async fn scatter(
        &self,
        plan: &Plan,
        exposure: &Image,
    ) -> Result<Image, Error> {
        self.stage([exposure], |session, [image]| session.scatter(plan, image))
            .await
    }

    /// Exposure → dye amounts of the negative: the mean, without grain.
    pub async fn develop(
        &self,
        plan: &Plan,
        exposure: &Image,
    ) -> Result<Image, Error> {
        self.stage([exposure], |session, [image]| session.develop(plan, image))
            .await
    }

    /// The negative's grain: the change in dye amount it makes at each
    /// pixel of `negative`. `None` if the film has none.
    pub async fn grain(
        &self,
        plan: &Plan,
        negative: &Image,
    ) -> Result<Option<Image>, Error> {
        if plan.grain.is_none() {
            return Ok(None);
        }

        let grain = self.stage([negative], |session, [negative]| {
            let grain = session.grain(plan, &negative).expect("it has grain");

            session.recycle(negative);
            grain
        });
        grain.await.map(Some)
    }

    /// Dye amounts of the negative and their grain → encoded output
    /// RGB.
    pub async fn print(
        &self,
        plan: &Plan,
        negative: &Image,
        grain: Option<&Image>,
    ) -> Result<Image, Error> {
        match grain {
            None => {
                self.stage([negative], |session, [negative]| {
                    session.print(plan, negative, None)
                })
                .await
            }
            Some(grain) => {
                self.stage([negative, grain], |session, [negative, grain]| {
                    session.print(plan, negative, Some(grain))
                })
                .await
            }
        }
    }

    /// Upload `inputs`, run one stage on them, read the result back.
    async fn stage<const N: usize>(
        &self,
        inputs: [&Image; N],
        stage: impl for<'s> FnOnce(&'s Session, [GpuImage<'s>; N]) -> GpuImage<'s>,
    ) -> Result<Image, Error> {
        let work = async {
            let session = self.session(inputs[0])?;

            let sources = inputs.map(|input| session.upload(input));
            let output = stage(&session, sources);

            session.download(&output).await
        };

        guarded(&self.device, work).await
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
async fn adapter(instance: &wgpu::Instance) -> Result<wgpu::Adapter, Error> {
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

    let adapters = instance.enumerate_adapters(wgpu::Backends::all()).await;
    adapters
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
/// internal) returned instead of panicking: as an [`Error`], into
/// whatever error `work` has.
async fn guarded<T, E: From<Error>>(
    device: &wgpu::Device,
    work: impl Future<Output = Result<T, E>>,
) -> Result<T, E> {
    // Running out of memory invalidates what follows: it is pushed
    // first, popped last, and reported over the errors it causes
    let filters = [
        wgpu::ErrorFilter::OutOfMemory,
        wgpu::ErrorFilter::Internal,
        wgpu::ErrorFilter::Validation,
    ];
    let mut scopes = filters.map(|filter| device.push_error_scope(filter));

    // Scopes must be popped last first, and an array drops first first:
    // reversed, a render dropped mid-flight pops them as it should
    scopes.reverse();

    let result = work.await;

    let mut caught = None;
    for errors in scopes.map(wgpu::ErrorScopeGuard::pop) {
        caught = errors.await.or(caught);
    }

    match caught {
        Some(error) => Err(Error::Gpu(error.to_string()).into()),
        None => result,
    }
}

/// Times the steps of a render, GPU work included.
struct Stopwatch {
    /// When the step being timed began.
    since: Instant,
}

impl Stopwatch {
    /// A stopwatch running from now.
    fn start() -> Self {
        Self {
            since: Instant::now(),
        }
    }

    /// Wait for the GPU to finish what `session` submitted: the time
    /// since the previous lap.
    async fn lap(&mut self, session: &Session<'_>) -> Result<Duration, Error> {
        session.wait().await?;

        let now = Instant::now();
        let lap = now - self.since;
        self.since = now;

        Ok(lap)
    }
}

#[cfg(test)]
mod tests {
    use emulsion_core::colorimetry::RgbSpace;
    use emulsion_core::image::Pixel;
    use emulsion_core::{Library, Recipe, chart};

    use std::task::{Context, Waker};

    use super::*;
    use crate::session::TEXEL_BYTES;

    /// A render in strips of a few rows, moved a few rows at a time,
    /// is the render done in one piece, bit for bit.
    #[test]
    fn strips_tile_the_image() {
        let mut renderer = match pollster::block_on(Renderer::new()) {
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

        let render = |renderer: &Renderer| {
            pollster::block_on(renderer.render(&plan, &input))
        };
        let whole = render(&renderer).expect("renders");

        // One row of workgroups per submission; three rows, padded to
        // the copy alignment, per transfer, the last strip short
        let padded = (input.width as u64 * TEXEL_BYTES)
            .next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as u64);
        renderer.budget = Budget {
            submit_work: 1,
            transfer_bytes: 3 * padded,
        };
        assert_ne!(input.height % 3, 0);
        let strips = render(&renderer).expect("renders");

        // Read back a row at a time, in the same strips
        let mut gathered = Image::new(0, 0, [0.0; 3]);
        let read =
            renderer.render_rows::<_, Error>(&plan, &input, &mut gathered);
        pollster::block_on(read).expect("renders");

        // Rows that fail in the second strip stop the render, and the
        // renderer renders as before after it
        let mut failing = Failing { rows: 0, fail: 5 };
        let read =
            renderer.render_rows::<_, Error>(&plan, &input, &mut failing);
        let stopped = pollster::block_on(read);
        let again = render(&renderer).expect("renders");

        assert!(plan.halation.is_some() && plan.grain.is_some());
        assert_eq!(whole, strips);
        assert_eq!(whole, gathered);
        assert!(stopped.is_err() && failing.rows == failing.fail);
        assert_eq!(whole, again);
    }

    /// A render dropped mid-flight leaves the device's error scopes as
    /// they were: its own go, last first.
    #[test]
    fn a_dropped_render_pops_its_scopes() {
        let renderer = match pollster::block_on(Renderer::new()) {
            Ok(renderer) => renderer,
            Err(error) => return println!("skipped: {error}"),
        };

        let never = std::future::pending::<Result<(), Error>>();
        let mut render = Box::pin(guarded(&renderer.device, never));
        let mut context = Context::from_waker(Waker::noop());
        assert!(render.as_mut().poll(&mut context).is_pending());
        drop(render);

        let scope = renderer
            .device
            .push_error_scope(wgpu::ErrorFilter::Validation);
        assert!(pollster::block_on(scope.pop()).is_none());
    }

    /// Rows that fail at the `fail`-th.
    struct Failing {
        rows: usize,
        fail: usize,
    }

    impl Rows for Failing {
        type Error = Error;

        fn start(&mut self, _: usize, _: usize) -> Result<(), Error> {
            Ok(())
        }

        fn row(&mut self, _: &[Pixel]) -> Result<(), Error> {
            self.rows += 1;

            match self.rows == self.fail {
                true => Err(Error::Gpu("no room for the row".into())),
                false => Ok(()),
            }
        }
    }
}
