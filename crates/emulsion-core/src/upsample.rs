//! Spectral upsampling: a chromaticity → a smooth reflectance.
//!
//! A camera pixel is three numbers; film needs a spectrum. For every
//! chromaticity we pick the reflectance of Jakob & Hanika (2019): a
//! sigmoid of a quadratic in wavelength. Their model has three
//! coefficients for three tristimulus values; we want the same
//! spectral shape at every brightness (scene-linear data is unbounded
//! and exposure must stay linear in it), so the third degree of
//! freedom is spent on fixing the peak reflectance instead.
//!
//! The pixel's spectrum is then `scale · ρ(λ) · illuminant(λ)`: a
//! surface of that colour under the scene light.
//!
//! Chromaticities are those of XYZ adapted to equal-energy white
//! ([`Upsampler::white`]), so neutral is flat for any input colour
//! space.

use std::collections::VecDeque;

use crate::colorimetry::{Observer, chromaticity};
use crate::math::{Vec3, solve};
use crate::spectrum::{BANDS, Spectrum};

/// Peak of every upsampled reflectance.
///
/// A choice, not a measurement: saturated real surfaces peak around
/// 0.6–0.9. Lower values give rounder spectra, higher ones approach
/// the block spectra of optimal colours.
pub const PEAK_REFLECTANCE: f64 = 0.8;

/// Cells per axis of the chromaticity grid.
pub const GRID: usize = 256;

/// The grid spans `x ∈ [0, X_MAX]`, `y ∈ [0, Y_MAX]`: the spectral
/// locus with a margin.
pub const X_MAX: f64 = 0.75;
pub const Y_MAX: f64 = 0.85;

/// `S(v) = ½ + v / (2·√(1 + v²))`: Jakob & Hanika's sigmoid.
fn sigmoid(v: f64) -> f64 {
    0.5 + v / (2.0 * (1.0 + v * v).sqrt())
}

/// The polynomial value whose sigmoid is [`PEAK_REFLECTANCE`].
fn peak_argument() -> f64 {
    let t = 2.0 * PEAK_REFLECTANCE - 1.0;
    t / (1.0 - t * t).sqrt()
}

/// Reflectance for coefficients `c` of `c0·u² + c1·u + c2`, where
/// `u ∈ [0, 1]` spans the spectral grid.
pub fn reflectance(c: Vec3) -> Spectrum {
    Spectrum(std::array::from_fn(|i| {
        let u = i as f64 / (BANDS - 1) as f64;
        sigmoid((c[0] * u + c[1]) * u + c[2])
    }))
}

/// Largest value of the polynomial on `u ∈ [0, 1]`.
fn polynomial_max(c: Vec3) -> f64 {
    let ends = c[2].max(c[0] + c[1] + c[2]);
    let vertex = -c[1] / (2.0 * c[0]);

    if c[0] < 0.0 && (0.0..=1.0).contains(&vertex) {
        ends.max((c[0] * vertex + c[1]) * vertex + c[2])
    } else {
        ends
    }
}

/// A table of reflectance coefficients over the xy diagram.
#[derive(Clone, Debug)]
pub struct Upsampler {
    /// Row-major `GRID × GRID`, `x` along a row. Cells outside the
    /// solvable region repeat the last solvable cell towards white.
    coefficients: Vec<Vec3>,
    /// `X + Y + Z` of each cell's reflectance under equal-energy light
    /// with white at Y = 1.
    sums: Vec<f64>,
    /// Tristimulus of equal-energy light, Y = 1.
    white: Vec3,
}

impl Upsampler {
    /// Solve the whole grid. Takes a fraction of a second.
    pub fn new(observer: &Observer) -> Self {
        let solver = Solver::new(observer);
        let cell_xy = |ix: usize, iy: usize| {
            [
                X_MAX * ix as f64 / (GRID - 1) as f64,
                Y_MAX * iy as f64 / (GRID - 1) as f64,
            ]
        };

        let mut cells: Vec<Option<Vec3>> = vec![None; GRID * GRID];

        // Flood outwards from white, each cell starting from a solved
        // neighbour: the coefficients grow steeply towards the locus
        // and Newton needs the head start.
        let white_xyz = solver.cmf.each_ref().map(Spectrum::integral);
        let [white_x, white_y] = chromaticity(white_xyz);
        let white = (
            (GRID as f64 - 1.0) * white_x / X_MAX,
            (GRID as f64 - 1.0) * white_y / Y_MAX,
        );
        let start = (white.0.round() as usize, white.1.round() as usize);
        let flat = [0.0, 0.0, peak_argument()];

        let mut queue = VecDeque::new();
        let mut visited = vec![false; GRID * GRID];

        cells[start.1 * GRID + start.0] =
            solver.solve(cell_xy(start.0, start.1), flat);
        visited[start.1 * GRID + start.0] = true;
        queue.push_back(start);

        while let Some((ix, iy)) = queue.pop_front() {
            let Some(guess) = cells[iy * GRID + ix] else {
                continue;
            };

            let neighbours = [
                (ix.wrapping_sub(1), iy),
                (ix + 1, iy),
                (ix, iy.wrapping_sub(1)),
                (ix, iy + 1),
            ];
            for (nx, ny) in neighbours {
                if nx >= GRID || ny >= GRID || visited[ny * GRID + nx] {
                    continue;
                }
                visited[ny * GRID + nx] = true;
                cells[ny * GRID + nx] = solver.solve(cell_xy(nx, ny), guess);
                queue.push_back((nx, ny));
            }
        }

        // Outside the solvable region: walk towards white until a
        // solved cell, so saturated out-of-gamut input clips smoothly
        let coefficients: Vec<Vec3> = (0..GRID * GRID)
            .map(|index| {
                let (ix, iy) = ((index % GRID) as f64, (index / GRID) as f64);

                (0..=4 * GRID)
                    .find_map(|step| {
                        let t = step as f64 / (4 * GRID) as f64;
                        let x = (ix + t * (white.0 - ix)).round() as usize;
                        let y = (iy + t * (white.1 - iy)).round() as usize;
                        cells[y * GRID + x]
                    })
                    .expect("white is solvable")
            })
            .collect();

        let sums = coefficients
            .iter()
            .map(|&c| solver.tristimulus(c).iter().sum())
            .collect();

        Self {
            coefficients,
            sums,
            white: white_xyz,
        }
    }

    /// Tristimulus of equal-energy light on the engine grid, Y = 1.
    ///
    /// Adapt input to this white before looking chromaticities up:
    /// it differs from (1, 1, 1) in the fifth decimal, and only at
    /// exactly this chromaticity is the reflectance flat.
    pub fn white(&self) -> Vec3 {
        self.white
    }

    /// Coefficients of grid cell `(ix, iy)`.
    pub fn coefficients(&self, ix: usize, iy: usize) -> Vec3 {
        self.coefficients[iy * GRID + ix]
    }

    /// For every cell, `f(ρ) / (X + Y + Z of ρ)`.
    ///
    /// Multiply the result, interpolated at a pixel's chromaticity, by
    /// the pixel's `X + Y + Z` and you have `f` of the pixel's
    /// reflectance. `f` must be linear in the spectrum.
    pub fn bake<const N: usize>(
        &self,
        f: impl Fn(&Spectrum) -> [f64; N] + Sync,
    ) -> Vec<[f64; N]> {
        use rayon::prelude::*;

        self.coefficients
            .par_iter()
            .zip(&self.sums)
            .map(|(&c, &sum)| f(&reflectance(c)).map(|v| v / sum))
            .collect()
    }
}

/// Bilinear lookup in a [`Upsampler::bake`] table at chromaticity `xy`.
pub fn lookup<const N: usize>(table: &[[f64; N]], xy: [f64; 2]) -> [f64; N] {
    let fx = (xy[0] / X_MAX * (GRID - 1) as f64).clamp(0.0, (GRID - 1) as f64);
    let fy = (xy[1] / Y_MAX * (GRID - 1) as f64).clamp(0.0, (GRID - 1) as f64);

    let (ix, iy) = (
        (fx as usize).min(GRID - 2),
        (fy as usize).min(GRID - 2),
    );
    let (tx, ty) = (fx - ix as f64, fy - iy as f64);

    let cell = |dx: usize, dy: usize| &table[(iy + dy) * GRID + ix + dx];
    std::array::from_fn(|k| {
        let low = cell(0, 0)[k] + tx * (cell(1, 0)[k] - cell(0, 0)[k]);
        let high = cell(0, 1)[k] + tx * (cell(1, 1)[k] - cell(0, 1)[k]);
        low + ty * (high - low)
    })
}

// ---------------------------------------------------------------------
// Solver
// ---------------------------------------------------------------------

/// Newton's method for one chromaticity.
struct Solver {
    /// Colour-matching functions scaled so equal energy has Y = 1.
    cmf: [Spectrum; 3],
    peak: f64,
}

impl Solver {
    fn new(observer: &Observer) -> Self {
        let scale = 1.0 / observer.cmf[1].integral();

        Self {
            cmf: observer.cmf.map(|cmf| cmf * scale),
            peak: peak_argument(),
        }
    }

    /// XYZ of the reflectance under equal-energy light.
    fn tristimulus(&self, c: Vec3) -> Vec3 {
        let rho = reflectance(c);
        self.cmf.each_ref().map(|cmf| cmf.dot(&rho))
    }

    /// Chromaticity error and peak error at `c`.
    fn residual(&self, c: Vec3, target: [f64; 2]) -> Vec3 {
        let xyz = self.tristimulus(c);
        let sum = xyz[0] + xyz[1] + xyz[2];

        [
            xyz[0] / sum - target[0],
            xyz[1] / sum - target[1],
            // Scaled to the size of the chromaticity terms
            (polynomial_max(c) - self.peak) * 1e-2,
        ]
    }

    /// Coefficients reproducing chromaticity `target`, or `None` if
    /// Newton does not get there from `guess`.
    fn solve(&self, target: [f64; 2], guess: Vec3) -> Option<Vec3> {
        const TOLERANCE: f64 = 1e-9;

        let norm = |r: Vec3| r.iter().map(|v| v.abs()).fold(0.0, f64::max);

        let mut c = guess;
        let mut r = self.residual(c, target);

        for _ in 0..60 {
            if norm(r) < TOLERANCE {
                return Some(c);
            }

            // Central-difference Jacobian, columns per coefficient
            let columns: [Vec3; 3] = std::array::from_fn(|j| {
                let h = 1e-5 * c[j].abs().max(1.0);
                let (mut plus, mut minus) = (c, c);
                plus[j] += h;
                minus[j] -= h;

                let (rp, rm) =
                    (self.residual(plus, target), self.residual(minus, target));
                std::array::from_fn(|i| (rp[i] - rm[i]) / (2.0 * h))
            });
            let jacobian = (0..3)
                .map(|i| (0..3).map(|j| columns[j][i]).collect())
                .collect();

            let step = solve(jacobian, r.iter().map(|v| -v).collect())?;

            // Backtrack until the residual shrinks
            let mut accepted = false;
            let mut fraction = 1.0;
            for _ in 0..12 {
                let trial: Vec3 = std::array::from_fn(|i| c[i] + fraction * step[i]);
                let trial_r = self.residual(trial, target);

                if norm(trial_r) < norm(r) {
                    c = trial;
                    r = trial_r;
                    accepted = true;
                    break;
                }
                fraction *= 0.5;
            }

            if !accepted {
                return None;
            }
        }

        (norm(r) < TOLERANCE).then_some(c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Library;

    #[test]
    fn white_is_flat() {
        let observer = Observer::cie_1931(&Library::Embedded).unwrap();
        let solver = Solver::new(&observer);

        let white = chromaticity(solver.cmf.each_ref().map(Spectrum::integral));
        let c = solver.solve(white, [1.0, -1.0, 0.5]).unwrap();
        let rho = reflectance(c);

        for i in 0..BANDS {
            assert!((rho[i] - PEAK_REFLECTANCE).abs() < 1e-6);
        }
    }

    #[test]
    fn grid_reproduces_chromaticities() {
        let observer = Observer::cie_1931(&Library::Embedded).unwrap();
        let upsampler = Upsampler::new(&observer);
        let solver = Solver::new(&observer);

        // sRGB primaries and a few pastels, all inside the locus
        let targets = [
            [0.64, 0.33],
            [0.30, 0.60],
            [0.15, 0.06],
            [0.40, 0.40],
            [0.25, 0.30],
            [0.3127, 0.3290],
        ];

        for target in targets {
            // XYZ per unit sum, straight from the baked table
            let table = upsampler.bake(|rho| solver.cmf.each_ref().map(|c| c.dot(rho)));
            let xyz = lookup(&table, target);
            let [x, y] = chromaticity(xyz);

            assert!((xyz.iter().sum::<f64>() - 1.0).abs() < 1e-9);
            assert!((x - target[0]).abs() < 2e-4, "{target:?} → x {x}");
            assert!((y - target[1]).abs() < 2e-4, "{target:?} → y {y}");
        }
    }

    #[test]
    fn reflectances_peak_where_asked() {
        let observer = Observer::cie_1931(&Library::Embedded).unwrap();
        let upsampler = Upsampler::new(&observer);

        for (ix, iy) in [(100, 100), (200, 100), (60, 30), (110, 180)] {
            let rho = reflectance(upsampler.coefficients(ix, iy));

            assert!(rho.max() <= PEAK_REFLECTANCE + 1e-6);
            assert!(rho.0.iter().all(|&v| v >= 0.0));
        }
    }
}
