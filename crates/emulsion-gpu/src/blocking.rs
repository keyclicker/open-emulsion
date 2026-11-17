//! The renderer for programs that may block: every call of
//! [`crate::Renderer`], waited for.
//!
//! Not for the web, where the wait would never end.

use emulsion_core::image::Rows;
use emulsion_core::{Image, Plan};
use pollster::block_on;

use crate::{Error, Timings};

/// Executes [`Plan`]s on a GPU, a call at a time.
///
/// See [`crate::Renderer`]: every method here is its namesake there.
pub struct Renderer(crate::Renderer);

impl Renderer {
    /// A renderer on the best adapter of this machine.
    pub fn new() -> Result<Self, Error> {
        block_on(crate::Renderer::new()).map(Self)
    }

    /// The adapter in use and its backend, e.g. `llvmpipe (vulkan)`.
    pub fn adapter(&self) -> String {
        self.0.adapter()
    }

    // -----------------------------------------------------------------
    // The pipeline
    // -----------------------------------------------------------------

    /// Run the whole pipeline: scene-linear input → encoded output.
    pub fn render(&self, plan: &Plan, input: &Image) -> Result<Image, Error> {
        block_on(self.0.render(plan, input))
    }

    /// [`Renderer::render`], and how long each step took.
    pub fn render_timed(
        &self,
        plan: &Plan,
        input: &Image,
    ) -> Result<(Image, Timings), Error> {
        block_on(self.0.render_timed(plan, input))
    }

    /// [`Renderer::render_timed`] with the output handed to `rows` a
    /// row at a time, as it is read back.
    pub fn render_rows<R, E>(
        &self,
        plan: &Plan,
        input: &Image,
        rows: &mut R,
    ) -> Result<Timings, E>
    where
        R: Rows,
        E: From<Error> + From<R::Error>,
    {
        block_on(self.0.render_rows(plan, input, rows))
    }

    // -----------------------------------------------------------------
    // Single stages, for testing against the reference
    // -----------------------------------------------------------------

    /// Scene-linear RGB → exposure of the three records.
    pub fn expose(&self, plan: &Plan, input: &Image) -> Result<Image, Error> {
        block_on(self.0.expose(plan, input))
    }

    /// Light scatter in the emulsion, then halation off the base.
    pub fn scatter(
        &self,
        plan: &Plan,
        exposure: &Image,
    ) -> Result<Image, Error> {
        block_on(self.0.scatter(plan, exposure))
    }

    /// Exposure → dye amounts of the negative: the mean, without grain.
    pub fn develop(
        &self,
        plan: &Plan,
        exposure: &Image,
    ) -> Result<Image, Error> {
        block_on(self.0.develop(plan, exposure))
    }

    /// The negative's grain: the change in dye amount it makes at each
    /// pixel of `negative`. `None` if the film has none.
    pub fn grain(
        &self,
        plan: &Plan,
        negative: &Image,
    ) -> Result<Option<Image>, Error> {
        block_on(self.0.grain(plan, negative))
    }

    /// Dye amounts of the negative and their grain → encoded output
    /// RGB.
    pub fn print(
        &self,
        plan: &Plan,
        negative: &Image,
        grain: Option<&Image>,
    ) -> Result<Image, Error> {
        block_on(self.0.print(plan, negative, grain))
    }
}
