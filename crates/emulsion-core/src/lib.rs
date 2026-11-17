//! Film emulation core: the data model, the spectral math and the CPU
//! reference renderer.
//!
//! The chain, in the order light travels:
//!
//! 1. [`upsample`]: scene-linear RGB → a plausible spectrum.
//! 2. [`emulsion`]: a stock's datasheet → sensitivities, dyes and
//!    curves; [`structure`]: its sharpness, halation and grain.
//! 3. [`plan`]: a [`recipe`] (film, print or scan, viewing) resolved
//!    into the tables and matrices of one image.
//! 4. [`render`]: the plan executed on the CPU. It is the
//!    specification the GPU pipeline is tested against.
//! 5. [`file`](mod@file): the encoded output written as a file, a row at a
//!    time.

pub mod chart;
pub mod colorimetry;
pub mod densitometry;
pub mod emulsion;
pub mod file;
pub mod image;
pub mod library;
pub mod lut;
pub mod math;
pub mod noise;
pub mod plan;
pub mod recipe;
pub mod render;
pub mod spectrum;
pub mod stock;
pub mod structure;
pub mod table;
pub mod upsample;

pub use image::Image;
pub use library::Library;
pub use plan::{Plan, Planner};
pub use recipe::Recipe;
pub use spectrum::{Curve, Edge, Spectrum};
pub use table::Table;

/// Everything that can go wrong outside of arithmetic.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// A data file is missing, malformed or lacks something required.
    #[error("{origin}: {what}")]
    Data { origin: String, what: String },

    /// A name that is not in the library.
    #[error("unknown {kind} {name:?}")]
    Unknown { kind: &'static str, name: String },

    /// A request that the model cannot honour.
    #[error("{0}")]
    Unsupported(String),
}

impl Error {
    /// Shorthand for [`Error::Data`].
    pub fn data(origin: impl Into<String>, what: impl Into<String>) -> Self {
        Self::Data {
            origin: origin.into(),
            what: what.into(),
        }
    }
}
