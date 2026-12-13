//! What the shaders read from buffers, laid out as WGSL lays it out.
//!
//! Every struct here is the `Params` of the shader of the same name:
//! same fields, same order, padded by hand to WGSL's alignment (a
//! `vec4` or a [`Matrix`] starts on 16 bytes) and to a whole number of
//! 16-byte rows.

use bytemuck::{Pod, Zeroable};
use emulsion_core::colorimetry::Encoding;
use emulsion_core::image::Pixel;
use emulsion_core::lut::Lut;
use emulsion_core::plan::{self, Bands, Layers, Plan, Positive};
use emulsion_core::spectrum::BANDS;

/// A `vec4<f32>`: a pixel or a channel triple, `w` unused.
pub type Vec4 = [f32; 4];

/// A 3×3 matrix by rows, each padded to a `vec4`.
pub type Matrix = [Vec4; 3];

/// `Encoding::Linear` in `print.wgsl`.
pub const ENCODING_LINEAR: u32 = 0;

/// `Encoding::Srgb` in `print.wgsl`.
pub const ENCODING_SRGB: u32 = 1;

/// `Encoding::Gamma` in `print.wgsl`.
pub const ENCODING_GAMMA: u32 = 2;

/// `render::see`, `respond` and `view` in one pass of `print.wgsl`.
pub const STAGE_ALL: u32 = 0;

/// `render::see` alone.
pub const STAGE_SEE: u32 = 1;

/// `render::respond` alone.
pub const STAGE_RESPOND: u32 = 2;

/// `render::view` alone.
pub const STAGE_VIEW: u32 = 3;

/// A channel triple as a `vec4`.
pub fn vec4(pixel: Pixel) -> Vec4 {
    [pixel[0], pixel[1], pixel[2], 0.0]
}

/// Channel triples as an `array<vec4<f32>>`.
pub fn vec4s(pixels: &[Pixel]) -> Vec<Vec4> {
    pixels.iter().copied().map(vec4).collect()
}

/// A plan's matrix as the shaders' `Matrix`.
pub fn matrix(m: &plan::Matrix) -> Matrix {
    m.map(vec4)
}

/// A table as `lut.wgsl`'s `Lut`: a header row, then the entries.
pub fn lut(lut: &Lut) -> Vec<Vec4> {
    // The reference computes the scale in f32; so must this
    let scale = (Lut::SIZE - 1) as f32 / (lut.hi - lut.lo);

    let mut rows = vec![[lut.lo, scale, 0.0, 0.0]];
    rows.extend(vec4s(&lut.values));
    rows
}

// ---------------------------------------------------------------------
// Exposure and optics
// ---------------------------------------------------------------------

/// `expose.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Expose {
    pub input_to_xyz: Matrix,
}

/// `blur.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Blur {
    pub gain: Vec4,
    pub direction: [i32; 2],
    pub radius: i32,
    pub accumulate: u32,
}

/// `downsample.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Downsample {
    pub factor: u32,
    pub pad: [u32; 3],
}

/// `convolve.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Convolve {
    pub radius: i32,
    pub pad: [u32; 3],
}

/// `halate.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Halate {
    pub strength: Vec4,
    pub factor: u32,
    pub pad: [u32; 3],
}

// ---------------------------------------------------------------------
// Development
// ---------------------------------------------------------------------

/// `develop.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Develop {
    pub inhibition: Matrix,
    pub inhibited: u32,
    pub pad: [u32; 3],
}

/// `noise.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Noise {
    pub seed: u32,
    pub first: u32,
    pub pad: [u32; 2],
}

/// `grain.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Grain {
    pub accumulate: u32,
    pub gain: f32,
    pub pad: [u32; 2],
}

// ---------------------------------------------------------------------
// Negative → positive
// ---------------------------------------------------------------------

/// One wavelength of a dye stack and of what looks at it.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Band {
    /// Density per unit of cyan, magenta, yellow, then the density
    /// with no dye formed.
    pub dyes: Vec4,
    /// Weight of this wavelength in each of the three channel sums.
    pub weights: Vec4,
}

/// A dye stack under the three channels that look at it.
pub type Stack = [Band; BANDS];

/// `print.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Print {
    pub to_rgb: Matrix,
    pub flare: f32,
    pub direct: u32,
    pub encoding: u32,
    pub exponent: f32,
    /// One of the `STAGE_*` constants.
    pub stage: u32,
    pub grained: u32,
    pub writes_grain: u32,
    pub pad: u32,
    /// The negative, then the print.
    pub stacks: [Stack; 2],
}

impl Print {
    /// Step `stage` (a `STAGE_*` constant) of the positive of `plan`,
    /// on an image with grain if `grained`; writing what the step makes
    /// of the grain, not of the mean, if `writes_grain`.
    pub fn new(
        plan: &Plan,
        stage: u32,
        grained: bool,
        writes_grain: bool,
    ) -> Self {
        let negative = stack(&plan.negative, &plan.transfer);

        let (to_rgb, flare, direct, positive) = match &plan.positive {
            Positive::Direct { to_rgb } => (to_rgb, 0.0, 1, Zeroable::zeroed()),
            Positive::Print {
                layers,
                view,
                to_rgb,
                flare,
            } => (to_rgb, *flare, 0, stack(layers, view)),
        };

        // The reference raises to these powers in f64; f32 is what
        // the shader has
        let (encoding, exponent) = match plan.encoding {
            Encoding::Linear => (ENCODING_LINEAR, 1.0),
            Encoding::Srgb => (ENCODING_SRGB, 1.0 / 2.4),
            Encoding::Gamma(gamma) => (ENCODING_GAMMA, 1.0 / gamma),
        };

        Self {
            to_rgb: matrix(to_rgb),
            flare,
            direct,
            encoding,
            exponent: exponent as f32,
            stage,
            grained: grained as u32,
            writes_grain: writes_grain as u32,
            pad: 0,
            stacks: [negative, positive],
        }
    }
}

/// Dyes and the weights of what looks at them, wavelength by
/// wavelength.
fn stack(layers: &Layers, weights: &[Bands; 3]) -> Stack {
    std::array::from_fn(|i| Band {
        dyes: [
            layers.dyes[0][i],
            layers.dyes[1][i],
            layers.dyes[2][i],
            layers.dmin[i],
        ],
        weights: [weights[0][i], weights[1][i], weights[2][i], 0.0],
    })
}
