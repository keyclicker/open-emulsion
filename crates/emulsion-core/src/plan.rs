//! A recipe resolved into numbers: every table, spectrum and matrix a
//! renderer needs, in the units of one image.
//!
//! A [`Planner`] does all the modelling: it loads stocks, calibrates
//! the exposure and the printer, converts µm to pixels. What is left
//! for a renderer is arithmetic, which is why the CPU reference
//! ([`crate::render`]) and the GPU pipeline can both execute the same
//! plan and be compared pixel by pixel.
//!
//! All values are `f32`: this is what the shaders see.

use crate::colorimetry::{
    Encoding, Illuminant, Observer, RgbSpace, adaptation,
};
use crate::densitometry::Densitometer;
use crate::emulsion::{Emulsion, lens_transmittance};
use crate::image::Pixel;
use crate::lut::Lut;
use crate::math::{Mat3, Vec3, bisect, least_squares, mul_mat, mul_vec, solve};
use crate::recipe::{Format, Recipe};
use crate::spectrum::{BANDS, Curve, Edge, Spectrum};
use crate::stock::{Kind, Stock};
use crate::structure::{
    APERTURE_UM, Grain, Halation, Lens, Sharpness, fit_sharpness,
};
use crate::upsample::Upsampler;
use crate::{Error, Library};

/// A 3×3 matrix as the shaders see it, row-major.
pub type Matrix = [[f32; 3]; 3];

/// A spectral quantity as the shaders see it.
pub type Bands = [f32; BANDS];

/// One Gaussian of the emulsion's scatter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lobe {
    /// Share of each record's exposure this lobe carries.
    pub weight: Pixel,
    /// Standard deviation per record, pixels. 0 leaves it sharp.
    pub sigma: Pixel,
}

/// Halation as a convolution at reduced resolution.
#[derive(Clone, Debug, PartialEq)]
pub struct HalationPlan {
    /// Block size of the downsampling before the convolution.
    pub factor: usize,
    /// Kernel radius in downsampled pixels.
    pub radius: usize,
    /// `(2·radius + 1)²` weights summing to 1.
    pub kernel: Vec<f32>,
    /// Share of each record's exposure that comes back as halo.
    pub strength: Pixel,
}

/// One population of dye clouds, as a filter of white noise.
#[derive(Clone, Debug, PartialEq)]
pub struct CloudPlan {
    /// What the filtered noise is multiplied by: the root of the
    /// population's share of the noise power.
    pub gain: f32,
    /// Taps of the filter along one axis, an odd number, summing
    /// to 1: the clouds as square pixels read them.
    pub taps: Vec<f32>,
}

/// Grain as density noise: a sum of filtered white fields, one per
/// population of dye clouds.
#[derive(Clone, Debug, PartialEq)]
pub struct GrainPlan {
    /// rms one pixel's dye amount would have with no clouds to
    /// correlate it, against that amount, per record. The filters
    /// bring it down to what the pixel has.
    pub sigma: Lut,
    /// The populations of dye clouds.
    pub clouds: Vec<CloudPlan>,
    /// Seed of the pattern.
    pub seed: u32,
}

/// Three dyes on a base, as spectral densities.
#[derive(Clone, Debug, PartialEq)]
pub struct Layers {
    /// Density with no dye formed.
    pub dmin: Bands,
    /// Density per unit of cyan, magenta, yellow.
    pub dyes: [Bands; 3],
}

/// What the positive stage turns its three channel values into.
#[derive(Clone, Debug, PartialEq)]
pub enum Positive {
    /// Channel values are dye amounts of a print, which is then
    /// looked at under a light.
    Print {
        /// The print's dyes.
        layers: Layers,
        /// Viewing light × observer: `XYZ = Σ view[i]·transmittance`,
        /// white at Y = 1.
        view: [Bands; 3],
        /// XYZ → output linear RGB, white normalization included.
        to_rgb: Matrix,
        /// Stray light, added in output linear RGB.
        flare: f32,
    },
    /// Channel values are scene exposures; a matrix takes them to
    /// output linear RGB.
    Direct { to_rgb: Matrix },
}

/// Everything a renderer needs. See the module docs.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    /// µm of film per pixel.
    pub pixel_um: f64,

    // -----------------------------------------------------------------
    // Exposure
    // -----------------------------------------------------------------
    /// Input linear RGB → XYZ adapted to the upsampler's white.
    pub input_to_xyz: Matrix,
    /// Per-record exposure per unit `X + Y + Z`, on the chromaticity
    /// grid of [`crate::upsample`] (row-major, `GRID × GRID`).
    /// Exposure 1.0 is a perfect white under the film's light.
    pub exposure: Vec<Pixel>,

    // -----------------------------------------------------------------
    // Optics in the film
    // -----------------------------------------------------------------
    /// Scatter lobes; empty when pixels are too coarse to show it.
    pub scatter: Vec<Lobe>,
    /// Halation, if the film halates.
    pub halation: Option<HalationPlan>,

    // -----------------------------------------------------------------
    // Development
    // -----------------------------------------------------------------
    /// Dye amounts against log10 exposure: the datasheet curves.
    pub develop: Lut,
    /// The same curves with the inhibition of a uniform neutral taken
    /// back out, so that developing `log exposure − inhibition`
    /// through them lands on [`Plan::develop`] for neutrals.
    pub develop_corrected: Lut,
    /// Log exposure a record loses per unit of blurred dye amount of
    /// each record: `inhibition[receiver][donor]`.
    pub inhibition: Matrix,
    /// Diffusion blur of the inhibitor, pixels.
    pub inhibition_sigma: f32,
    /// Grain, if any.
    pub grain: Option<GrainPlan>,

    // -----------------------------------------------------------------
    // Negative → positive
    // -----------------------------------------------------------------
    /// The negative's dyes.
    pub negative: Layers,
    /// How the negative is seen: per channel, weights over wavelength
    /// summing to 1 (printer light × print sensitivity, or scanner).
    pub transfer: [Bands; 3],
    /// Spread of that light on its way: through the lens of the
    /// scanner or enlarger, then in the print stock. Empty when there
    /// is neither, or pixels are too coarse to show it.
    pub transfer_spread: Vec<Lobe>,
    /// What each channel makes of the log10 transmittance it sees:
    /// a print dye amount or a scene exposure.
    pub response: Lut,
    /// Grain of the print stock, if it has any on record.
    pub print_grain: Option<GrainPlan>,
    /// The positive.
    pub positive: Positive,

    // -----------------------------------------------------------------
    // Output
    // -----------------------------------------------------------------
    /// Encoding of the output colour space.
    pub encoding: Encoding,
}

/// Smallest exposure the pipeline distinguishes from none.
pub const EXPOSURE_FLOOR: f32 = 1e-9;

/// Blurs narrower than this many pixels are skipped.
const MIN_SIGMA_PX: f64 = 0.15;

/// Largest halation kernel radius, in downsampled pixels.
const MAX_HALATION_RADIUS: usize = 24;

/// Downsampling aims at a halo ring this many pixels in radius.
const HALATION_RING_PX: f64 = 5.0;

/// The halation kernel reaches this many ring radii.
const HALATION_REACH: f64 = 4.0;

impl Plan {
    /// Resolve `recipe` for an image of `width × height` pixels in
    /// colour space `input`, to be shown in `output`.
    ///
    /// One plan and no more: a [`Planner`] made for the occasion. Keep
    /// your own to resolve many.
    pub fn new(
        library: &Library,
        recipe: &Recipe,
        input: &RgbSpace,
        output: &RgbSpace,
        width: usize,
        height: usize,
    ) -> Result<Self, Error> {
        Planner::new(library)?.plan(recipe, input, output, width, height)
    }
}

/// Resolves recipes into [`Plan`]s.
///
/// It holds what no recipe changes: the observer, and the spectral
/// upsampler solved for it, which is most of the work of a first plan.
/// A program that renders one look after another keeps its planner.
pub struct Planner {
    library: Library,
    observer: Observer,
    upsampler: Upsampler,
}

impl Planner {
    /// A planner over `library`.
    pub fn new(library: &Library) -> Result<Self, Error> {
        let observer = Observer::cie_1931(library)?;
        let upsampler = Upsampler::new(&observer);

        Ok(Self {
            library: library.clone(),
            observer,
            upsampler,
        })
    }

    /// The library recipes are resolved in.
    pub fn library(&self) -> &Library {
        &self.library
    }

    /// Resolve `recipe` for an image of `width × height` pixels in
    /// colour space `input`, to be shown in `output`.
    pub fn plan(
        &self,
        recipe: &Recipe,
        input: &RgbSpace,
        output: &RgbSpace,
        width: usize,
        height: usize,
    ) -> Result<Plan, Error> {
        let (library, observer) = (&self.library, &self.observer);

        let stock = Stock::load(library, &recipe.film.stock)?;
        if stock.meta.kind != Kind::Negative {
            return Err(Error::Unsupported(format!(
                "{} is not a camera negative",
                stock.meta.id
            )));
        }
        let film = Emulsion::build(library, &stock)?;
        let gray = film.gray_log_exposure.ok_or_else(|| {
            Error::data(&stock.meta.id, "no gray anchor: needs a speed")
        })?;

        let pixel_um =
            Format::parse(&recipe.film.format)?.pixel_um(width, height);

        // Exposure 1.0 is a white; the datasheet axis is lux-seconds
        let axis_offset = gray - 0.18f64.log10();

        let (input_to_xyz, exposure) = exposure_table(
            library,
            recipe,
            input,
            observer,
            &self.upsampler,
            &film,
        )?;

        let sharpness = sharpness_of(library, &stock)?;
        let develop = Development::new(recipe, &film, sharpness, axis_offset);

        let stage = positive_stage(
            library,
            recipe,
            output,
            observer,
            &film,
            axis_offset,
            pixel_um,
        )?;

        Ok(Plan {
            pixel_um,
            input_to_xyz,
            exposure,
            scatter: lobes(
                &scatter_of(recipe.film.scatter, sharpness),
                pixel_um,
            ),
            halation: halation_plan(recipe, &stock, pixel_um),
            develop: develop.first,
            develop_corrected: develop.corrected,
            inhibition: develop.inhibition,
            inhibition_sigma: develop.sigma_um.map_or(0.0, |um| {
                let px = um / pixel_um;
                if px < MIN_SIGMA_PX { 0.0 } else { px as f32 }
            }),
            grain: grain_plan(
                recipe.film.grain,
                recipe.film.seed,
                grain_of(library, &stock, &film)?.map(|grain| {
                    grain.resized(recipe.film.grain_size.max(0.0))
                }),
                &film,
                pixel_um,
            ),
            negative: layers(&film),
            transfer: stage.transfer,
            transfer_spread: stage.spread,
            response: stage.response,
            print_grain: stage.grain,
            positive: stage.positive,
            encoding: output.encoding,
        })
    }
}

/// `f64` matrix → shader matrix.
fn matrix(m: &Mat3) -> Matrix {
    m.map(|row| row.map(|v| v as f32))
}

/// An emulsion's dyes as shader data.
fn layers(emulsion: &Emulsion) -> Layers {
    Layers {
        dmin: emulsion.dmin.to_f32(),
        dyes: emulsion.dyes.each_ref().map(Spectrum::to_f32),
    }
}

// ---------------------------------------------------------------------
// Exposure
// ---------------------------------------------------------------------

/// The input matrix and the chromaticity → exposure table.
fn exposure_table(
    library: &Library,
    recipe: &Recipe,
    input: &RgbSpace,
    observer: &Observer,
    upsampler: &Upsampler,
    film: &Emulsion,
) -> Result<(Matrix, Vec<Pixel>), Error> {
    // Neutral input must land on the flat reflectance
    let adapt = adaptation(input.white, upsampler.white());
    let input_to_xyz = matrix(&mul_mat(&adapt, &input.to_xyz));

    // The light on the film: scene light through filters and lens,
    // metered so that a white is Y = 1
    let filtered = recipe.film.filter != "none";
    let scene_light = match (recipe.film.light.as_str(), filtered) {
        ("balanced", false) => film.reference_light,
        (name, _) => {
            let illuminant = match name {
                "balanced" => film.illuminant.clone(),
                other => Illuminant::parse(other),
            };

            let mut light =
                illuminant.spectrum(library)? * lens_transmittance(library)?;
            for filter in recipe.film.filter.split('+').filter(|f| *f != "none")
            {
                light = light * filter_transmittance(library, filter.trim())?;
            }

            light * (1.0 / observer.cmf[1].dot(&light))
        }
    };

    let gain = 2f64.powf(recipe.film.exposure);
    let table = upsampler.bake(|reflectance| {
        film.exposure(&(*reflectance * scene_light))
            .map(|v| v * gain)
    });

    let table = table.into_iter().map(|e| e.map(|v| v as f32)).collect();
    Ok((input_to_xyz, table))
}

/// Transmittance of a lens filter by its recipe name.
///
/// Looks through `reference/filter_*.csv` (spectral densities) for a
/// column `<name>` or `w<name>`, then for a single-filter file
/// `filter_wratten_<name>.csv`.
fn filter_transmittance(
    library: &Library,
    name: &str,
) -> Result<Spectrum, Error> {
    let density = library
        .list("reference")
        .into_iter()
        .filter(|file| file.starts_with("filter_"))
        .find_map(|file| {
            let table = library.reference(&format!("{file}.csv")).ok()?;
            let single = file == format!("filter_wratten_{name}");

            [name.to_owned(), format!("w{name}")]
                .iter()
                .find_map(|column| table.curve(column).ok())
                .or_else(|| {
                    single.then(|| table.curve("density").ok()).flatten()
                })
        })
        .ok_or_else(|| Error::Unknown {
            kind: "filter",
            name: name.to_owned(),
        })?;

    Ok(density.spectrum(Edge::Hold).transmittance())
}

// ---------------------------------------------------------------------
// Optics
// ---------------------------------------------------------------------

/// A stock's fitted sharpness: from its own MTF, or its donor's.
pub fn sharpness_of(
    library: &Library,
    stock: &Stock,
) -> Result<Option<[Sharpness; 3]>, Error> {
    let fitted = |stock: &Stock| {
        stock
            .mtf
            .as_ref()
            .map(|mtf| fit_sharpness(mtf, stock.meta.mtf.square_wave()).records)
    };

    match (&stock.mtf, &stock.model.mtf_donor) {
        (Some(_), _) => Ok(fitted(stock)),
        (None, Some(donor)) => Ok(fitted(&Stock::load(library, donor)?)),
        (None, None) => Ok(None),
    }
}

/// One Gaussian of an optical spread, on the film.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spread {
    /// Share of each channel's light it carries.
    weight: Vec3,
    /// Standard deviation per channel, µm.
    um: Vec3,
}

/// The two Gaussians of an emulsion's scatter, `amount` times as wide
/// as fitted. None for a stock with no MTF on record, or no amount.
fn scatter_of(amount: f64, sharpness: Option<[Sharpness; 3]>) -> Vec<Spread> {
    let Some(records) = sharpness.filter(|_| amount > 0.0) else {
        return Vec::new();
    };

    let core = Spread {
        weight: records.map(|r| r.core_weight),
        um: records.map(|r| amount * r.core_um),
    };
    let tail = Spread {
        weight: records.map(|r| 1.0 - r.core_weight),
        um: records.map(|r| amount * r.tail_um),
    };

    vec![core, tail]
}

/// `spreads` of light that came through `lens`: Gaussians convolve
/// into Gaussians, variances add. A lens with nothing behind it is
/// one spread of its own.
fn through(lens: Option<Lens>, spreads: Vec<Spread>) -> Vec<Spread> {
    let Some(lens) = lens else {
        return spreads;
    };
    let lens_um = lens.sigma_um();

    if spreads.is_empty() {
        return vec![Spread {
            weight: [1.0; 3],
            um: lens_um,
        }];
    }

    spreads
        .into_iter()
        .map(|spread| Spread {
            weight: spread.weight,
            um: std::array::from_fn(|k| spread.um[k].hypot(lens_um[k])),
        })
        .collect()
}

/// Spreads as blurs of an image with pixels of `pixel_um`. Empty if
/// nothing would be visible.
fn lobes(spreads: &[Spread], pixel_um: f64) -> Vec<Lobe> {
    let to_px = |um: f64| {
        let px = um / pixel_um;
        if px < MIN_SIGMA_PX { 0.0 } else { px as f32 }
    };

    let lobes: Vec<Lobe> = spreads
        .iter()
        .map(|spread| Lobe {
            weight: spread.weight.map(|w| w as f32),
            sigma: spread.um.map(to_px),
        })
        .collect();

    let visible = |lobe: &Lobe| lobe.sigma.iter().any(|&s| s > 0.0);
    match lobes.iter().any(visible) {
        true => lobes,
        false => Vec::new(),
    }
}

/// The lens of a recipe's transfer: the one it names, or the one its
/// kind of transfer has. `positive` is the kind of the print stock,
/// if there is a print.
fn lens_of(
    recipe: &Recipe,
    scanned: bool,
    positive: Option<Kind>,
) -> Result<Option<Lens>, Error> {
    match recipe.transfer.lens.as_str() {
        "none" => Ok(None),

        "auto" => Ok(match (scanned, positive) {
            (true, _) => Some(Lens::SCANNER),
            (false, Some(Kind::Paper)) => Some(Lens::ENLARGER),

            // Print film is contact printed: no lens in between
            (false, _) => None,
        }),

        other => match other.parse::<f64>() {
            Ok(mtf50) if mtf50 > 0.0 => Ok(Some(Lens::new(mtf50))),
            _ => Err(Error::Unknown {
                kind: "lens",
                name: other.to_owned(),
            }),
        },
    }
}

/// Halation kernel and strength for this pixel size.
fn halation_plan(
    recipe: &Recipe,
    stock: &Stock,
    pixel_um: f64,
) -> Option<HalationPlan> {
    let antihalation = match recipe.film.antihalation.as_str() {
        "stock" => None,
        other => Some(other),
    };
    let halation = Halation::of(stock, antihalation)?;

    let scale = recipe.film.halation * halation.survival();
    let strength = halation.strength.map(|s| (s * scale) as f32);
    if strength.iter().all(|&s| s < 1e-5) {
        return None;
    }

    let ring_px = halation.ring_um() / pixel_um;
    let factor = ((ring_px / HALATION_RING_PX).floor() as usize).max(1);
    let cell_um = pixel_um * factor as f64;

    let reach = HALATION_REACH * halation.ring_um() / cell_um;
    let radius = (reach.ceil() as usize).clamp(1, MAX_HALATION_RADIUS);
    let side = 2 * radius + 1;

    // Sample the radial profile over each kernel cell (4×4 points)
    let mut kernel = vec![0.0f64; side * side];
    for ky in 0..side {
        for kx in 0..side {
            let mut sum = 0.0;
            for sy in 0..4 {
                for sx in 0..4 {
                    let dx = kx as f64 - radius as f64
                        + (sx as f64 + 0.5) / 4.0
                        - 0.5;
                    let dy = ky as f64 - radius as f64
                        + (sy as f64 + 0.5) / 4.0
                        - 0.5;
                    sum += halation.profile(dx.hypot(dy) * cell_um);
                }
            }
            kernel[ky * side + kx] = sum;
        }
    }
    let total: f64 = kernel.iter().sum();

    Some(HalationPlan {
        factor,
        radius,
        kernel: kernel.iter().map(|v| (v / total) as f32).collect(),
        strength,
    })
}

// ---------------------------------------------------------------------
// Development
// ---------------------------------------------------------------------

/// Curves and inhibition of the two-pass development.
struct Development {
    first: Lut,
    corrected: Lut,
    inhibition: Matrix,
    sigma_um: Option<f64>,
}

impl Development {
    /// Split the fitted neutral inhibition `m` of each record between
    /// the record itself and the other two (`recipe.film.interimage`),
    /// and derive the curves that keep neutrals on the datasheet.
    fn new(
        recipe: &Recipe,
        film: &Emulsion,
        sharpness: Option<[Sharpness; 3]>,
        axis_offset: f64,
    ) -> Self {
        let lo = film.curves.iter().map(Curve::lo).fold(f64::MAX, f64::min);
        let hi = film.curves.iter().map(Curve::hi).fold(f64::MIN, f64::max);
        let (u_lo, u_hi) = (lo - axis_offset, hi - axis_offset);

        let develop = |u: f64| film.develop([u + axis_offset; 3]);
        let first = Lut::from_fn(u_lo, u_hi, develop);

        // m is a slope ratio at mid scale: per unit of dye amount it
        // is m / gamma there
        let gray = film.gray_log_exposure.expect("camera film");
        let gamma = film.gamma(gray).map(|g| g.max(0.05));

        let share = recipe.film.interimage.clamp(0.0, 1.0);
        let amount = recipe.film.adjacency.max(0.0);
        let inhibition: Mat3 = std::array::from_fn(|receiver| {
            std::array::from_fn(|donor| {
                let m = sharpness.map_or(0.0, |s| s[receiver].inhibition);
                let split = match receiver == donor {
                    true => 1.0 - share,
                    false => share / 2.0,
                };
                amount * m * split / gamma[donor]
            })
        });

        // Neutral: developing u − I(u) must give develop(u)
        let steps = 4 * Lut::SIZE;
        let corrected: [Curve; 3] = std::array::from_fn(|k| {
            let mut points: Vec<(f64, f64)> = Vec::with_capacity(steps);

            for step in 0..steps {
                let u = u_lo + (u_hi - u_lo) * step as f64 / (steps - 1) as f64;
                let amounts = develop(u);
                let inhibited = mul_vec(&inhibition, amounts)[k];

                let x = u - inhibited;
                if points.last().is_none_or(|last| x > last.0 + 1e-9) {
                    points.push((x, amounts[k]));
                }
            }

            Curve::new(points)
        });

        Self {
            first,
            corrected: Lut::from_curves(&corrected, u_lo, u_hi),
            inhibition: matrix(&inhibition),
            sigma_um: sharpness
                .filter(|_| amount > 0.0)
                .map(|s| s[0].diffusion_um),
        }
    }
}

/// A stock's grain for this pixel size, `amount` times as published.
fn grain_plan(
    amount: f64,
    seed: u32,
    grain: Option<Grain>,
    emulsion: &Emulsion,
    pixel_um: f64,
) -> Option<GrainPlan> {
    let grain = grain.filter(|_| amount > 0.0)?;

    // Selwyn: σ·√area is constant, for clouds far smaller than both
    // areas. The published σ is what its aperture reads of these
    let aperture = std::f64::consts::PI * (APERTURE_UM / 2.0).powi(2);
    let read = grain.aperture_reading() * pixel_um * pixel_um;
    let scale = amount * (aperture / read).sqrt();

    let top = emulsion
        .curves
        .iter()
        .map(Curve::max)
        .fold(f64::MIN, f64::max);
    let sigma = Lut::from_fn(0.0, top, |amount| {
        std::array::from_fn(|k| scale * grain.sigma[k].eval(amount, Edge::Hold))
    });

    let clouds = grain
        .clouds
        .iter()
        .filter(|cloud| cloud.share > 0.0)
        .map(|cloud| CloudPlan {
            gain: cloud.share.sqrt() as f32,
            taps: cloud_taps(cloud.sigma_um() / pixel_um),
        })
        .collect();

    Some(GrainPlan {
        sigma,
        clouds,
        seed,
    })
}

/// Taps smaller than this share of the middle one are dropped.
const TAP_FLOOR: f64 = 1e-4;

/// Taps of the filter that gives white noise the covariance of
/// Gaussian clouds, `sigma` pixels in standard deviation, as square
/// pixels read them.
///
/// A pixel averages the film over its square. Along one axis, the
/// pixels `m` apart then share `C[m] = ∫ tri(x − m)·g(x) dx`: the
/// clouds' own covariance, a Gaussian `g` of variance `2σ²`, weighed
/// by the overlap of two unit boxes. The taps are the symmetric filter
/// whose autocorrelation is `C`, the root of its spectrum. They sum
/// to 1, as `C` does: an area of many pixels reads what it would read
/// of white noise.
fn cloud_taps(sigma: f64) -> Vec<f32> {
    if sigma <= 0.0 {
        return vec![1.0];
    }
    let spread = std::f64::consts::SQRT_2 * sigma;
    let gaussian = |x: f64| {
        (-0.5 * (x / spread).powi(2)).exp()
            / (spread * std::f64::consts::TAU.sqrt())
    };

    // The covariance, by Simpson's rule on each side of a triangle
    let reach = (5.0 * spread).ceil() as usize + 1;
    let panels = 2 * (4.0 / spread).ceil().max(4.0) as usize;
    let covariance: Vec<f64> = (0..=reach)
        .map(|m| {
            let m = m as f64;
            let step = 1.0 / panels as f64;

            (0..=panels)
                .map(|i| {
                    let t = i as f64 * step;
                    let simpson = match i {
                        0 => 1.0,
                        i if i == panels => 1.0,
                        i if i % 2 == 1 => 4.0,
                        _ => 2.0,
                    };

                    // tri is 1 − t at a distance t, either side of m
                    let sides = gaussian(m - t) + gaussian(m + t);
                    simpson * (1.0 - t) * sides * step / 3.0
                })
                .sum()
        })
        .collect();

    // Its spectrum, on a period long enough not to wrap
    let period = (8 * (reach + 1)).next_power_of_two();
    let angle = |k: usize, n: usize| {
        std::f64::consts::TAU * ((k * n) % period) as f64 / period as f64
    };
    let root: Vec<f64> = (0..period)
        .map(|k| {
            let power = covariance[0]
                + 2.0
                    * (1..=reach)
                        .map(|m| covariance[m] * angle(k, m).cos())
                        .sum::<f64>();

            power.max(0.0).sqrt()
        })
        .collect();

    // Back to taps, one side of the symmetric filter
    let side: Vec<f64> = (0..period / 2)
        .map(|n| {
            (0..period)
                .map(|k| root[k] * angle(k, n).cos())
                .sum::<f64>()
                / period as f64
        })
        .collect();
    let radius = side
        .iter()
        .rposition(|tap| tap.abs() >= TAP_FLOOR * side[0])
        .unwrap_or(0);

    let total = side[0] + 2.0 * side[1..=radius].iter().sum::<f64>();
    (0..=2 * radius)
        .map(|tap| (side[tap.abs_diff(radius)] / total) as f32)
        .collect()
}

/// A stock's granularity: measured curves, a donor's curves scaled,
/// or the one published number.
pub fn grain_of(
    library: &Library,
    stock: &Stock,
    film: &Emulsion,
) -> Result<Option<Grain>, Error> {
    if let Some(rms) = &stock.granularity {
        return Ok(Some(measured_grain(stock, film, rms)));
    }

    if let Some(donor_id) = &stock.model.grain_donor {
        let donor = Stock::load(library, donor_id)?;
        let rms = donor.granularity.as_ref().ok_or_else(|| {
            Error::data(donor_id, "grain donor has no granularity curves")
        })?;
        let donor_film = Emulsion::build(library, &donor)?;

        let grain = measured_grain(&donor, &donor_film, rms);
        let scale = stock
            .model
            .grain_rms
            .map_or(1.0, |target| target * 1e-3 / grain.visual(1.0));

        return Ok(Some(grain.scaled(scale)));
    }

    Ok(stock.meta.granularity.rms.map(Grain::from_rms))
}

/// Granularity curves re-indexed from exposure to dye amount.
///
/// Cine sheets draw the density the granularity was read at in the
/// same figure; one unit of that density above its minimum is one
/// unit of dye amount, to the accuracy of the figure.
fn measured_grain(stock: &Stock, film: &Emulsion, rms: &[Curve; 3]) -> Grain {
    let amounts = match &stock.granularity_density {
        Some(density) => density.each_ref().map(|curve| {
            let floor = curve.min();
            curve.map(|d| d - floor)
        }),
        None => film.curves.clone(),
    };

    Grain::from_curves(rms, &amounts)
}

// ---------------------------------------------------------------------
// Negative → positive
// ---------------------------------------------------------------------

/// First entry of the response table: log10 transmittance of the
/// densest negative the table resolves.
const RESPONSE_LO: f64 = -6.0;

/// Printer points per log10 exposure: one point is 0.025 log E.
const POINT: f64 = 0.025;

/// The straight-line part of a negative's curve, as log10 exposure
/// under and over mid gray: one stop under to three stops over.
const STRAIGHT_LINE: (f64, f64) = (0.3, 0.9);

/// Neutral exposures sampled to calibrate a scanner against a print.
const NEUTRAL_STEPS: usize = 512;

/// Everything after the negative.
struct PositiveStage {
    transfer: [Bands; 3],
    spread: Vec<Lobe>,
    response: Lut,
    grain: Option<GrainPlan>,
    positive: Positive,
}

/// Seed of the print's grain, given the film's: the two patterns must
/// not coincide.
fn print_seed(film_seed: u32) -> u32 {
    film_seed ^ 0x7072_696e
}

/// The transfer weights, the response table and the positive.
fn positive_stage(
    library: &Library,
    recipe: &Recipe,
    output: &RgbSpace,
    observer: &Observer,
    film: &Emulsion,
    axis_offset: f64,
    pixel_um: f64,
) -> Result<PositiveStage, Error> {
    let scanned = match recipe.transfer.kind.as_str() {
        "optical" => false,
        "scan" => true,
        other => {
            return Err(Error::Unknown {
                kind: "transfer",
                name: other.to_owned(),
            });
        }
    };

    // What a channel sees of a neutral exposed `u` (log10, white = 0)
    let seen = |eyes: &Densitometer, u: f64| -> Vec3 {
        let amounts = film.develop([u + axis_offset; 3]);
        eyes.transmittance(&film.spectral_density(amounts).transmittance())
            .map(f64::log10)
    };
    let scanner = match scanned {
        true => Some(scanner(library, &recipe.transfer.scanner)?),
        false => None,
    };

    // ----------------------------------------------------------------
    // No print: the scan is inverted to scene exposure
    // ----------------------------------------------------------------

    if recipe.print.stock == "none" {
        let scanner = scanner.ok_or_else(|| {
            Error::Unsupported("print.stock = \"none\" needs a scan".into())
        })?;

        let response = match recipe.transfer.inversion.as_str() {
            // The whole neutral curve, inverted
            "exact" => neutral_response(film, axis_offset, |u| {
                (seen(&scanner, u), [10f64.powf(u); 3])
            }),

            "gamma" => {
                let gray = 0.18f64.log10();
                let at_gray = seen(&scanner, gray);
                let base = scanner
                    .transmittance(&film.dmin.transmittance())
                    .map(f64::log10);

                // Slope of the straight line: one stop under gray to
                // three over
                let (low, high) = (
                    seen(&scanner, gray - STRAIGHT_LINE.0),
                    seen(&scanner, gray + STRAIGHT_LINE.1),
                );
                let span = STRAIGHT_LINE.0 + STRAIGHT_LINE.1;
                let gamma: Vec3 =
                    std::array::from_fn(|k| (low[k] - high[k]) / span);

                // Density over gray, divided by gamma, is log exposure
                // over gray; clear film is black
                let invert = |x: f64, k: usize| {
                    0.18 * 10f64.powf((at_gray[k] - x) / gamma[k])
                };
                Lut::from_fn(RESPONSE_LO, 0.0, |x| {
                    std::array::from_fn(|k| {
                        (invert(x, k) - invert(base[k], k)).max(0.0)
                    })
                })
            }

            other => {
                return Err(Error::Unknown {
                    kind: "inversion",
                    name: other.to_owned(),
                });
            }
        };
        let to_rgb = exposure_to_rgb(library, output, observer, film)?;
        let lens = lens_of(recipe, scanned, None)?;

        return Ok(PositiveStage {
            transfer: scanner.products.each_ref().map(Spectrum::to_f32),
            spread: lobes(&through(lens, Vec::new()), pixel_um),
            response,
            grain: None,
            positive: Positive::Direct { to_rgb },
        });
    }

    // ----------------------------------------------------------------
    // A print, exposed optically or from the scan
    // ----------------------------------------------------------------

    let print_stock = Stock::load(library, &recipe.print.stock)?;
    let reflective = match print_stock.meta.kind {
        Kind::PrintFilm => false,
        Kind::Paper => true,
        _ => {
            return Err(Error::Unsupported(format!(
                "{} is not a print material",
                print_stock.meta.id
            )));
        }
    };
    let print = Emulsion::build(library, &print_stock)?;

    let printer_light = printer_light(library, &recipe.transfer.light)?;
    let printer =
        Densitometer::new(print.sensitivity.map(|s| s * printer_light));

    let view = View::new(library, recipe, observer, reflective)?;

    // The printer is timed so the reference gray prints to the aim
    let density = match recipe.print.density {
        d if d > 0.0 => d,
        _ if reflective => 0.75,
        _ => 1.0,
    };
    let aim = view.neutral(&print, density);
    let reference = seen(&printer, recipe.print.reference.log10());

    let shift: Vec3 = std::array::from_fn(|k| {
        let curve = &print.curves[k];
        let aim_exposure = bisect(curve.lo(), curve.hi(), |x| {
            curve.eval(x, Edge::Hold) - aim[k]
        });

        let trim = POINT * recipe.print.balance[k]
            + 2f64.log10() * recipe.print.exposure;
        aim_exposure + trim - reference[k]
    });
    let print_response = |x: Vec3| -> Vec3 {
        std::array::from_fn(|k| {
            print.curves[k].eval(x[k] + shift[k], Edge::Hold)
        })
    };

    let (eyes, response) = match scanner {
        None => {
            let response =
                Lut::from_fn(RESPONSE_LO, 0.0, |x| print_response([x; 3]));
            (printer, response)
        }

        // The scanner is calibrated on neutrals to what the print
        // stock would have seen: grays print as in the optical path,
        // colours differ by the scanner's crosstalk
        Some(scanner) => {
            let response = neutral_response(film, axis_offset, |u| {
                (seen(&scanner, u), print_response(seen(&printer, u)))
            });
            (scanner, response)
        }
    };

    // A contact print is the size of the negative: the print stock's
    // structure is on the same scale. Paper sheets publish none.
    let sharpness = sharpness_of(library, &print_stock)?;
    let scatter = scatter_of(recipe.print.scatter, sharpness);
    let lens = lens_of(recipe, scanned, Some(print_stock.meta.kind))?;

    Ok(PositiveStage {
        transfer: eyes.products.each_ref().map(Spectrum::to_f32),
        spread: lobes(&through(lens, scatter), pixel_um),
        response,
        grain: grain_plan(
            recipe.print.grain,
            print_seed(recipe.film.seed),
            grain_of(library, &print_stock, &print)?,
            &print,
            pixel_um,
        ),
        positive: view.positive(&print, output, recipe),
    })
}

/// A response table through samples along the film's neutral scale:
/// `sample(u)` gives, per channel, the log10 transmittance seen and
/// the value it should produce.
fn neutral_response(
    film: &Emulsion,
    axis_offset: f64,
    sample: impl Fn(f64) -> (Vec3, Vec3),
) -> Lut {
    let lo = film.curves.iter().map(Curve::lo).fold(f64::MAX, f64::min);
    let hi = film.curves.iter().map(Curve::hi).fold(f64::MIN, f64::max);

    // More exposure, denser negative: walk down so x increases
    let samples: Vec<(Vec3, Vec3)> = (0..NEUTRAL_STEPS)
        .rev()
        .map(|step| {
            let t = step as f64 / (NEUTRAL_STEPS - 1) as f64;
            sample(lo - axis_offset + t * (hi - lo))
        })
        .collect();

    let curves: [Curve; 3] = std::array::from_fn(|k| {
        let mut points: Vec<(f64, f64)> = Vec::with_capacity(samples.len());
        for (x, value) in &samples {
            if points.last().is_none_or(|last| x[k] > last.0 + 1e-9) {
                points.push((x[k], value[k]));
            }
        }
        Curve::new(points)
    });

    Lut::from_curves(&curves, RESPONSE_LO, 0.0)
}

/// Light of the printer: a name or an illuminant.
pub fn printer_light(library: &Library, name: &str) -> Result<Spectrum, Error> {
    match name {
        // Bell & Howell Model C additive lamphouse behind a Wratten 2B
        "printer" => Ok(library
            .reference("smpte_2065_2_influx.csv")?
            .curve("power")?
            .spectrum(Edge::Zero)),

        // Tungsten-halogen enlarger lamp
        "enlarger" => Ok(Spectrum::planck(3000.0)),

        other => Illuminant::parse(other).spectrum(library),
    }
}

/// LED peaks of the film scanners with published wavelengths
/// (Flueckiger et al. 2018): red, green, blue, nm.
const SCANNER_LEDS: &[(&str, [f64; 3])] = &[
    ("arriscan", [660.0, 540.0, 450.0]),
    ("scanity", [660.0, 530.0, 445.0]),
];

/// Width of a scanner LED band, nm. Not published per scanner; the
/// same source describes its narrow bands as 20 nm wide.
const LED_FWHM_NM: f64 = 20.0;

/// A scanner's channel weights (light × sensor) by recipe name.
pub fn scanner(library: &Library, name: &str) -> Result<Densitometer, Error> {
    if let Some((_, peaks)) = SCANNER_LEDS.iter().find(|(n, _)| *n == name) {
        let bands = peaks.map(|peak| Spectrum::gaussian(peak, LED_FWHM_NM));
        return Ok(Densitometer::new(bands));
    }

    // camera:<camera>:<backlight>, e.g. camera:nikon_d850:led_b3
    if let Some(rest) = name.strip_prefix("camera:") {
        let (camera, backlight) = rest.split_once(':').ok_or_else(|| {
            Error::Unsupported("scanner camera:<camera>:<backlight>".into())
        })?;

        let sensor = library
            .reference(&format!("camera_{camera}.csv"))?
            .curves(["r", "g", "b"])?
            .map(|curve| curve.spectrum(Edge::Zero));
        let light = match library
            .reference("cie_illuminant_led.csv")?
            .curve(backlight)
        {
            Ok(led) => led.spectrum(Edge::Zero),
            Err(_) => Illuminant::parse(backlight).spectrum(library)?,
        };

        return Ok(Densitometer::new(sensor.map(|s| s * light)));
    }

    match name {
        "apd" => Densitometer::apd(library),
        other => Densitometer::parse(library, other),
    }
}

/// Matrix from film exposures to output linear RGB: the least-squares
/// colorimetric fit over the ColorChecker patches under the film's
/// light, the way a camera is profiled. Neutrals are held exactly:
/// equal exposures map to the white.
fn exposure_to_rgb(
    library: &Library,
    output: &RgbSpace,
    observer: &Observer,
    film: &Emulsion,
) -> Result<Matrix, Error> {
    let chart = library.reference("target_colorchecker_classic.csv")?;
    let light = &film.reference_light;
    let white = observer.xyz_relative(light, light);

    let (mut exposures, mut tristimuli) = (Vec::new(), Vec::new());
    for name in chart.names().iter().skip(1) {
        let Ok(reflectance) = chart.curve(name) else {
            continue;
        };
        let patch = reflectance.spectrum(Edge::Hold) * *light;

        exposures.push(film.exposure(&patch));
        tristimuli.push(observer.xyz_relative(&patch, light));
    }

    // Each row sums to its white component, which leaves two free
    // coefficients per row: fit those
    let reduced: Vec<Vec<f64>> = exposures
        .iter()
        .map(|e| vec![e[0] - e[2], e[1] - e[2]])
        .collect();

    let rows: Mat3 = std::array::from_fn(|i| {
        let targets: Vec<f64> = exposures
            .iter()
            .zip(&tristimuli)
            .map(|(e, xyz)| xyz[i] - white[i] * e[2])
            .collect();
        let fit = least_squares(&reduced, &targets).expect("patches span RGB");

        [fit[0], fit[1], white[i] - fit[0] - fit[1]]
    });

    let adapt = adaptation(white, output.white);
    Ok(matrix(&mul_mat(&output.from_xyz, &mul_mat(&adapt, &rows))))
}

// ---------------------------------------------------------------------
// Viewing
// ---------------------------------------------------------------------

/// A print seen under a light.
pub struct View {
    /// Light × colour-matching function, white at Y = 1.
    pub weights: [Spectrum; 3],
    /// Tristimulus of the bare light.
    pub white: Vec3,
}

impl View {
    /// The viewing condition of a recipe: its light, or xenon
    /// projection for film and D50 for paper.
    pub fn new(
        library: &Library,
        recipe: &Recipe,
        observer: &Observer,
        reflective: bool,
    ) -> Result<Self, Error> {
        let name = match (recipe.view.light.as_str(), reflective) {
            ("auto", true) => "d50",
            ("auto", false) => "lamp_xenon_kinoton_75p",
            (name, _) => name,
        };
        let light = Illuminant::parse(name).spectrum(library)?;

        let scale = 1.0 / observer.cmf[1].dot(&light);
        let weights = observer.cmf.map(|cmf| cmf * light * scale);
        let white = weights.each_ref().map(Spectrum::integral);

        Ok(Self { weights, white })
    }

    /// Tristimulus of a print holding these dye amounts.
    pub fn xyz(&self, print: &Emulsion, amounts: Vec3) -> Vec3 {
        let transmittance = print.spectral_density(amounts).transmittance();
        self.weights.each_ref().map(|w| w.dot(&transmittance))
    }

    /// Dye amounts of the neutral of visual density `density`: the
    /// colour of the light itself at `10^-density` of its luminance.
    pub fn neutral(&self, print: &Emulsion, density: f64) -> Vec3 {
        let target = self.white.map(|w| w * 10f64.powf(-density));

        let mut amounts = [density; 3];
        for _ in 0..50 {
            let xyz = self.xyz(print, amounts);
            let error: Vec<f64> =
                (0..3).map(|i| xyz[i] / target[i] - 1.0).collect();
            if error.iter().all(|e| e.abs() < 1e-10) {
                break;
            }

            // Forward-difference Jacobian of the relative error
            let jacobian: Vec<Vec<f64>> = (0..3)
                .map(|i| {
                    (0..3)
                        .map(|j| {
                            let mut moved = amounts;
                            moved[j] += 1e-6;
                            let shifted =
                                self.xyz(print, moved)[i] / target[i] - 1.0;
                            (shifted - error[i]) / 1e-6
                        })
                        .collect()
                })
                .collect();

            let Some(step) = solve(jacobian, error) else {
                break;
            };
            for j in 0..3 {
                amounts[j] -= step[j];
            }
        }

        amounts
    }

    /// The positive stage for a print shown in `output`.
    fn positive(
        &self,
        print: &Emulsion,
        output: &RgbSpace,
        recipe: &Recipe,
    ) -> Positive {
        // The viewer is adapted to the light; display white is either
        // that light or the clear base under it
        let gain = match recipe.view.white.as_str() {
            "light" => 1.0,
            _ => 1.0 / self.xyz(print, [0.0; 3])[1],
        };

        let adapt = adaptation(self.white, output.white);
        let to_rgb =
            mul_mat(&output.from_xyz, &adapt).map(|row| row.map(|v| v * gain));

        Positive::Print {
            layers: layers(print),
            view: self
                .weights
                .each_ref()
                .map(|w| (*w * crate::spectrum::LAMBDA_STEP).to_f32()),
            to_rgb: matrix(&to_rgb),
            flare: (recipe.view.flare * gain) as f32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `C[m]` of [`cloud_taps`] by brute force: a midpoint rule fine
    /// enough for any `sigma` tested.
    fn covariance(sigma: f64, m: usize) -> f64 {
        let spread = std::f64::consts::SQRT_2 * sigma;
        let steps = 200_000;

        (0..steps)
            .map(|i| {
                let t = -1.0 + 2.0 * (i as f64 + 0.5) / steps as f64;
                let x = m as f64 + t;
                let gaussian = (-0.5 * (x / spread).powi(2)).exp()
                    / (spread * std::f64::consts::TAU.sqrt());

                (1.0 - t.abs()) * gaussian * 2.0 / steps as f64
            })
            .sum()
    }

    #[test]
    fn cloud_taps_have_the_covariance_of_clouds_under_pixels() {
        for sigma in [0.05, 0.15, 0.35, 0.8, 2.0, 5.0] {
            let taps: Vec<f64> =
                cloud_taps(sigma).iter().map(|&tap| tap as f64).collect();
            assert!(taps.len() % 2 == 1);

            // A large area reads what it would of white noise
            let total: f64 = taps.iter().sum();
            assert!((total - 1.0).abs() < 1e-6, "σ {sigma}: sum {total}");

            // And pixels m apart share what the clouds make them share
            for m in 0..4 {
                let shared: f64 = taps
                    .iter()
                    .zip(taps.iter().skip(m))
                    .map(|(a, b)| a * b)
                    .sum();
                let exact = covariance(sigma, m);
                assert!(
                    (shared - exact).abs() < 2e-3 * covariance(sigma, 0),
                    "σ {sigma}, {m} apart: {shared} for {exact}"
                );
            }
        }

        // No clouds: white noise as it is
        assert_eq!(cloud_taps(0.0), vec![1.0]);
    }
}
