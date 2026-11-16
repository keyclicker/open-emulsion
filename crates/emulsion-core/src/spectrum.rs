//! The spectral grid and the two shapes data comes in.
//!
//! [`Curve`] is tabulated data as published: any abscissa, any step.
//! [`Spectrum`] is the same quantity on the engine's fixed wavelength
//! grid, which is what every integral in the model runs over.

use std::ops::{Add, Index, IndexMut, Mul, Sub};

/// First band centre, nm.
pub const LAMBDA_MIN: f64 = 360.0;

/// Band width, nm.
pub const LAMBDA_STEP: f64 = 5.0;

/// Number of bands: 360..=780 nm.
pub const BANDS: usize = 85;

/// Wavelength of band `i`, nm.
pub fn wavelength(i: usize) -> f64 {
    LAMBDA_MIN + LAMBDA_STEP * i as f64
}

// ---------------------------------------------------------------------
// Curve
// ---------------------------------------------------------------------

/// What a [`Curve`] returns outside its tabulated range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edge {
    /// Repeat the end value.
    Hold,
    /// Zero.
    Zero,
    /// Continue the end slope, but only where it moves the curve down:
    /// a falling edge keeps falling, a rising one is held. For log
    /// sensitivities, which are cut by the plot frame mid-fall.
    Fall,
    /// Continue the end slope.
    Slope,
}

/// Tabulated `y(x)`: strictly increasing `x`, linear in between.
#[derive(Clone, Debug, PartialEq)]
pub struct Curve {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
}

impl Curve {
    /// Build from points, dropping non-finite ones.
    ///
    /// # Panics
    ///
    /// If fewer than two points remain or `x` is not increasing.
    pub fn new(points: impl IntoIterator<Item = (f64, f64)>) -> Self {
        let (x, y): (Vec<_>, Vec<_>) = points
            .into_iter()
            .filter(|(x, y)| x.is_finite() && y.is_finite())
            .unzip();

        assert!(x.len() >= 2, "a curve needs two points");
        assert!(x.windows(2).all(|w| w[0] < w[1]), "x must increase");

        Self { x, y }
    }

    /// Sample `f` at `n` evenly spaced points of `[lo, hi]`.
    pub fn from_fn(lo: f64, hi: f64, n: usize, f: impl Fn(f64) -> f64) -> Self {
        let step = (hi - lo) / (n - 1) as f64;
        Self::new((0..n).map(|i| {
            let x = lo + step * i as f64;
            (x, f(x))
        }))
    }

    /// First tabulated abscissa.
    pub fn lo(&self) -> f64 {
        self.x[0]
    }

    /// Last tabulated abscissa.
    pub fn hi(&self) -> f64 {
        self.x[self.x.len() - 1]
    }

    /// Value at `x`, with `edge` deciding what happens out of range.
    pub fn eval(&self, x: f64, edge: Edge) -> f64 {
        let n = self.x.len();

        if x < self.x[0] || x > self.x[n - 1] {
            let (i, j) = if x < self.x[0] {
                (0, 1)
            } else {
                (n - 1, n - 2)
            };
            let slope = (self.y[j] - self.y[i]) / (self.x[j] - self.x[i]);
            let linear = self.y[i] + slope * (x - self.x[i]);

            return match edge {
                Edge::Hold => self.y[i],
                Edge::Zero => 0.0,
                Edge::Slope => linear,
                Edge::Fall => linear.min(self.y[i]),
            };
        }

        // Last interval whose left end is <= x
        let i = self.x.partition_point(|&v| v <= x).clamp(1, n - 1) - 1;
        let t = (x - self.x[i]) / (self.x[i + 1] - self.x[i]);

        self.y[i] + t * (self.y[i + 1] - self.y[i])
    }

    /// Slope at `x` (of the segment containing it, end segments held).
    pub fn slope(&self, x: f64) -> f64 {
        let n = self.x.len();
        let i = self.x.partition_point(|&v| v <= x).clamp(1, n - 1) - 1;

        (self.y[i + 1] - self.y[i]) / (self.x[i + 1] - self.x[i])
    }

    /// The same curve with `f` applied to every ordinate.
    pub fn map(&self, f: impl Fn(f64) -> f64) -> Self {
        Self {
            x: self.x.clone(),
            y: self.y.iter().map(|&y| f(y)).collect(),
        }
    }

    /// Resample onto the spectral grid, `x` read as wavelength in nm.
    pub fn spectrum(&self, edge: Edge) -> Spectrum {
        Spectrum::from_fn(|nm| self.eval(nm, edge))
    }

    /// Smallest ordinate.
    pub fn min(&self) -> f64 {
        self.y.iter().copied().fold(f64::INFINITY, f64::min)
    }

    /// Largest ordinate.
    pub fn max(&self) -> f64 {
        self.y.iter().copied().fold(f64::NEG_INFINITY, f64::max)
    }
}

// ---------------------------------------------------------------------
// Spectrum
// ---------------------------------------------------------------------

/// A spectral quantity on the engine grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spectrum(pub [f64; BANDS]);

impl Spectrum {
    /// All bands zero.
    pub const ZERO: Self = Self([0.0; BANDS]);

    /// All bands one.
    pub const ONE: Self = Self([1.0; BANDS]);

    /// Evaluate `f(wavelength_nm)` on every band.
    pub fn from_fn(f: impl Fn(f64) -> f64) -> Self {
        Self(std::array::from_fn(|i| f(wavelength(i))))
    }

    /// Apply `f` to every band.
    pub fn map(&self, f: impl Fn(f64) -> f64) -> Self {
        Self(self.0.map(f))
    }

    /// Sum of all bands times the band width.
    pub fn integral(&self) -> f64 {
        self.0.iter().sum::<f64>() * LAMBDA_STEP
    }

    /// `∫ self · other dλ`.
    pub fn dot(&self, other: &Self) -> f64 {
        let sum: f64 = self.0.iter().zip(&other.0).map(|(a, b)| a * b).sum();
        sum * LAMBDA_STEP
    }

    /// Largest band value.
    pub fn max(&self) -> f64 {
        self.0.iter().copied().fold(f64::NEG_INFINITY, f64::max)
    }

    /// Transmittance of this spectral density: `10^-D`.
    pub fn transmittance(&self) -> Self {
        self.map(|d| 10f64.powf(-d))
    }

    /// Black body radiator of `kelvin`, in energy units, unit peak.
    pub fn planck(kelvin: f64) -> Self {
        // c2 = h·c / k, in nm·K
        const C2: f64 = 1.438_776_877e7;

        let radiance = Self::from_fn(|nm| {
            let lambda5 = (nm * 1e-3).powi(5);
            1.0 / (lambda5 * ((C2 / (nm * kelvin)).exp() - 1.0))
        });

        radiance * (1.0 / radiance.max())
    }

    /// Smooth step from 0 to 1 centred on `edge_nm`.
    ///
    /// `width_nm` is the 10–90 % rise. Negative width gives a falling
    /// step. Models filter and lens cut-offs.
    pub fn sigmoid(edge_nm: f64, width_nm: f64) -> Self {
        // 10–90 % of a logistic spans 4.394 scale units
        let scale = width_nm / 4.394;
        Self::from_fn(|nm| 1.0 / (1.0 + (-(nm - edge_nm) / scale).exp()))
    }

    /// Gaussian band of unit peak.
    pub fn gaussian(centre_nm: f64, fwhm_nm: f64) -> Self {
        let sigma = fwhm_nm / 2.354_82;
        Self::from_fn(|nm| (-0.5 * ((nm - centre_nm) / sigma).powi(2)).exp())
    }

    /// Bands as `f32`, for GPU upload.
    pub fn to_f32(&self) -> [f32; BANDS] {
        self.0.map(|v| v as f32)
    }
}

impl Index<usize> for Spectrum {
    type Output = f64;

    fn index(&self, i: usize) -> &f64 {
        &self.0[i]
    }
}

impl IndexMut<usize> for Spectrum {
    fn index_mut(&mut self, i: usize) -> &mut f64 {
        &mut self.0[i]
    }
}

impl Add for Spectrum {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self(std::array::from_fn(|i| self.0[i] + other.0[i]))
    }
}

impl Sub for Spectrum {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self(std::array::from_fn(|i| self.0[i] - other.0[i]))
    }
}

impl Mul for Spectrum {
    type Output = Self;

    fn mul(self, other: Self) -> Self {
        Self(std::array::from_fn(|i| self.0[i] * other.0[i]))
    }
}

impl Mul<f64> for Spectrum {
    type Output = Self;

    fn mul(self, k: f64) -> Self {
        self.map(|v| v * k)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_ends_at_780() {
        assert_eq!(wavelength(BANDS - 1), 780.0);
    }

    #[test]
    fn curve_interpolates_and_extends() {
        let curve = Curve::new([(0.0, 0.0), (1.0, 2.0), (2.0, 1.0)]);

        assert_eq!(curve.eval(0.5, Edge::Hold), 1.0);
        assert_eq!(curve.eval(1.0, Edge::Hold), 2.0);
        assert_eq!(curve.eval(2.0, Edge::Hold), 1.0);
        assert_eq!(curve.eval(3.0, Edge::Hold), 1.0);
        assert_eq!(curve.eval(3.0, Edge::Zero), 0.0);
        assert_eq!(curve.eval(3.0, Edge::Slope), 0.0);
        assert_eq!(curve.eval(3.0, Edge::Fall), 0.0);

        // The left edge rises into the curve, so `Fall` continues it
        // downwards...
        assert_eq!(curve.eval(-1.0, Edge::Fall), -2.0);

        // ...while an edge that would climb is held
        let rising = Curve::new([(0.0, 1.0), (1.0, 0.0), (2.0, 3.0)]);
        assert_eq!(rising.eval(3.0, Edge::Fall), 3.0);
        assert_eq!(rising.eval(-1.0, Edge::Fall), 1.0);
    }

    #[test]
    fn planck_peaks_by_wien() {
        // 5500 K peaks at 527 nm
        let spectrum = Spectrum::planck(5500.0);
        let peak = (0..BANDS)
            .max_by(|&a, &b| spectrum[a].total_cmp(&spectrum[b]))
            .unwrap();

        assert_eq!(wavelength(peak), 525.0);
    }
}
