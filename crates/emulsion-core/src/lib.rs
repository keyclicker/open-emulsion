//! Film emulation core: the data model, the spectral math and the CPU
//! reference renderer.
//!
//! The chain, in the order light travels:
//!
//! 1. [`upsample`]: scene-linear RGB → a plausible spectrum.
//! 2. [`film`]: spectrum → layer exposures → dye amounts (negative).
//! 3. [`print`]: negative transmittance → printing densities → a print
//!    film or paper, or a scanner and its inversion.
//! 4. [`colorimetry`]: the print's spectrum under a viewing light →
//!    display RGB.
//!
//! [`render`] runs the chain on an image, on the CPU. It is the
//! specification the GPU pipeline is tested against.

pub mod colorimetry;
pub mod densitometry;
pub mod library;
pub mod math;
pub mod spectrum;
pub mod stock;
pub mod table;
pub mod upsample;

pub use library::Library;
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
