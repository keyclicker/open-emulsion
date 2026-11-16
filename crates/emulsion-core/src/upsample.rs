//! Spectral upsampling: a chromaticity → a smooth reflectance.
//!
//! A camera pixel is three numbers; film needs a spectrum. For every
//! chromaticity we pick a reflectance of Jakob & Hanika (2019): a
//! sigmoid of a quadratic in wavelength, three coefficients for three
//! tristimulus values.
//!
//! Their table has brightness as a third axis: the spectrum's shape
//! changes with it. Scene-linear data is unbounded and film exposure
//! must stay linear in it, so we want one shape per chromaticity. We
//! take the reflectance whose luminance is a fixed fraction
//! ([`BRIGHTNESS`]) of the brightest any reflectance of that
//! chromaticity can have (its optimal colour, MacAdam's limit): a
//! surface colour of middling lightness, wherever in the gamut.
//!
//! The pixel's spectrum is then `scale · ρ(λ) · illuminant(λ)`: a
//! surface of that colour under the scene light.
//!
//! Chromaticities are those of XYZ adapted to equal-energy white
//! ([`Upsampler::white`]), so neutral is flat for any input colour
//! space.
//!
//! Why not simply fix the reflectance's peak? Because that problem
//! has two solutions for warm colours: the smooth one, and a dim gray
//! with a spike past 700 nm, where the eye sees nothing and some
//! films still do. Prescribing the luminance leaves only the first.

use std::collections::VecDeque;

use crate::colorimetry::{Observer, chromaticity};
use crate::math::{Vec3, solve};
use crate::spectrum::{BANDS, Spectrum};

/// Luminance of every upsampled reflectance, as a fraction of the
/// optimal colour of its chromaticity.
///
/// A choice, not a measurement. White is a flat 50 %; saturated
/// colours get soft-edged bands rather than the block spectra of the
/// limit itself.
pub const BRIGHTNESS: f64 = 0.5;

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

/// Reflectance for coefficients `c` of `c0·u² + c1·u + c2`, where
/// `u ∈ [0, 1]` spans the spectral grid.
pub fn reflectance(c: Vec3) -> Spectrum {
    Spectrum(std::array::from_fn(|i| {
        let u = i as f64 / (BANDS - 1) as f64;
        sigmoid((c[0] * u + c[1]) * u + c[2])
    }))
}

/// Grid cell nearest to chromaticity `xy`, as fractional indices.
fn cell_of(xy: [f64; 2]) -> (f64, f64) {
    (
        (GRID - 1) as f64 * xy[0] / X_MAX,
        (GRID - 1) as f64 * xy[1] / Y_MAX,
    )
}

/// Chromaticity of grid cell `(ix, iy)`.
fn xy_of(ix: usize, iy: usize) -> [f64; 2] {
    [
        X_MAX * ix as f64 / (GRID - 1) as f64,
        Y_MAX * iy as f64 / (GRID - 1) as f64,
    ]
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
        let limit = optimal_luminance(&solver.cmf);

        let white_xyz = solver.cmf.each_ref().map(Spectrum::integral);
        let white = cell_of(chromaticity(white_xyz));
        let start = (white.0.round() as usize, white.1.round() as usize);

        // A cell's target: its chromaticity at a share of its limit
        let target = |ix: usize, iy: usize| -> Option<Vec3> {
            let luminance = BRIGHTNESS * limit[iy * GRID + ix];
            let [x, y] = xy_of(ix, iy);

            (luminance > 1e-4 && y > 1e-3)
                .then(|| [x / y, 1.0, (1.0 - x - y) / y].map(|v| v * luminance))
        };

        // Flood outwards from white, each cell starting from a solved
        // neighbour: the coefficients grow steeply towards the locus
        // and Newton needs the head start.
        let mut cells: Vec<Option<Vec3>> = vec![None; GRID * GRID];
        let mut visited = vec![false; GRID * GRID];
        let mut queue = VecDeque::new();

        let flat = [0.0, 0.0, 0.0];
        cells[start.1 * GRID + start.0] =
            target(start.0, start.1).and_then(|xyz| solver.solve(xyz, flat));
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
                cells[ny * GRID + nx] =
                    target(nx, ny).and_then(|xyz| solver.solve(xyz, guess));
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
    let (fx, fy) = cell_of(xy);
    let fx = fx.clamp(0.0, (GRID - 1) as f64);
    let fy = fy.clamp(0.0, (GRID - 1) as f64);

    let (ix, iy) = ((fx as usize).min(GRID - 2), (fy as usize).min(GRID - 2));
    let (tx, ty) = (fx - ix as f64, fy - iy as f64);

    let cell = |dx: usize, dy: usize| &table[(iy + dy) * GRID + ix + dx];
    std::array::from_fn(|k| {
        let low = cell(0, 0)[k] + tx * (cell(1, 0)[k] - cell(0, 0)[k]);
        let high = cell(0, 1)[k] + tx * (cell(1, 1)[k] - cell(0, 1)[k]);
        low + ty * (high - low)
    })
}

// ---------------------------------------------------------------------
// Optimal colours
// ---------------------------------------------------------------------

/// Sub-band steps at which optimal-colour band edges are placed.
const EDGE_STEPS: usize = 4;

/// Luminance of the optimal colour of every grid cell: the brightest
/// reflectance of that chromaticity (white = 1), 0 outside the locus.
///
/// Optimal colours are reflectances of 0 and 1 with at most two
/// transitions: one band passed, or one band stopped. All of them are
/// enumerated with their edges on a fine wavelength lattice and
/// dropped onto the grid; the few cells no sample hits are filled
/// from their neighbours, and the surface is smoothed once.
fn optimal_luminance(cmf: &[Spectrum; 3]) -> Vec<f64> {
    // Running integrals, so any band is one subtraction
    let edges = BANDS * EDGE_STEPS;
    let cumulative: Vec<Vec3> = (0..=edges)
        .map(|edge| {
            let position = edge as f64 / EDGE_STEPS as f64;
            let (whole, part) = (position as usize, position.fract());

            std::array::from_fn(|i| {
                let full: f64 = cmf[i].0[..whole].iter().sum();
                let partial = cmf[i].0.get(whole).map_or(0.0, |v| v * part);
                (full + partial) * crate::spectrum::LAMBDA_STEP
            })
        })
        .collect();
    let total = cumulative[edges];

    let mut limit = vec![0.0f64; GRID * GRID];
    let mut drop = |xyz: Vec3| {
        if xyz[0] + xyz[1] + xyz[2] < 1e-9 {
            return;
        }
        let (fx, fy) = cell_of(chromaticity(xyz));
        let (ix, iy) = (fx.round() as usize, fy.round() as usize);

        if ix < GRID && iy < GRID {
            let cell = &mut limit[iy * GRID + ix];
            *cell = cell.max(xyz[1]);
        }
    };

    for low in 0..edges {
        for high in low + 1..=edges {
            let pass: Vec3 = std::array::from_fn(|i| {
                cumulative[high][i] - cumulative[low][i]
            });
            drop(pass);
            drop(std::array::from_fn(|i| total[i] - pass[i]));
        }
    }

    for _ in 0..3 {
        limit = fill_holes(&limit);
    }
    smooth(&limit)
}

/// Give empty cells with at least three filled neighbours their mean.
fn fill_holes(limit: &[f64]) -> Vec<f64> {
    (0..GRID * GRID)
        .map(|index| {
            if limit[index] > 0.0 {
                return limit[index];
            }

            let filled: Vec<f64> =
                neighbourhood(limit, index).filter(|&v| v > 0.0).collect();
            match filled.len() >= 3 {
                true => filled.iter().sum::<f64>() / filled.len() as f64,
                false => 0.0,
            }
        })
        .collect()
}

/// Average each filled cell with its filled neighbours.
fn smooth(limit: &[f64]) -> Vec<f64> {
    (0..GRID * GRID)
        .map(|index| {
            if limit[index] <= 0.0 {
                return 0.0;
            }

            let (mut sum, mut count) = (limit[index], 1.0);
            for value in neighbourhood(limit, index).filter(|&v| v > 0.0) {
                sum += value;
                count += 1.0;
            }
            sum / count
        })
        .collect()
}

/// The up to eight cells around `index`.
fn neighbourhood(
    limit: &[f64],
    index: usize,
) -> impl Iterator<Item = f64> + '_ {
    let (ix, iy) = ((index % GRID) as isize, (index / GRID) as isize);

    (-1..=1)
        .flat_map(move |dy| (-1..=1).map(move |dx| (ix + dx, iy + dy)))
        .filter(move |&(x, y)| {
            (x, y) != (ix, iy)
                && (0..GRID as isize).contains(&x)
                && (0..GRID as isize).contains(&y)
        })
        .map(|(x, y)| limit[y as usize * GRID + x as usize])
}

// ---------------------------------------------------------------------
// Solver
// ---------------------------------------------------------------------

/// Newton's method for one tristimulus.
struct Solver {
    /// Colour-matching functions scaled so equal energy has Y = 1.
    cmf: [Spectrum; 3],
}

impl Solver {
    fn new(observer: &Observer) -> Self {
        let scale = 1.0 / observer.cmf[1].integral();

        Self {
            cmf: observer.cmf.map(|cmf| cmf * scale),
        }
    }

    /// XYZ of the reflectance under equal-energy light.
    fn tristimulus(&self, c: Vec3) -> Vec3 {
        let rho = reflectance(c);
        self.cmf.each_ref().map(|cmf| cmf.dot(&rho))
    }

    /// Relative error of each tristimulus component at `c`.
    fn residual(&self, c: Vec3, target: Vec3) -> Vec3 {
        let xyz = self.tristimulus(c);
        std::array::from_fn(|i| (xyz[i] - target[i]) / target[1])
    }

    /// Coefficients reproducing tristimulus `target`, or `None` if
    /// Newton does not get there from `guess`.
    fn solve(&self, target: Vec3, guess: Vec3) -> Option<Vec3> {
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
                let trial: Vec3 =
                    std::array::from_fn(|i| c[i] + fraction * step[i]);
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
    use crate::spectrum::wavelength;

    fn upsampler() -> (Upsampler, Solver) {
        let observer = Observer::cie_1931(&Library::Embedded).unwrap();
        (Upsampler::new(&observer), Solver::new(&observer))
    }

    #[test]
    fn white_is_flat() {
        let (upsampler, _) = upsampler();
        let (fx, fy) = cell_of(chromaticity(upsampler.white()));

        // The white cell is within half a cell of white: nearly flat
        // where the eye can tell, near the brightness share of a
        // perfect reflector
        let rho = reflectance(
            upsampler.coefficients(fx.round() as usize, fy.round() as usize),
        );
        let visible = &rho.0[12..=64];
        let mean = visible.iter().sum::<f64>() / visible.len() as f64;

        assert_eq!((wavelength(12), wavelength(64)), (420.0, 680.0));
        assert!((mean - BRIGHTNESS).abs() < 0.03, "mean {mean}");
        for value in visible {
            assert!((value / mean - 1.0).abs() < 0.05);
        }
    }

    #[test]
    fn optimal_colours_bound_the_gamut() {
        let (_, solver) = upsampler();
        let limit = optimal_luminance(&solver.cmf);
        let at = |xy: [f64; 2]| {
            let (fx, fy) = cell_of(xy);
            limit[fy.round() as usize * GRID + fx.round() as usize]
        };

        // White passes everything; saturated colours pass little.
        // MacAdam limits under equal energy: a green at (0.3, 0.6)
        // reaches about 0.6, a blue at (0.15, 0.06) a few percent.
        assert!(at([1.0 / 3.0, 1.0 / 3.0]) > 0.97);
        assert!((0.45..0.75).contains(&at([0.30, 0.60])));
        assert!((0.01..0.12).contains(&at([0.15, 0.06])));

        // Nothing beyond the spectral locus
        assert_eq!(at([0.05, 0.05]), 0.0);
        assert_eq!(at([0.70, 0.60]), 0.0);
    }

    #[test]
    fn grid_reproduces_chromaticities() {
        let (upsampler, solver) = upsampler();
        let table =
            upsampler.bake(|rho| solver.cmf.each_ref().map(|c| c.dot(rho)));

        // sRGB primaries and a few pastels, all inside the locus
        let targets = [
            [0.64, 0.33],
            [0.30, 0.60],
            [0.15, 0.06],
            [0.40, 0.40],
            [0.25, 0.30],
            [0.3127, 0.3290],
            [0.4318, 0.3521],
        ];

        for target in targets {
            // XYZ per unit sum, straight from the baked table
            let xyz = lookup(&table, target);
            let [x, y] = chromaticity(xyz);

            assert!((xyz.iter().sum::<f64>() - 1.0).abs() < 1e-9);
            assert!((x - target[0]).abs() < 2e-4, "{target:?} → x {x}");
            assert!((y - target[1]).abs() < 2e-4, "{target:?} → y {y}");
        }
    }

    #[test]
    fn no_reflectance_hides_in_the_far_red() {
        // The failure this module was rewritten for: a warm colour
        // solved as a dim gray plus a spike past 700 nm. Whatever is
        // reflected in the far red must be reflected at 650 nm too.
        let (upsampler, _) = upsampler();
        let band = |nm: f64| ((nm - wavelength(0)) / 5.0) as usize;

        for target in
            [[0.4318, 0.3521], [0.50, 0.35], [0.64, 0.33], [0.45, 0.45]]
        {
            let (fx, fy) = cell_of(target);
            let rho = reflectance(
                upsampler
                    .coefficients(fx.round() as usize, fy.round() as usize),
            );

            assert!(
                rho[band(650.0)] > 0.5 * rho[band(760.0)],
                "{target:?}: {} at 650 nm, {} at 760 nm",
                rho[band(650.0)],
                rho[band(760.0)]
            );
        }
    }

    #[test]
    fn reflectances_are_physical() {
        let (upsampler, _) = upsampler();

        for (ix, iy) in [(100, 100), (200, 100), (60, 30), (110, 180)] {
            let rho = reflectance(upsampler.coefficients(ix, iy));
            assert!(rho.0.iter().all(|&v| (0.0..=1.0).contains(&v)));
        }
    }
}
