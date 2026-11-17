//! open-emulsion for a web page: the pipeline compiled to WebAssembly,
//! behind a small JavaScript API.
//!
//! The page calls an [`Engine`]: it lists what there is to choose
//! from, takes an image, and develops it through recipes. Recipes
//! cross the boundary as text: JSON for the page's controls, TOML for
//! people and for the command line's `--recipe`.
//!
//! - `engine.rs` is the engine in plain Rust, testable natively;
//! - `catalog.rs` lists looks, stocks, formats and colour spaces;
//! - `codec.rs` decodes image files and encodes pixels;
//! - this file is the boundary: types and errors as JavaScript wants
//!   them.

mod catalog;
mod codec;
mod engine;

use std::convert::Infallible;
use std::io::{self, BufWriter, Write};

use emulsion_core::Recipe;
use wasm_bindgen::prelude::*;
use web_sys::{Blob, BlobPropertyBag};

use crate::catalog::Catalog;
use crate::codec::Rgba8;

/// Bytes handed to JavaScript at a time while a file is written.
const PART_BYTES: usize = 4 << 20;

/// What can go wrong between the page and the pipeline.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The model refused: an unknown stock, a recipe it cannot honour.
    #[error(transparent)]
    Model(#[from] emulsion_core::Error),

    /// The GPU failed mid-render.
    #[error(transparent)]
    Gpu(#[from] emulsion_gpu::Error),

    /// An image file that cannot be read.
    #[error("image: {0}")]
    Image(#[from] image::ImageError),

    /// A picture that cannot be written as a PNG file.
    #[error("PNG: {0}")]
    Png(#[from] png::EncodingError),

    /// Recipe JSON that is not a recipe.
    #[error("recipe: {0}")]
    Recipe(#[from] serde_json::Error),

    /// Pixels handed over with a size they do not fill.
    #[error("pixel data does not match its width and height")]
    Pixels,

    /// A render asked for before any image was shown.
    #[error("no image to develop yet")]
    NoScene,

    /// The browser refused to make a file of bytes it was given.
    #[error("browser: {0}")]
    Browser(String),
}

/// What cannot go wrong, for rows that cannot fail.
impl From<Infallible> for Error {
    fn from(never: Infallible) -> Self {
        match never {}
    }
}

/// A picture for the page, and what it took to make.
#[wasm_bindgen(getter_with_clone)]
pub struct Frame {
    /// Width, pixels.
    pub width: u32,
    /// Height, pixels.
    pub height: u32,
    /// µm of film one pixel covers; 0 for a picture no film made.
    pub pixel_um: f64,
    /// Milliseconds spent resolving the recipe.
    pub plan_ms: f64,
    /// Milliseconds spent rendering.
    pub render_ms: f64,
    /// The render's steps and their milliseconds, e.g.
    /// `expose 3 · scatter 40`.
    pub steps: String,
    /// The picture. See [`Frame::data`].
    #[wasm_bindgen(skip)]
    pub data: Picture,
}

/// What a [`Frame`] carries.
pub enum Picture {
    /// RGBA bytes, row by row, for a canvas.
    Pixels(Vec<u8>),
    /// A file, already in JavaScript's memory.
    File(Blob),
}

#[wasm_bindgen]
impl Frame {
    /// The picture, moved out: the frame is spent. Pixels come as a
    /// `Uint8Array` of RGBA bytes, a file as a `Blob`.
    pub fn data(self) -> JsValue {
        match self.data {
            Picture::Pixels(rgba) => js_sys::Uint8Array::from(&rgba[..]).into(),
            Picture::File(blob) => blob.into(),
        }
    }
}

impl Frame {
    /// A `width × height` picture that took no rendering.
    fn still((width, height): (usize, usize), data: Picture) -> Self {
        Self {
            width: width as u32,
            height: height as u32,
            pixel_um: 0.0,
            plan_ms: 0.0,
            render_ms: 0.0,
            steps: String::new(),
            data,
        }
    }

    /// A render, with its picture encoded as `data`.
    fn rendered(render: &engine::Render, data: Picture) -> Self {
        let ms = |time: &std::time::Duration| time.as_secs_f64() * 1e3;
        let steps: Vec<String> = render
            .steps
            .iter()
            .map(|(step, time)| format!("{step} {:.0}", ms(time)))
            .collect();

        Self {
            pixel_um: render.pixel_um,
            plan_ms: ms(&render.planning),
            render_ms: render.steps.iter().map(|(_, time)| ms(time)).sum(),
            steps: steps.join(" · "),
            ..Self::still(render.size, data)
        }
    }
}

/// Size and colour space of the image being developed.
#[wasm_bindgen(getter_with_clone)]
pub struct Scene {
    /// Width, pixels.
    pub width: u32,
    /// Height, pixels.
    pub height: u32,
    /// Width it has in its file: more than `width` if the pixel
    /// budget reduced it.
    pub full_width: u32,
    /// Height it has in its file.
    pub full_height: u32,
    /// The colour space it was read in, e.g. `linear-srgb`.
    pub space: String,
}

/// The pipeline, for JavaScript.
///
/// One call at a time: a render borrows the engine until its promise
/// settles.
#[wasm_bindgen]
pub struct Engine(engine::Engine);

#[wasm_bindgen]
impl Engine {
    /// Start an engine: on WebGPU if the browser has a usable adapter
    /// and `force_cpu` is false, else on the CPU reference.
    pub async fn create(force_cpu: bool) -> Result<Engine, JsError> {
        console_error_panic_hook::set_once();

        Ok(Self(engine::Engine::new(force_cpu).await?))
    }

    /// `"gpu"` or `"cpu"`: what renders.
    pub fn backend(&self) -> String {
        self.0.backend().into()
    }

    /// The GPU adapter in use, or why there is none.
    pub fn adapter(&self) -> String {
        self.0.adapter()
    }

    // -----------------------------------------------------------------
    // Recipes
    // -----------------------------------------------------------------

    /// Presets with their recipes, stocks, formats, colour spaces
    /// and the recipe defaults, as JSON. See [`Catalog`].
    pub fn catalog(&self) -> Result<String, JsError> {
        let catalog = Catalog::new(self.0.library())?;

        Ok(serde_json::to_string(&catalog).map_err(Error::Recipe)?)
    }

    /// Recipe JSON → the TOML `emulsion render --recipe` reads.
    pub fn recipe_toml(&self, recipe: &str) -> Result<String, JsError> {
        Ok(parse(recipe)?.to_toml())
    }

    /// Recipe TOML → JSON, every field written out.
    pub fn recipe_json(&self, toml: &str) -> Result<String, JsError> {
        let recipe = Recipe::parse("recipe", toml).map_err(Error::Model)?;

        Ok(json(&recipe)?)
    }

    // -----------------------------------------------------------------
    // The scene
    // -----------------------------------------------------------------

    /// Develop the engine's own scene-linear test chart from now on,
    /// `width` pixels wide.
    pub fn show_chart(&mut self, width: u32) -> Result<Scene, JsError> {
        self.0.show_chart(width as usize)?;

        Ok(self.scene()?)
    }

    /// Develop this image file from now on: PNG, JPEG, TIFF or
    /// OpenEXR.
    ///
    /// `space` names its colour space (`srgb`, `linear-rec2020`, ...);
    /// empty picks sRGB, or linear sRGB for OpenEXR. `budget` is the
    /// most pixels to hold, 0 for all: a larger image is averaged in
    /// whole blocks until it fits.
    pub fn show_file(
        &mut self,
        bytes: &[u8],
        space: &str,
        budget: u32,
    ) -> Result<Scene, JsError> {
        let space = Some(space).filter(|name| !name.is_empty());
        self.0.show_file(bytes, space, budget as usize)?;

        Ok(self.scene()?)
    }

    /// Develop these pixels from now on: 8-bit sRGB RGBA, row by
    /// row, as a canvas gives them. For the formats the browser can
    /// decode and [`Engine::show_file`] cannot. `budget` as there.
    pub fn show_pixels(
        &mut self,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
        budget: u32,
    ) -> Result<Scene, JsError> {
        self.0.show_pixels(width, height, rgba, budget as usize)?;

        Ok(self.scene()?)
    }

    /// The scene just shown, for JavaScript.
    fn scene(&self) -> Result<Scene, Error> {
        let shown = self.0.shown().ok_or(Error::NoScene)?;

        Ok(Scene {
            width: shown.size.0 as u32,
            height: shown.size.1 as u32,
            full_width: shown.full.0 as u32,
            full_height: shown.full.1 as u32,
            space: shown.space.to_owned(),
        })
    }

    // -----------------------------------------------------------------
    // Pictures
    // -----------------------------------------------------------------

    /// The scene with no film in between, as RGBA. `long_side` as in
    /// [`Engine::render`].
    pub fn before(&mut self, long_side: u32) -> Result<Frame, JsError> {
        let image = self.0.before(long_side as usize)?;

        let mut canvas = Rgba8::default();
        image.write_rows(&mut canvas).map_err(Error::from)?;

        let size = (image.width, image.height);
        Ok(Frame::still(size, Picture::Pixels(canvas.0)))
    }

    /// Develop the scene through `recipe` (JSON), as RGBA.
    ///
    /// `long_side` bounds the longer side of the picture, in pixels; 0
    /// is the scene's full size.
    pub async fn render(
        &mut self,
        recipe: &str,
        long_side: u32,
    ) -> Result<Frame, JsError> {
        let recipe = parse(recipe)?;

        let mut canvas = Rgba8::default();
        let render = self
            .0
            .render(&recipe, long_side as usize, &mut canvas)
            .await?;

        Ok(Frame::rendered(&render, Picture::Pixels(canvas.0)))
    }

    /// Develop the scene through `recipe` (JSON) at full size, as a
    /// 16-bit PNG file.
    ///
    /// The file is written as the render's rows come, straight into
    /// JavaScript: neither the picture nor the file is ever held whole
    /// here, where memory once taken is never given back.
    pub async fn export(&mut self, recipe: &str) -> Result<Frame, JsError> {
        let file = BufWriter::with_capacity(PART_BYTES, Parts::default());
        let (render, file) = self.0.export(&parse(recipe)?, file).await?;

        // Flushed by the export: nothing left to fail
        let parts = file
            .into_inner()
            .map_err(|error| Error::Png(error.into_error().into()))?;
        let blob = parts.blob("image/png")?;

        Ok(Frame::rendered(&render, Picture::File(blob)))
    }
}

/// Bytes written straight into JavaScript, a part per write.
#[derive(Default)]
struct Parts(js_sys::Array);

impl Parts {
    /// The parts as one file of MIME type `kind`.
    fn blob(&self, kind: &str) -> Result<Blob, Error> {
        let options = BlobPropertyBag::new();
        options.set_type(kind);

        Blob::new_with_u8_array_sequence_and_options(&self.0, &options)
            .map_err(|refusal| Error::Browser(format!("{refusal:?}")))
    }
}

impl Write for Parts {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.push(&js_sys::Uint8Array::from(bytes));

        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Recipe JSON → a recipe.
fn parse(recipe: &str) -> Result<Recipe, Error> {
    Ok(serde_json::from_str(recipe)?)
}

/// A recipe → JSON.
fn json(recipe: &Recipe) -> Result<String, Error> {
    Ok(serde_json::to_string(recipe)?)
}
