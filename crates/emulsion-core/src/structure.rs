//! Image structure: sharpness, halation and grain of a camera film.
//!
//! Everything is in film-plane units (µm, cycles/mm) and independent
//! of the image's resolution. [`crate::plan`] converts to pixels.

use crate::math::levenberg_marquardt;
use crate::spectrum::{Curve, Edge};
use crate::stock::Stock;

// ---------------------------------------------------------------------
// Sharpness
// ---------------------------------------------------------------------

/// One record's sharpness, fitted to its published MTF curve.
///
/// A datasheet MTF is the product of two effects:
///
/// - light scatter in the emulsion, a low-pass acting on exposure,
///   modelled as two Gaussians:
///   `O(f) = w·G(σ₁ f) + (1 − w)·G(σ₂ f)`;
/// - development adjacency: inhibitor released where density forms
///   diffuses sideways and holds development back, which lifts
///   contrast at mid frequencies above 100 %:
///   `C(f) = (1 − m·G(σ_d f)) / (1 − m)`.
///
/// `G(σ f) = exp(−2π²σ²f²)` is the transform of a Gaussian of standard
/// deviation `σ`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sharpness {
    /// Weight of the narrow scatter lobe.
    pub core_weight: f64,
    /// Standard deviation of the narrow lobe, µm.
    pub core_um: f64,
    /// Standard deviation of the wide lobe, µm.
    pub tail_um: f64,
    /// Fraction of a neutral exposure change that inhibition takes
    /// back: `m` above.
    pub inhibition: f64,
    /// Diffusion length (standard deviation) of the inhibitor, µm.
    pub diffusion_um: f64,
}

impl Sharpness {
    /// The modelled MTF at `cycles_per_mm`, 1.0 = 100 %.
    pub fn mtf(&self, cycles_per_mm: f64) -> f64 {
        let gauss = |sigma_um: f64| {
            let sigma_mm = sigma_um * 1e-3;
            let phase = std::f64::consts::PI * sigma_mm * cycles_per_mm;
            (-2.0 * phase * phase).exp()
        };

        let optical = self.core_weight * gauss(self.core_um)
            + (1.0 - self.core_weight) * gauss(self.tail_um);
        let chemical = (1.0 - self.inhibition * gauss(self.diffusion_um))
            / (1.0 - self.inhibition);

        optical * chemical
    }

    /// The modelled response to a square wave of `cycles_per_mm`
    /// (contrast transfer function), by Coltman's series over the odd
    /// harmonics: `(4/π)·Σ (−1)ᵏ·M((2k+1)·f) / (2k+1)`.
    pub fn ctf(&self, cycles_per_mm: f64) -> f64 {
        /// Harmonics past this frequency carry nothing.
        const CUTOFF: f64 = 2000.0;

        let harmonics = (CUTOFF / cycles_per_mm).ceil() as usize;
        let sum: f64 = (0..harmonics)
            .map(|k| {
                let order = (2 * k + 1) as f64;
                let sign = if k % 2 == 0 { 1.0 } else { -1.0 };
                sign * self.mtf(order * cycles_per_mm) / order
            })
            .sum();

        4.0 / std::f64::consts::PI * sum
    }

    /// The response a datasheet would plot: to a sine wave, or to a
    /// square wave.
    pub fn response(&self, cycles_per_mm: f64, square_wave: bool) -> f64 {
        match square_wave {
            true => self.ctf(cycles_per_mm),
            false => self.mtf(cycles_per_mm),
        }
    }
}

/// Result of fitting a stock's three MTF curves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SharpnessFit {
    /// Per record: r, g, b.
    pub records: [Sharpness; 3],
    /// rms error of the fit in log10(response).
    pub rms_log: f64,
}

/// Bounds of the fitted parameters.
///
/// MTF curves end at 80 cycles/mm or so and many never rise above
/// 100 %: without bounds the fit trades a lobe for an offset. The
/// ranges are wide for real emulsions (scatter of a few µm, inhibitor
/// diffusion of tens of µm).
const CORE_UM: (f64, f64) = (0.5, 6.0);
const TAIL_EXTRA_UM: (f64, f64) = (1.0, 40.0);
const DIFFUSION_UM: (f64, f64) = (8.0, 80.0);
const INHIBITION: (f64, f64) = (0.0, 0.5);

/// Weight of the pull of each record's inhibition towards zero, so a
/// curve with no bump gets no adjacency effect instead of an
/// arbitrary one.
const INHIBITION_PRIOR: f64 = 0.01;

/// Fit [`Sharpness`] to published sharpness curves (percent vs
/// cycles/mm): sine-wave MTF, or square-wave CTF if `square_wave`.
///
/// The diffusion length is shared by the three records: it is one
/// chemical species diffusing through one gelatin pack.
pub fn fit_sharpness(mtf: &[Curve; 3], square_wave: bool) -> SharpnessFit {
    // Published samples, as (record, frequency, log10 response)
    let samples: Vec<(usize, f64, f64)> =
        mtf.iter()
            .enumerate()
            .flat_map(|(k, curve)| {
                curve.x.iter().zip(&curve.y).map(move |(&f, &percent)| {
                    (k, f, (percent / 100.0).log10())
                })
            })
            .collect();

    // Parameters are unconstrained; a logistic maps each to its range
    let within =
        |(lo, hi): (f64, f64), p: f64| lo + (hi - lo) / (1.0 + (-p).exp());
    let unpack = |p: &[f64]| -> [Sharpness; 3] {
        std::array::from_fn(|k| {
            let q = &p[1 + 4 * k..5 + 4 * k];
            let core_um = within(CORE_UM, q[1]);

            Sharpness {
                core_weight: within((0.0, 1.0), q[0]),
                core_um,
                // The tail is the wider lobe by construction
                tail_um: core_um + within(TAIL_EXTRA_UM, q[2]),
                inhibition: within(INHIBITION, q[3]),
                diffusion_um: within(DIFFUSION_UM, p[0]),
            }
        })
    };

    let residuals = |p: &[f64]| -> Vec<f64> {
        let records = unpack(p);
        let fit = samples.iter().map(|&(k, f, log_response)| {
            records[k].response(f, square_wave).max(1e-6).log10() - log_response
        });
        let prior = records.iter().map(|r| INHIBITION_PRIOR * r.inhibition);

        fit.chain(prior).collect()
    };

    // The cost surface has several basins along the diffusion length:
    // start in each and keep the best
    let fit = [-2.5, -1.2, 0.0, 1.5]
        .into_iter()
        .flat_map(|diffusion| {
            [-2.0, 0.0].map(|inhibition| (diffusion, inhibition))
        })
        .map(|(diffusion, inhibition)| {
            let mut start = vec![diffusion];
            for _ in 0..3 {
                start.extend([0.5, 0.0, -1.0, inhibition]);
            }
            levenberg_marquardt(&start, residuals)
        })
        .min_by(|a, b| a.rms.total_cmp(&b.rms))
        .expect("at least one start");
    let records = unpack(&fit.params);

    // Report the error of the curve fit alone, without the prior
    let errors: Vec<f64> = samples
        .iter()
        .map(|&(k, f, log_response)| {
            records[k].response(f, square_wave).max(1e-6).log10() - log_response
        })
        .collect();
    let rms_log = (errors.iter().map(|e| e * e).sum::<f64>()
        / errors.len() as f64)
        .sqrt();

    SharpnessFit { records, rms_log }
}

// ---------------------------------------------------------------------
// Halation
// ---------------------------------------------------------------------

/// Light that crossed the emulsion, reflected off the back of the base
/// and exposed the film a second time.
///
/// The geometry is exact: light scattered at angle θ inside a base of
/// thickness `t` returns at radius `r = 2·t·tan θ`, weighted by the
/// Fresnel reflectance of the base–air surface. Past the critical
/// angle reflection is total, which draws the classic halo ring at
/// `r = 2·t·tan θ_c`. How much light takes part is not published
/// anywhere: [`Halation::strength`] is a model parameter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Halation {
    /// Base thickness, µm.
    pub thickness_um: f64,
    /// Refractive index of the base.
    pub index: f64,
    /// Optical density of the antihalation layer, single pass at
    /// normal incidence.
    pub antihalation_density: f64,
    /// Exposure returned to the r, g, b records as a fraction of the
    /// direct exposure of a uniform field, before antihalation.
    pub strength: [f64; 3],
}

impl Halation {
    /// The model for a stock's base and antihalation type.
    ///
    /// `antihalation` overrides the stock's own type: `"remjet"`,
    /// `"dye_layer"` or `"none"` (a rem-jet film with the backing
    /// washed off before exposure, sold as CineStill).
    ///
    /// `None` for rem-jet films: the carbon backing sits in optical
    /// contact with the base, so no base–air reflection exists.
    pub fn of(stock: &Stock, antihalation: Option<&str>) -> Option<Self> {
        let base = &stock.meta.base;
        let antihalation = antihalation
            .or(base.antihalation.as_deref())
            .or(stock.model.antihalation.as_deref())
            .unwrap_or("dye_layer");

        // Refractive indices: cellulose triacetate 1.48, PET 1.65
        let index = match base.material.as_deref() {
            Some("polyester") => 1.65,
            _ => 1.48,
        };

        let antihalation_density = match antihalation {
            "remjet" => return None,
            "none" => 0.0,
            _ => DYE_LAYER_DENSITY,
        };

        Some(Self {
            thickness_um: base.thickness_um.unwrap_or(130.0),
            index,
            antihalation_density,
            strength: BARE_STRENGTH,
        })
    }

    /// Radius of the halo ring, µm: `2·t·tan θ_c`.
    pub fn ring_um(&self) -> f64 {
        let sin_critical = 1.0 / self.index;
        let tan_critical = sin_critical / (1.0 - sin_critical.powi(2)).sqrt();

        2.0 * self.thickness_um * tan_critical
    }

    /// Relative returned irradiance at radius `r_um` from a point
    /// source, per unit area. Not normalized.
    ///
    /// A Lambertian scatterer at the emulsion sends `cos θ` per solid
    /// angle; the return path is `2t / cos θ` long and lands at `cos θ`
    /// incidence: `cos⁴θ` overall. The antihalation layer is crossed
    /// twice, obliquely.
    pub fn profile(&self, r_um: f64) -> f64 {
        let tan = r_um / (2.0 * self.thickness_um);
        let cos = 1.0 / (1.0 + tan * tan).sqrt();
        let sin = tan * cos;

        let absorbed = 10f64.powf(-2.0 * self.antihalation_density / cos);

        fresnel(self.index, sin, cos) * cos.powi(4) * absorbed
    }

    /// Fraction of the bare (no antihalation) halo energy that
    /// survives the antihalation layer.
    pub fn survival(&self) -> f64 {
        let bare = Self {
            antihalation_density: 0.0,
            ..*self
        };
        let energy = |h: &Self| -> f64 {
            // ∫ profile · 2πr dr out to 40 base thicknesses
            let step = self.thickness_um / 50.0;
            (0..2000)
                .map(|i| {
                    let r = (i as f64 + 0.5) * step;
                    h.profile(r) * r * step
                })
                .sum()
        };

        energy(self) / energy(&bare)
    }
}

/// Single-pass density of an antihalation undercoat.
///
/// Gray-silver undercoats are coated at 25–40 mg/ft², which reads
/// 0.33–0.53 (US 5,246,823, Kodak). The stock's own value is not
/// published: this is the middle of that range.
const DYE_LAYER_DENSITY: f64 = 0.43;

/// Halation strength of a film with no antihalation at all, per
/// record. A model, nothing is published: red light crosses the pack
/// most freely, the yellow filter layer keeps blue from the base.
const BARE_STRENGTH: [f64; 3] = [0.20, 0.07, 0.01];

/// Unpolarized Fresnel reflectance going from index `n` into air, at
/// an internal angle given by its sine and cosine.
fn fresnel(n: f64, sin: f64, cos: f64) -> f64 {
    let sin_out = n * sin;
    if sin_out >= 1.0 {
        return 1.0;
    }
    let cos_out = (1.0 - sin_out * sin_out).sqrt();

    let s = (n * cos - cos_out) / (n * cos + cos_out);
    let p = (cos - n * cos_out) / (cos + n * cos_out);

    0.5 * (s * s + p * p)
}

// ---------------------------------------------------------------------
// Grain
// ---------------------------------------------------------------------

/// Diameter of the standard microdensitometer aperture, µm.
pub const APERTURE_UM: f64 = 48.0;

/// Granularity of a film: rms density fluctuation of each record,
/// read through the standard 48 µm aperture, against dye amount.
#[derive(Clone, Debug, PartialEq)]
pub struct Grain {
    /// `σ_D` (not ×1000) against dye amount, per record.
    pub sigma: [Curve; 3],
    /// Standard deviation of the dye-cloud blur, µm.
    pub cloud_um: f64,
}

/// Size of the dye clouds that make up colour-film grain.
///
/// A model value of the right order: clouds are a few µm across. It
/// only matters when pixels are smaller than that.
const CLOUD_UM: f64 = 1.5;

impl Grain {
    /// From published rms granularity curves against log exposure,
    /// re-indexed by the dye amount each exposure develops.
    ///
    /// `amounts` are the stock's dye-amount curves; `rms` is σ_D·1000.
    pub fn from_curves(rms: &[Curve; 3], amounts: &[Curve; 3]) -> Self {
        let sigma = std::array::from_fn(|k| {
            // Dye amount is monotone in exposure: use it as abscissa
            let mut points: Vec<(f64, f64)> = rms[k]
                .x
                .iter()
                .zip(&rms[k].y)
                .map(|(&x, &y)| (amounts[k].eval(x, Edge::Hold), y * 1e-3))
                .collect();
            points.dedup_by(|b, a| b.0 <= a.0 + 1e-6);

            // Clear film carries no grain of its own
            if points[0].0 > 1e-3 {
                points.insert(0, (0.0, 0.0));
            }

            Curve::new(points)
        });

        Self {
            sigma,
            cloud_um: CLOUD_UM,
        }
    }

    /// From one published number: diffuse rms granularity ×1000 at
    /// density 1.0 above D-min, a visual reading.
    ///
    /// The shape is `σ ∝ √D` (Selwyn, Siedentopf: a random array of
    /// equal absorbers). Real colour negatives peak in the toe
    /// instead: prefer [`Grain::scaled`] on a measured stock.
    pub fn from_rms(rms: f64) -> Self {
        let unit = Self {
            sigma: RECORD_SHARE.map(|share| {
                Curve::from_fn(0.0, 4.0, 81, |amount| share * amount.sqrt())
            }),
            cloud_um: CLOUD_UM,
        };

        unit.scaled(rms * 1e-3 / unit.visual(1.0))
    }

    /// The same grain, `factor` times coarser.
    pub fn scaled(&self, factor: f64) -> Self {
        Self {
            sigma: self.sigma.each_ref().map(|curve| curve.map(|v| v * factor)),
            cloud_um: self.cloud_um,
        }
    }

    /// Visual rms granularity (not ×1000) with every record at dye
    /// amount `amount`: the records weighted as the eye weights a
    /// print's densities (Bartleson 1985, via Kane & Cookingham 1998).
    pub fn visual(&self, amount: f64) -> f64 {
        const WEIGHTS: [f64; 3] = [0.2368, 0.6579, 0.1053];

        self.sigma
            .iter()
            .zip(WEIGHTS)
            .map(|(sigma, weight)| {
                weight * sigma.eval(amount, Edge::Hold).powi(2)
            })
            .sum::<f64>()
            .sqrt()
    }
}

/// Granularity of the r, g, b records relative to each other when
/// only one figure is published: blue "twice that of the red and
/// green channels, in accord with the proportions ... in typical
/// color negative films" (Kane & Cookingham, Kodak, 1998).
const RECORD_SHARE: [f64; 3] = [1.0, 1.0, 2.0];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_recovers_a_known_model() {
        let truth = Sharpness {
            core_weight: 0.7,
            core_um: 2.5,
            tail_um: 9.0,
            inhibition: 0.2,
            diffusion_um: 18.0,
        };
        let curve = Curve::from_fn(0.4, 1.9, 31, |log_f| {
            100.0 * truth.mtf(10f64.powf(log_f))
        });
        let curve = Curve::new(
            curve
                .x
                .iter()
                .map(|x| 10f64.powf(*x))
                .zip(curve.y.iter().copied()),
        );

        let fit = fit_sharpness(&[curve.clone(), curve.clone(), curve], false);

        assert!(fit.rms_log < 2e-3, "rms {}", fit.rms_log);
        for f in [5.0, 20.0, 60.0] {
            let error = fit.records[1].mtf(f) / truth.mtf(f) - 1.0;
            assert!(error.abs() < 0.01, "{f} c/mm: {error}");
        }
    }

    #[test]
    fn square_waves_come_through_stronger_than_sines() {
        let sharpness = Sharpness {
            core_weight: 0.6,
            core_um: 3.0,
            tail_um: 10.0,
            inhibition: 0.0,
            diffusion_um: 20.0,
        };

        // Both start at 1; where the third harmonic is gone, a square
        // wave keeps 4/π of its fundamental
        assert!((sharpness.ctf(0.5) - 1.0).abs() < 2e-3);
        let ratio = sharpness.ctf(60.0) / sharpness.mtf(60.0);
        assert!((ratio - 4.0 / std::f64::consts::PI).abs() < 0.01, "{ratio}");
    }

    #[test]
    fn halo_ring_sits_at_the_critical_angle() {
        let halation = Halation {
            thickness_um: 130.0,
            index: 1.48,
            antihalation_density: 0.0,
            strength: BARE_STRENGTH,
        };

        // 2 · 130 · tan(asin(1 / 1.48)) = 238 µm
        assert!((halation.ring_um() - 238.3).abs() < 0.5);

        // Reflection climbs to total at the ring: ten times what
        // comes back half-way out
        let half_way = halation.profile(0.5 * halation.ring_um());
        let ring = halation.profile(halation.ring_um());
        assert!(ring > 10.0 * half_way);

        // Normal incidence: ((n − 1) / (n + 1))²
        assert!((halation.profile(0.0) - 0.03746).abs() < 1e-4);
    }

    #[test]
    fn antihalation_dims_the_halo() {
        let dyed = Halation {
            thickness_um: 130.0,
            index: 1.48,
            antihalation_density: DYE_LAYER_DENSITY,
            strength: BARE_STRENGTH,
        };

        let survival = dyed.survival();
        assert!(survival > 0.01 && survival < 0.1, "{survival}");
    }

    #[test]
    fn scalar_grain_follows_selwyn() {
        let grain = Grain::from_rms(4.0);

        // The published figure is the visual reading at D = 1
        assert!((grain.visual(1.0) - 0.004).abs() < 1e-9);

        // Blue is twice green, and a quarter of the density halves σ
        let at =
            |k: usize, amount: f64| grain.sigma[k].eval(amount, Edge::Hold);
        assert!((at(2, 1.0) / at(1, 1.0) - 2.0).abs() < 1e-9);
        assert!((at(1, 0.25) / at(1, 1.0) - 0.5).abs() < 1e-3);
    }
}
