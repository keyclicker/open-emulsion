//! The engine behind the page: one scene, rendered through one recipe
//! after another.
//!
//! Nothing of the pipeline lives here. A [`Planner`] resolves the
//! recipe, and the plan is executed by `emulsion-gpu` where there is a
//! GPU, by the CPU reference where there is none.

use std::io::Write;
use std::time::Duration;

use emulsion_core::colorimetry::RgbSpace;
use emulsion_core::file::Png16;
use emulsion_core::image::Rows;
use emulsion_core::{Image, Library, Plan, Planner, Recipe, chart, render};
use emulsion_gpu::Renderer;
// `std::time::Instant` where there is one, the browser's clock where
// there is not
use web_time::Instant;

use crate::Error;
use crate::codec::{self, Decoded};

/// Colour space of everything shown: the page's canvas is sRGB.
const OUTPUT: &str = "srgb";

/// Colour space the test chart is drawn in.
const CHART: &str = "linear-srgb";

/// What executes plans.
enum Backend {
    /// The wgpu pipeline: WebGPU in a browser.
    Gpu(Renderer),
    /// The CPU reference, on one thread.
    Cpu {
        /// Why not the GPU.
        reason: String,
    },
}

/// The image being developed.
struct Scene {
    /// Scene-linear, as large as the budget it was read under let it.
    image: Image,
    /// Width and height it has in its file, pixels.
    full: (usize, usize),
    /// Colour space of `image`.
    space: RgbSpace,
    /// That space as it was spelled, e.g. `linear-srgb`.
    spelling: String,
    /// The last reduced copy asked for, and its block size.
    reduced: Option<(usize, Image)>,
}

/// What the scene is.
pub struct Shown<'a> {
    /// Width and height as developed, pixels.
    pub size: (usize, usize),
    /// Width and height in the file, pixels: larger than `size` if
    /// the pixel budget reduced it.
    pub full: (usize, usize),
    /// Colour space as it was spelled, e.g. `linear-srgb`.
    pub space: &'a str,
}

/// What a finished render was and what it took. Its pixels went to
/// the rows it was rendered into.
pub struct Render {
    /// Width and height, pixels.
    pub size: (usize, usize),
    /// µm of film per pixel.
    pub pixel_um: f64,
    /// Time to resolve the recipe.
    pub planning: Duration,
    /// Time of each step of the render, in order.
    pub steps: Vec<(&'static str, Duration)>,
}

/// One scene and the means to render it.
pub struct Engine {
    planner: Planner,
    backend: Backend,
    output: RgbSpace,
    scene: Option<Scene>,
}

impl Engine {
    /// An engine over the built-in data, rendering on the GPU if
    /// there is a usable one and `force_cpu` does not forbid it.
    pub async fn new(force_cpu: bool) -> Result<Self, Error> {
        let backend = match force_cpu {
            true => Backend::Cpu {
                reason: "asked for".into(),
            },
            false => match Renderer::new().await {
                Ok(renderer) => Backend::Gpu(renderer),
                Err(error) => Backend::Cpu {
                    reason: error.to_string(),
                },
            },
        };

        Ok(Self {
            planner: Planner::new(&Library::Embedded)?,
            backend,
            output: RgbSpace::parse(OUTPUT)?,
            scene: None,
        })
    }

    /// The library recipes are resolved in.
    pub fn library(&self) -> &Library {
        self.planner.library()
    }

    /// `"gpu"` or `"cpu"`: what renders.
    pub fn backend(&self) -> &'static str {
        match self.backend {
            Backend::Gpu(_) => "gpu",
            Backend::Cpu { .. } => "cpu",
        }
    }

    /// The GPU adapter in use, or why there is none.
    pub fn adapter(&self) -> String {
        match &self.backend {
            Backend::Gpu(renderer) => renderer.adapter(),
            Backend::Cpu { reason } => reason.clone(),
        }
    }

    // -----------------------------------------------------------------
    // The scene
    // -----------------------------------------------------------------

    /// Make the engine's own test chart the scene, `width` pixels
    /// wide.
    pub fn show_chart(&mut self, width: usize) -> Result<(), Error> {
        let space = RgbSpace::parse(CHART)?;
        let image = chart::chart(self.library(), &space, width)?;
        let full = (image.width, image.height);

        self.show(Decoded { image, full }, space, CHART);
        Ok(())
    }

    /// Make an image file the scene.
    ///
    /// `space` names the colour space the file is in; `None` leaves
    /// it to [`codec::default_space`]. `budget` is the most pixels to
    /// hold of it, 0 for all: see [`codec::reduction`].
    pub fn show_file(
        &mut self,
        bytes: &[u8],
        space: Option<&str>,
        budget: usize,
    ) -> Result<(), Error> {
        let spelling = space.unwrap_or_else(|| codec::default_space(bytes));
        let space = RgbSpace::parse(spelling)?;
        let decoded = codec::decode(bytes, &space, budget)?;

        self.show(decoded, space, spelling);
        Ok(())
    }

    /// Make pixels a browser decoded the scene: 8-bit RGBA, in the
    /// colour space of its canvas. `budget` as in
    /// [`Engine::show_file`].
    pub fn show_pixels(
        &mut self,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
        budget: usize,
    ) -> Result<(), Error> {
        let space = RgbSpace::parse(OUTPUT)?;
        let decoded = codec::from_rgba(width, height, rgba, &space, budget)?;

        self.show(decoded, space, OUTPUT);
        Ok(())
    }

    /// Replace the scene.
    fn show(&mut self, decoded: Decoded, space: RgbSpace, spelling: &str) {
        self.scene = Some(Scene {
            image: decoded.image,
            full: decoded.full,
            space,
            spelling: spelling.to_owned(),
            reduced: None,
        });
    }

    /// What the scene is: its size, the size it has in its file, and
    /// its colour space as it was spelled.
    pub fn shown(&self) -> Option<Shown<'_>> {
        self.scene.as_ref().map(|scene| Shown {
            size: (scene.image.width, scene.image.height),
            full: scene.full,
            space: &scene.spelling,
        })
    }

    // -----------------------------------------------------------------
    // Rendering
    // -----------------------------------------------------------------

    /// The scene as a display would show it with no film in between:
    /// encoded and clipped. `long_side` as in [`Engine::render`].
    pub fn before(&mut self, long_side: usize) -> Result<Image, Error> {
        let scene = self.scene.as_mut().ok_or(Error::NoScene)?;
        let encoding = self.output.encoding;

        Ok(scene
            .sized(long_side)
            .map(|rgb| rgb.map(|v| encoding.encode(v.max(0.0) as f64) as f32)))
    }

    /// Develop the scene through `recipe` into `rows`: the encoded
    /// output, a row at a time.
    ///
    /// `long_side` bounds the longer side of the result, in pixels; 0
    /// is the scene's full size. A smaller render is the same frame of
    /// film sampled coarser: its plan is resolved for its own pixels.
    ///
    /// On the GPU the output is never held whole: rows go to `rows` as
    /// they are read back. `rows`' first error stops the render.
    pub async fn render<R>(
        &mut self,
        recipe: &Recipe,
        long_side: usize,
        rows: &mut R,
    ) -> Result<Render, Error>
    where
        R: Rows,
        Error: From<R::Error>,
    {
        let scene = self.scene.as_mut().ok_or(Error::NoScene)?;
        let space = scene.space.clone();
        let input = scene.sized(long_side);

        let start = Instant::now();
        let plan = self.planner.plan(
            recipe,
            &space,
            &self.output,
            input.width,
            input.height,
        )?;
        let planning = start.elapsed();

        let steps = match &self.backend {
            Backend::Gpu(renderer) => {
                on_gpu(renderer, &plan, input, rows).await?
            }
            Backend::Cpu { .. } => on_cpu(&plan, input, rows)?,
        };

        Ok(Render {
            size: (input.width, input.height),
            pixel_um: plan.pixel_um,
            planning,
            steps,
        })
    }

    /// Develop the scene through `recipe` at full size into `file`, as
    /// a 16-bit PNG file written as the rows come: the render, and the
    /// file, flushed.
    pub async fn export<W: Write + 'static>(
        &mut self,
        recipe: &Recipe,
        file: W,
    ) -> Result<(Render, W), Error> {
        let mut png = Png16::new(file);
        let render = self.render(recipe, 0, &mut png).await?;

        Ok((render, png.finish()?))
    }
}

impl Scene {
    /// The image with its longer side at most `long_side` pixels (0:
    /// as it is), by averaging whole blocks of pixels.
    fn sized(&mut self, long_side: usize) -> &Image {
        let longer = self.image.width.max(self.image.height);
        let factor = match long_side {
            0 => 1,
            bound => longer.div_ceil(bound),
        };
        if factor <= 1 {
            return &self.image;
        }

        // Sliders ask for the same size over and over
        if self
            .reduced
            .as_ref()
            .is_none_or(|(kept, _)| *kept != factor)
        {
            self.reduced = Some((factor, self.image.downsample(factor)));
        }

        let (_, reduced) = self.reduced.as_ref().expect("just made");
        reduced
    }
}

/// Execute `plan` on the GPU, the output going to `rows`: the time of
/// each step.
async fn on_gpu<R>(
    renderer: &Renderer,
    plan: &Plan,
    input: &Image,
    rows: &mut R,
) -> Result<Vec<(&'static str, Duration)>, Error>
where
    R: Rows,
    Error: From<R::Error>,
{
    let timings = renderer.render_rows::<R, Error>(plan, input, rows).await?;

    Ok(vec![
        ("upload", timings.upload),
        ("expose", timings.expose),
        ("scatter", timings.scatter),
        ("develop", timings.develop),
        ("print", timings.print),
        // Read back and handed to `rows`
        ("output", timings.download),
    ])
}

/// Execute `plan` on the CPU reference, the output going to `rows`:
/// the time of each stage.
fn on_cpu<R>(
    plan: &Plan,
    input: &Image,
    rows: &mut R,
) -> Result<Vec<(&'static str, Duration)>, Error>
where
    R: Rows,
    Error: From<R::Error>,
{
    let mut steps = Vec::new();
    let mut since = Instant::now();
    let mut lap = |step| {
        let now = Instant::now();
        steps.push((step, now - since));
        since = now;
    };

    // Each stage takes the image before it, and lets it go
    let exposure = render::expose(plan, input);
    lap("expose");
    let exposure = render::scatter(plan, exposure);
    lap("scatter");
    let negative = render::develop(plan, exposure);
    let grain = render::grain(plan, &negative);
    lap("develop");
    let output = render::print(plan, negative, grain);
    lap("print");

    output.write_rows(rows)?;
    lap("output");

    Ok(steps)
}

#[cfg(test)]
mod tests {
    use emulsion_core::image::quantized;
    use pollster::block_on;

    use super::*;

    /// The default look, for a chart `width` pixels wide: the output
    /// gathered from its rows, and the render.
    fn develop(
        engine: &mut Engine,
        width: usize,
        long_side: usize,
    ) -> (Image, Render) {
        let recipe =
            Recipe::preset(engine.library(), "vision3_500t_2383").unwrap();
        engine.show_chart(width).unwrap();

        let mut image = Image::new(0, 0, [0.0; 3]);
        let render =
            block_on(engine.render(&recipe, long_side, &mut image)).unwrap();
        assert_eq!((image.width, image.height), render.size);

        (image, render)
    }

    /// The largest difference between two images of one size.
    fn distance(a: &Image, b: &Image) -> f32 {
        assert_eq!((a.width, a.height), (b.width, b.height));
        let pairs = a.pixels.iter().flatten().zip(b.pixels.iter().flatten());

        pairs.map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
    }

    /// The engine adds nothing to the pipeline: on the CPU its render
    /// is `render::render` of `Plan::new`, bit for bit; on a GPU, if
    /// there is one, the same to the GPU's tolerance.
    #[test]
    fn renders_what_the_reference_renders() {
        let library = Library::Embedded;
        let recipe = Recipe::preset(&library, "vision3_500t_2383").unwrap();
        let linear = RgbSpace::parse("linear-srgb").unwrap();
        let srgb = RgbSpace::parse(OUTPUT).unwrap();

        let input = chart::chart(&library, &linear, 96).unwrap();
        let plan =
            Plan::new(&library, &recipe, &linear, &srgb, 96, 64).unwrap();
        let reference = render::render(&plan, &input);

        let mut cpu = block_on(Engine::new(true)).unwrap();
        assert_eq!(cpu.backend(), "cpu");
        assert_eq!(develop(&mut cpu, 96, 0).0, reference);

        let mut gpu = block_on(Engine::new(false)).unwrap();
        if gpu.backend() == "gpu" {
            assert!(distance(&develop(&mut gpu, 96, 0).0, &reference) < 1e-3);
        }
    }

    /// A bounded render is the scene averaged in whole blocks, on a
    /// film whose pixels are as many times larger.
    #[test]
    fn reduced_renders_sample_the_same_film_coarser() {
        let mut engine = block_on(Engine::new(true)).unwrap();

        let (_, full) = develop(&mut engine, 384, 0);
        let (_, reduced) = develop(&mut engine, 384, 100);

        assert_eq!(full.size, (384, 256));
        assert_eq!(reduced.size, (96, 64));
        assert_eq!(reduced.pixel_um, 4.0 * full.pixel_um);
    }

    /// An export is the full-size render as a 16-bit PNG file, sample
    /// for sample.
    #[test]
    fn exports_are_the_render_in_sixteen_bits() {
        let mut engine = block_on(Engine::new(true)).unwrap();
        let (image, _) = develop(&mut engine, 96, 0);

        let recipe =
            Recipe::preset(engine.library(), "vision3_500t_2383").unwrap();
        let (render, file) =
            block_on(engine.export(&recipe, Vec::new())).unwrap();

        let read = image::load_from_memory(&file).unwrap().into_rgb16();
        let written: Vec<u16> = quantized(&image.pixels, 65535.0)
            .map(|v| v as u16)
            .collect();
        assert_eq!(render.size, (image.width, image.height));
        assert_eq!(read.dimensions(), (96, 64));
        assert_eq!(read.into_raw(), written);
    }

    /// Before any image, a render is an error and not a panic.
    #[test]
    fn nothing_to_develop_is_an_error() {
        let mut engine = block_on(Engine::new(true)).unwrap();
        let recipe = Recipe::new("kodak_portra_400", "kodak_vision_2383");

        assert!(matches!(
            block_on(engine.render(
                &recipe,
                0,
                &mut Image::new(0, 0, [0.0; 3])
            )),
            Err(Error::NoScene)
        ));
        assert!(matches!(engine.before(0), Err(Error::NoScene)));
    }
}
