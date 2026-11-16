//! A sensitized material, ready to expose and develop.
//!
//! [`Emulsion::build`] turns a published [`Stock`] into the four things
//! the pipeline needs, for a negative and for a print alike:
//!
//! - spectral sensitivities, scaled so the material's reference light
//!   exposes every record equally;
//! - the spectral density of its three dyes and of its D-min;
//! - per-record curves from log exposure to *dye amount*;
//! - where a normally exposed mid gray sits on the exposure axis.
//!
//! Datasheets plot the third item as integral densities: each
//! densitometer channel reads all three dyes at once. The curves are
//! unmixed here into amounts of each dye (analytical densities).

use crate::colorimetry::{Illuminant, Observer};
use crate::densitometry::Densitometer;
use crate::math::{Vec3, mul_vec};
use crate::spectrum::{Curve, Edge, Spectrum};
use crate::stock::{Balance, Kind, Stock, StockMeta};
use crate::{Error, Library};

/// Step of the derived curves along log10 exposure.
const CURVE_STEP: f64 = 0.02;

/// How far, in log10 exposure, derived curves extend past the
/// published range, and over what scale their end slope dies out.
///
/// Datasheet plots stop before the film does. Past the frame the last
/// slope is continued and decays exponentially: a model, not data.
const EXTENSION: f64 = 3.0;
const SHOULDER_SCALE: f64 = 1.0;
const TOE_SCALE: f64 = 0.3;

/// Transmittance of the ISO 7589 standard camera lens.
///
/// Film is sensitive to near UV that lenses block: the standard lens
/// passes half of it at 385 nm. Tabulated 350–690 nm; held beyond.
pub fn lens_transmittance(library: &Library) -> Result<Spectrum, Error> {
    let table = library.reference("iso_7589_lens.csv")?;
    Ok(table.curve("transmittance")?.spectrum(Edge::Hold))
}

/// A material ready for the pipeline.
#[derive(Clone, Debug)]
pub struct Emulsion {
    /// The published identity and scalars.
    pub meta: StockMeta,
    /// The illuminant the material is balanced for.
    pub illuminant: Illuminant,
    /// That illuminant as the material meets it (camera films: through
    /// the standard lens), at Y = 1.
    pub reference_light: Spectrum,
    /// Linear spectral sensitivity of the r, g, b records, scaled so
    /// that `reference_light` gives exposure 1 in each.
    pub sensitivity: [Spectrum; 3],
    /// Spectral density of unexposed, processed material.
    pub dmin: Spectrum,
    /// Spectral density per unit amount of cyan, magenta, yellow dye.
    ///
    /// One unit reads as density 1 above D-min in the dye's own
    /// densitometer channel (at low density). For masked negatives the
    /// loss of coloured coupler is part of each spectrum: Kodak plots
    /// them that way ("D-mins subtracted"), with magenta going
    /// negative in the blue.
    pub dyes: [Spectrum; 3],
    /// Dye amount against log10 exposure, per record.
    pub curves: [Curve; 3],
    /// log10 exposure of a normally exposed 18 % gray. Camera films.
    pub gray_log_exposure: Option<f64>,
    /// The densitometer the published curves were read with.
    pub densitometer: Densitometer,
}

impl Emulsion {
    /// Load stock `id` and derive its model.
    pub fn load(library: &Library, id: &str) -> Result<Self, Error> {
        Self::build(library, &Stock::load(library, id)?)
    }

    /// Derive the model of a published stock.
    pub fn build(library: &Library, stock: &Stock) -> Result<Self, Error> {
        let meta = &stock.meta;
        let observer = Observer::cie_1931(library)?;

        // ------------------------------------------------------------
        // Sensitivities, balanced under the reference light
        // ------------------------------------------------------------

        let illuminant = reference_illuminant(meta);
        let reference_light =
            reference_light(library, meta, &illuminant, &observer)?;
        let sensitivity = stock.sensitivity.each_ref().map(|branches| {
            // Each plotted branch keeps falling past its ends
            let linear = branches.iter().fold(Spectrum::ZERO, |sum, branch| {
                sum + branch.spectrum(Edge::Fall).map(|v| 10f64.powf(v))
            });
            linear * (1.0 / linear.dot(&reference_light))
        });

        // ------------------------------------------------------------
        // Dyes, in units of own-channel density
        // ------------------------------------------------------------

        let densitometer = Densitometer::parse(
            library,
            meta.curves
                .densitometry
                .as_deref()
                .unwrap_or(match meta.kind {
                    Kind::Negative | Kind::Intermediate => "status_m",
                    Kind::PrintFilm | Kind::Paper => "status_a",
                }),
        )?;

        let (dmin, dyes) = dye_set(library, stock)?;
        let (_, jacobian) =
            densitometer.density_and_jacobian(&dmin, &dyes, [0.0; 3]);
        let dyes: [Spectrum; 3] =
            std::array::from_fn(|j| dyes[j] * (1.0 / jacobian[j][j]));

        // ------------------------------------------------------------
        // Curves: integral densities → dye amounts
        // ------------------------------------------------------------

        let curves = unmix(&densitometer, &dmin, &dyes, &stock.curves)
            .map_err(|what| Error::data(&meta.id, what))?;

        Ok(Self {
            gray_log_exposure: gray_log_exposure(stock),
            meta: meta.clone(),
            illuminant,
            reference_light,
            sensitivity,
            dmin,
            dyes,
            curves,
            densitometer,
        })
    }

    /// Dye amounts developed by per-record log10 exposures.
    pub fn develop(&self, log_exposure: Vec3) -> Vec3 {
        std::array::from_fn(|k| {
            self.curves[k].eval(log_exposure[k], Edge::Hold)
        })
    }

    /// Spectral density of the material holding these dye amounts.
    pub fn spectral_density(&self, amounts: Vec3) -> Spectrum {
        Spectrum(std::array::from_fn(|i| {
            self.dmin[i]
                + amounts[0] * self.dyes[0][i]
                + amounts[1] * self.dyes[1][i]
                + amounts[2] * self.dyes[2][i]
        }))
    }

    /// Per-record exposure by a light: `∫ light · sensitivity`.
    ///
    /// 1.0 is the exposure by the reference light at Y = 1.
    pub fn exposure(&self, light: &Spectrum) -> Vec3 {
        self.sensitivity.each_ref().map(|s| s.dot(light))
    }

    /// Densitometer reading of the material holding these dye amounts,
    /// as the datasheet would plot it.
    pub fn status_density(&self, amounts: Vec3) -> Vec3 {
        self.densitometer.density(&self.spectral_density(amounts))
    }

    /// Slope of each amount curve at the given log exposure.
    pub fn gamma(&self, log_exposure: f64) -> Vec3 {
        std::array::from_fn(|k| self.curves[k].slope(log_exposure))
    }
}

// ---------------------------------------------------------------------
// Reference light
// ---------------------------------------------------------------------

/// The illuminant a stock's sensitometry assumes.
fn reference_illuminant(meta: &StockMeta) -> Illuminant {
    match (meta.kind, meta.balance) {
        (Kind::Negative, Some(Balance::Tungsten)) => Illuminant::Planck(3200.0),
        (Kind::Negative, _) => Illuminant::parse("d55"),

        // Printers and enlargers burn tungsten-halogen lamps
        _ => Illuminant::Planck(3200.0),
    }
}

/// The reference illuminant as the material meets it, at Y = 1.
fn reference_light(
    library: &Library,
    meta: &StockMeta,
    illuminant: &Illuminant,
    observer: &Observer,
) -> Result<Spectrum, Error> {
    let mut light = illuminant.spectrum(library)?;
    if meta.kind == Kind::Negative {
        light = light * lens_transmittance(library)?;
    }

    Ok(light * (1.0 / observer.cmf[1].dot(&light)))
}

// ---------------------------------------------------------------------
// Dyes
// ---------------------------------------------------------------------

/// D-min and the three dye spectra of a stock, in published units.
///
/// When the datasheet plots only D-min and a midscale neutral, the dye
/// shapes are borrowed from `model.dye_donor` and bent to reproduce
/// the midscale neutral exactly.
fn dye_set(
    library: &Library,
    stock: &Stock,
) -> Result<(Spectrum, [Spectrum; 3]), Error> {
    let meta = &stock.meta;
    let missing = |what: &str| Error::data(&meta.id, what.to_owned());

    // Papers and print films often plot no D-min spectrum: the base
    // is then taken as neutral, at the mean of the curves' minima
    let floor = stock.curves.iter().map(Curve::min).sum::<f64>() / 3.0;
    let dmin = stock
        .dmin
        .as_ref()
        .map_or(Spectrum::ONE * floor, |curve| curve.spectrum(Edge::Hold));

    if let Some(dyes) = &stock.dyes {
        let dyes = dyes.each_ref().map(|curve| curve.spectrum(Edge::Hold));
        return Ok((dmin, dyes));
    }

    // ----------------------------------------------------------------
    // No per-dye curves: borrow shapes from a donor
    // ----------------------------------------------------------------

    let donor_id = stock.model.dye_donor.as_deref().ok_or_else(|| {
        missing("no per-dye curves and no dye_donor in model.toml")
    })?;
    let midscale = stock
        .midscale
        .as_ref()
        .ok_or_else(|| missing("no per-dye curves and no midscale neutral"))?
        .spectrum(Edge::Hold);

    let donor = Stock::load(library, donor_id)?;
    if donor.dyes.is_none() {
        return Err(missing("the dye donor has no per-dye curves either"));
    }
    let (_, donor_dyes) = dye_set(library, &donor)?;

    // Only fit where this stock is actually plotted
    let plotted = stock.midscale.as_ref().unwrap();
    let (lo, hi) = (plotted.lo(), plotted.hi());

    Ok((
        dmin,
        fit_to_midscale(&donor_dyes, &(midscale - dmin), lo, hi),
    ))
}

/// Scale three donor dye shapes to best explain `target` (a midscale
/// neutral above D-min) on `[lo, hi]` nm, then spread what is left
/// over the dyes in proportion to their share at each wavelength.
///
/// The result sums to `target` exactly where it is plotted, and keeps
/// the donor's shapes elsewhere.
fn fit_to_midscale(
    donor: &[Spectrum; 3],
    target: &Spectrum,
    lo: f64,
    hi: f64,
) -> [Spectrum; 3] {
    use crate::math::least_squares;
    use crate::spectrum::{BANDS, wavelength};

    let plotted: Vec<usize> = (0..BANDS)
        .filter(|&i| (lo..=hi).contains(&wavelength(i)))
        .collect();

    let rows: Vec<Vec<f64>> = plotted
        .iter()
        .map(|&i| donor.iter().map(|dye| dye[i]).collect())
        .collect();
    let rhs: Vec<f64> = plotted.iter().map(|&i| target[i]).collect();

    let scale = least_squares(&rows, &rhs).expect("dyes are independent");
    let scaled: [Spectrum; 3] = std::array::from_fn(|j| donor[j] * scale[j]);

    // Shares use magnitudes: masked dyes have negative lobes
    let total = Spectrum(std::array::from_fn(|i| {
        scaled.iter().map(|dye| dye[i].abs()).sum::<f64>().max(1e-6)
    }));
    let fitted = scaled[0] + scaled[1] + scaled[2];
    let residual = Spectrum(std::array::from_fn(|i| {
        match (lo..=hi).contains(&wavelength(i)) {
            true => target[i] - fitted[i],
            false => 0.0,
        }
    }));

    scaled.map(|dye| {
        Spectrum(std::array::from_fn(|i| {
            dye[i] + residual[i] * dye[i].abs() / total[i]
        }))
    })
}

// ---------------------------------------------------------------------
// Curves
// ---------------------------------------------------------------------

/// Turn published integral-density curves into dye-amount curves.
///
/// At each exposure the three amounts are found (Newton) whose
/// spectral sum reads, on the datasheet's densitometer, as the three
/// published densities above their minimum.
fn unmix(
    densitometer: &Densitometer,
    dmin: &Spectrum,
    dyes: &[Spectrum; 3],
    published: &[Curve; 3],
) -> Result<[Curve; 3], String> {
    use crate::math::inverse;

    // Range all three records are plotted over
    let lo = published.iter().map(Curve::lo).fold(f64::MIN, f64::max);
    let hi = published.iter().map(Curve::hi).fold(f64::MAX, f64::min);
    let steps = ((hi - lo) / CURVE_STEP).floor() as usize;
    if steps < 4 {
        return Err("characteristic curves do not overlap".into());
    }

    let floor = published.each_ref().map(Curve::min);
    let (base, _) = densitometer.density_and_jacobian(dmin, dyes, [0.0; 3]);

    let mut xs = Vec::with_capacity(steps + 1);
    let mut amounts: [Vec<f64>; 3] = Default::default();
    let mut guess = [0.0; 3];

    for step in 0..=steps {
        let x = lo + CURVE_STEP * step as f64;
        let target: Vec3 = std::array::from_fn(|k| {
            published[k].eval(x, Edge::Hold) - floor[k]
        });

        let mut a = guess;
        let mut converged = false;
        for _ in 0..50 {
            let (density, jacobian) =
                densitometer.density_and_jacobian(dmin, dyes, a);
            let error: Vec3 =
                std::array::from_fn(|k| density[k] - base[k] - target[k]);

            if error.iter().all(|e| e.abs() < 1e-10) {
                converged = true;
                break;
            }

            let delta = mul_vec(&inverse(&jacobian), error);
            a = std::array::from_fn(|j| a[j] - delta[j]);
        }
        if !converged {
            return Err(format!("unmixing diverged at log exposure {x:.2}"));
        }

        guess = a;
        xs.push(x);
        for j in 0..3 {
            amounts[j].push(a[j]);
        }
    }

    // A record plotted further than the others keeps its own curve
    // there: one more unit of its density is 1 / J_kk of its dye
    let first: Vec3 = std::array::from_fn(|j| amounts[j][0]);
    let (_, jacobian_lo) = densitometer.density_and_jacobian(dmin, dyes, first);
    let (_, jacobian_hi) = densitometer.density_and_jacobian(dmin, dyes, guess);

    Ok(std::array::from_fn(|k| {
        let own = &published[k];
        let below = ((lo - own.lo()) / CURVE_STEP).floor() as usize;
        let above = ((own.hi() - hi) / CURVE_STEP).floor() as usize;

        let mut points = Vec::with_capacity(below + xs.len() + above);

        let at_lo = own.eval(lo, Edge::Hold);
        for step in (1..=below).rev() {
            let x = lo - CURVE_STEP * step as f64;
            let drop = at_lo - own.eval(x, Edge::Hold);
            points.push((x, first[k] - drop / jacobian_lo[k][k]));
        }

        points.extend(xs.iter().copied().zip(amounts[k].iter().copied()));

        let at_hi = own.eval(hi, Edge::Hold);
        for step in 1..=above {
            let x = hi + CURVE_STEP * step as f64;
            let rise = own.eval(x, Edge::Hold) - at_hi;
            points.push((x, guess[k] + rise / jacobian_hi[k][k]));
        }

        let (xs, ys): (Vec<f64>, Vec<f64>) = points.into_iter().unzip();
        extend(&monotone(&xs, ys))
    }))
}

/// Make a digitized curve non-decreasing and start it at zero.
///
/// Flat toes carry digitization ripple of a few 0.001 D, which the
/// unmixing amplifies. A curve that dips is clamped to its running
/// maximum.
fn monotone(xs: &[f64], mut ys: Vec<f64>) -> Curve {
    let floor = ys.iter().copied().fold(f64::INFINITY, f64::min);

    let mut highest = 0.0f64;
    for y in &mut ys {
        highest = highest.max(*y - floor);
        *y = highest;
    }

    Curve::new(xs.iter().copied().zip(ys))
}

/// Continue a curve [`EXTENSION`] past both ends with its end slope
/// decaying away. See the constants for why.
fn extend(curve: &Curve) -> Curve {
    /// Mean slope over the last `span` of abscissa at one end.
    fn end_slope(curve: &Curve, at_start: bool, span: f64) -> f64 {
        let (a, b) = match at_start {
            true => (curve.lo(), curve.lo() + span),
            false => (curve.hi() - span, curve.hi()),
        };
        (curve.eval(b, Edge::Hold) - curve.eval(a, Edge::Hold)) / span
    }

    let steps = (EXTENSION / CURVE_STEP) as usize;
    let toe_slope = end_slope(curve, true, 0.1).max(0.0);
    let shoulder_slope = end_slope(curve, false, 0.1).max(0.0);

    let mut points = Vec::with_capacity(curve.x.len() + 2 * steps);

    for step in (1..=steps).rev() {
        let distance = CURVE_STEP * step as f64;
        let drop =
            toe_slope * TOE_SCALE * (1.0 - (-distance / TOE_SCALE).exp());
        points.push((curve.lo() - distance, (curve.y[0] - drop).max(0.0)));
    }

    points.extend(curve.x.iter().copied().zip(curve.y.iter().copied()));

    let last = curve.y[curve.y.len() - 1];
    for step in 1..=steps {
        let distance = CURVE_STEP * step as f64;
        let rise = shoulder_slope
            * SHOULDER_SCALE
            * (1.0 - (-distance / SHOULDER_SCALE).exp());
        points.push((curve.hi() + distance, last + rise));
    }

    Curve::new(points)
}

// ---------------------------------------------------------------------
// Gray anchor
// ---------------------------------------------------------------------

/// log10 exposure of a normally exposed 18 % gray card.
///
/// Best source first: the datasheet's own mark on the exposure axis;
/// Kodak's "gray card red density" of a normally exposed negative,
/// read back through the red curve; the curves' own ISO speed point.
fn gray_log_exposure(stock: &Stock) -> Option<f64> {
    let meta = &stock.meta;
    if meta.kind != Kind::Negative {
        return None;
    }

    if let Some(marked) = meta.curves.gray_log_exposure {
        return Some(marked);
    }

    if let Some([low, high]) = meta.normal_exposure.gray_card_red_density {
        let red = &stock.curves[0];
        let density = 0.5 * (low + high);

        if density > red.min() && density < red.max() {
            return Some(crate::math::bisect(red.lo(), red.hi(), |x| {
                red.eval(x, Edge::Hold) - density
            }));
        }
    }

    Some(speed_point(&stock.curves) + GRAY_OVER_SPEED_POINT)
}

/// Where a meter puts an 18 % gray, in log10 exposure over the ISO
/// 5800 speed point.
///
/// The standard defines speed as `S = √2 / H_m`; a meter set to `S`
/// gives a gray card `10 / S` lux-seconds at the film (ISO 2721).
/// Together: `10 / √2` times the speed-point exposure, whatever the
/// units of the axis. That is why this rule and not `10 / S` with the
/// speed on the box: some sheets' lux-second axes are off by stops
/// (Fujicolor Pro 800Z reads ISO 134 on its own), and a curve's shape
/// knows where its toe is even when its axis does not.
const GRAY_OVER_SPEED_POINT: f64 = 0.849_485;

/// log10 exposure of the ISO 5800 speed point of a colour negative:
/// the geometric mean of the exposures at which the green record and
/// the slowest record reach 0.15 above their minimum density.
pub fn speed_point(curves: &[Curve; 3]) -> f64 {
    /// Density over the minimum that defines the speed point.
    const CRITERION: f64 = 0.15;

    let reach = curves.each_ref().map(|curve| {
        let aim = curve.min() + CRITERION;
        crate::math::bisect(curve.lo(), curve.hi(), |x| {
            curve.eval(x, Edge::Hold) - aim
        })
    });
    let slowest = reach.iter().copied().fold(f64::MIN, f64::max);

    0.5 * (reach[1] + slowest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speed_point_reads_portra_400_as_iso_400() {
        let stock =
            Stock::load(&Library::Embedded, "kodak_portra_400").unwrap();
        let speed = 2f64.sqrt() / 10f64.powf(speed_point(&stock.curves));

        assert!((speed - 400.0).abs() < 20.0, "ISO {speed:.0}");
    }

    #[test]
    fn monotone_clamps_dips() {
        let curve = monotone(&[0.0, 1.0, 2.0, 3.0], vec![0.2, 0.1, 0.5, 0.4]);
        assert_eq!(curve.y, [0.1, 0.1, 0.4, 0.4]);
    }

    #[test]
    fn extension_decays_to_a_plateau() {
        let line = Curve::new([(0.0, 0.0), (1.0, 0.6), (2.0, 1.2)]);
        let extended = extend(&line);

        assert_eq!(extended.lo(), -EXTENSION);
        assert!((extended.hi() - (2.0 + EXTENSION)).abs() < 1e-9);

        // Plateau is the end value plus slope × scale
        let plateau = 1.2 + 0.6 * SHOULDER_SCALE;
        let top = extended.eval(extended.hi(), Edge::Hold);
        assert!(top < plateau && top > plateau - 0.05);

        // Amounts never go negative on the toe side
        assert!(extended.min() >= 0.0);
    }
}
