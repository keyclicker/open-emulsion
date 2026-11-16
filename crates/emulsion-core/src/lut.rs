//! Uniform lookup tables: the form curves take inside the pipeline.

use crate::image::Pixel;
use crate::spectrum::{Curve, Edge};

/// Three curves sampled on one uniform grid.
///
/// The CPU reference and the GPU both evaluate curves through this
/// table with linear interpolation, so they agree exactly.
#[derive(Clone, Debug, PartialEq)]
pub struct Lut {
    /// Abscissa of the first entry.
    pub lo: f32,
    /// Abscissa of the last entry.
    pub hi: f32,
    /// One entry per grid point, a value per channel.
    pub values: Vec<Pixel>,
}

impl Lut {
    /// Entries per table.
    pub const SIZE: usize = 2048;

    /// Sample `f` on `[lo, hi]`.
    pub fn from_fn(lo: f64, hi: f64, f: impl Fn(f64) -> [f64; 3]) -> Self {
        let step = (hi - lo) / (Self::SIZE - 1) as f64;
        let values = (0..Self::SIZE)
            .map(|i| f(lo + step * i as f64).map(|v| v as f32))
            .collect();

        Self {
            lo: lo as f32,
            hi: hi as f32,
            values,
        }
    }

    /// Sample three curves on `[lo, hi]`, held flat beyond their ends.
    pub fn from_curves(curves: &[Curve; 3], lo: f64, hi: f64) -> Self {
        Self::from_fn(lo, hi, |x| {
            std::array::from_fn(|k| curves[k].eval(x, Edge::Hold))
        })
    }

    /// Channel `k` of the result is curve `k` at `x[k]`. Clamped to
    /// the table's range.
    pub fn sample(&self, x: Pixel) -> Pixel {
        let scale = (Self::SIZE - 1) as f32 / (self.hi - self.lo);

        std::array::from_fn(|k| {
            let position =
                ((x[k] - self.lo) * scale).clamp(0.0, (Self::SIZE - 1) as f32);
            let index = (position as usize).min(Self::SIZE - 2);
            let t = position - index as f32;

            let (a, b) = (self.values[index][k], self.values[index + 1][k]);
            a + t * (b - a)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_between_entries_and_clamps() {
        let lut = Lut::from_fn(0.0, 1.0, |x| [x, 2.0 * x, 1.0 - x]);

        let [a, b, c] = lut.sample([0.25, 0.5, 0.75]);
        assert!((a - 0.25).abs() < 1e-6);
        assert!((b - 1.0).abs() < 1e-6);
        assert!((c - 0.25).abs() < 1e-6);

        assert_eq!(lut.sample([-1.0, 2.0, 0.0]), [0.0, 2.0, 1.0]);
    }
}
