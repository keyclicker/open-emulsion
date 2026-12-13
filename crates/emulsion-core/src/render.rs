//! The CPU reference renderer: a [`Plan`] executed in plain Rust.
//!
//! This is the specification of the pipeline. `emulsion-gpu` runs the
//! same stages in WGSL and is tested against these functions, stage
//! by stage. Arithmetic is `f32` throughout, as on the GPU.
//!
//! At 24 MP a full-size image is 288 MB, so memory is spent as on the
//! GPU: a stage takes its input by value and lets each image go once
//! it is read for the last time, and a step that needs nothing but the
//! pixel it replaces works in place. The most held at once is four: a
//! blur's source, its two passes, and the image it is added to or
//! that waits for it; five in the print stock when there is grain,
//! which waits beside the image as it is spread.
//!
//! Grain is not in the image but beside it: a zero-mean image of the
//! change it makes, in the units of the stage it has reached. Each
//! stage after the negative passes it on through its derivative at
//! the mean, so a patch keeps its grainless mean at every pixel size,
//! up to the display, which clips what grain takes below black.
//! Noise added to density and carried through the stages as is would
//! not average out: every curve after it bends it, by an amount that
//! grows as pixels shrink, and colour would follow the film format.

use rayon::prelude::*;

use crate::colorimetry::Encoding;
use crate::image::{Image, Pixel};
use crate::noise;
use crate::plan::{
    Bands, EXPOSURE_FLOOR, GrainPlan, Layers, Lobe, Matrix, Plan, Positive,
};
use crate::spectrum::BANDS;
use crate::upsample::{GRID, X_MAX, Y_MAX};

/// `ln 10`: densities are base-10 logs.
const LN_10: f32 = std::f32::consts::LN_10;

/// Smallest channel transmittance the response table is asked about.
const DARKEST: f32 = 1e-12;

/// Run the whole pipeline: scene-linear input → encoded output.
pub fn render(plan: &Plan, input: &Image) -> Image {
    let exposure = scatter(plan, expose(plan, input));
    let negative = develop(plan, exposure);
    let grain = grain(plan, &negative);

    print(plan, negative, grain)
}

// ---------------------------------------------------------------------
// Exposure
// ---------------------------------------------------------------------

/// Scene-linear RGB → exposure of the three records.
///
/// 1.0 is the exposure a perfect white would give under the film's
/// light at the recipe's exposure setting.
pub fn expose(plan: &Plan, input: &Image) -> Image {
    input.map(|rgb| {
        let xyz = transform(&plan.input_to_xyz, rgb);
        let sum = xyz[0] + xyz[1] + xyz[2];

        // No light, or not a number: nothing reaches the film
        if !(sum > 0.0 && sum.is_finite()) {
            return [0.0; 3];
        }

        let per_unit =
            chromaticity_lookup(&plan.exposure, xyz[0] / sum, xyz[1] / sum);
        per_unit.map(|v| (v * sum).max(0.0))
    })
}

/// `m · v`.
fn transform(m: &Matrix, v: Pixel) -> Pixel {
    std::array::from_fn(|i| m[i][0] * v[0] + m[i][1] * v[1] + m[i][2] * v[2])
}

/// Bilinear lookup in a `GRID × GRID` chromaticity table.
fn chromaticity_lookup(table: &[Pixel], x: f32, y: f32) -> Pixel {
    let last = (GRID - 1) as f32;
    let fx = (x / X_MAX as f32 * last).clamp(0.0, last);
    let fy = (y / Y_MAX as f32 * last).clamp(0.0, last);

    let ix = (fx as usize).min(GRID - 2);
    let iy = (fy as usize).min(GRID - 2);
    let (tx, ty) = (fx - ix as f32, fy - iy as f32);

    let cell = |dx: usize, dy: usize| table[(iy + dy) * GRID + ix + dx];
    let (a, b, c, d) = (cell(0, 0), cell(1, 0), cell(0, 1), cell(1, 1));

    std::array::from_fn(|k| {
        let low = a[k] + tx * (b[k] - a[k]);
        let high = c[k] + tx * (d[k] - c[k]);
        low + ty * (high - low)
    })
}

// ---------------------------------------------------------------------
// Optics in the film
// ---------------------------------------------------------------------

/// Light scatter in the emulsion, then halation off the base.
pub fn scatter(plan: &Plan, exposure: Image) -> Image {
    let mut image = spread(exposure, &plan.scatter);

    if let Some(halation) = &plan.halation {
        let halo = image
            .downsample(halation.factor)
            .convolve(&halation.kernel, halation.radius);

        // A uniform field must keep its exposure: the film's speed was
        // measured with its halation in it
        let strength = halation.strength;
        image.update(|x, y, direct| {
            let back = halo.sample_upscaled(x, y, halation.factor);

            std::array::from_fn(|k| {
                (direct[k] + strength[k] * back[k]) / (1.0 + strength[k])
            })
        });
    }

    image
}

/// `Σ weight ⊙ blur(image, sigma)` over the lobes of a spread: an
/// emulsion's scatter, a lens. No lobes, no change.
fn spread(image: Image, lobes: &[Lobe]) -> Image {
    if lobes.is_empty() {
        return image;
    }

    let width = image.width;
    let mut sum = Image::new(image.width, image.height, [0.0; 3]);
    for lobe in lobes {
        let blurred = image.blur(lobe.sigma);
        sum.update(|x, y, s| {
            let b = blurred.pixels[y * width + x];
            std::array::from_fn(|k| s[k] + lobe.weight[k] * b[k])
        });
    }

    sum
}

// ---------------------------------------------------------------------
// Development
// ---------------------------------------------------------------------

/// Exposure → dye amounts of the negative: the mean, without grain.
pub fn develop(plan: &Plan, exposure: Image) -> Image {
    let mut log_exposure = exposure;
    log_exposure.update(|_, _, e| e.map(|v| v.max(EXPOSURE_FLOOR).log10()));

    // First pass: what would develop with no inhibition feedback
    let first = log_exposure.map(|u| plan.develop.sample(u));

    let inhibited = plan.inhibition.iter().flatten().any(|&v| v != 0.0);
    match inhibited {
        false => {
            drop(log_exposure);
            first
        }
        true => {
            // The inhibitor diffuses before it acts
            let spread = first.blur([plan.inhibition_sigma; 3]);
            drop(first);

            // The corrected pass, in place of the log exposure it reads
            let width = spread.width;
            let mut amounts = log_exposure;
            amounts.update(|x, y, u| {
                let loss =
                    transform(&plan.inhibition, spread.pixels[y * width + x]);
                plan.develop_corrected
                    .sample(std::array::from_fn(|k| u[k] - loss[k]))
            });

            amounts
        }
    }
}

// ---------------------------------------------------------------------
// Grain
// ---------------------------------------------------------------------

/// The negative's grain: the change in dye amount it makes at each
/// pixel of `negative`. `None` if the film has none.
pub fn grain(plan: &Plan, negative: &Image) -> Option<Image> {
    plan.grain
        .as_ref()
        .map(|grain| noise_at(grain, negative, None))
}

/// The noise field at the rms each pixel of `mean` has, on top of
/// `base`, the grain of the stages before, if there is one: the white
/// field of each population of dye clouds through its filter.
fn noise_at(grain: &GrainPlan, mean: &Image, base: Option<Image>) -> Image {
    if let Some(base) = &base {
        assert_same_size(mean, base);
    }

    let width = mean.width;
    let mut sum = base;

    for (index, cloud) in grain.clouds.iter().enumerate() {
        // A field of its own per population and channel
        let white = Image::from_fn(mean.width, mean.height, |x, y| {
            std::array::from_fn(|c| {
                let channel = (3 * index + c) as u32;
                noise::gaussian(x as u32, y as u32, channel, grain.seed)
            })
        });

        let mut clouds = white.filter(&cloud.taps);
        clouds.update(|x, y, noise| {
            let sigma = grain.sigma.sample(mean.pixels[y * width + x]);
            let below = sum
                .as_ref()
                .map_or([0.0; 3], |sum| sum.pixels[y * width + x]);

            std::array::from_fn(|k| below[k] + cloud.gain * sigma[k] * noise[k])
        });
        sum = Some(clouds);
    }

    sum.expect("grain is made of clouds")
}

// ---------------------------------------------------------------------
// Negative → positive → display
// ---------------------------------------------------------------------

/// Dye amounts of the negative and their grain → encoded output RGB.
pub fn print(plan: &Plan, negative: Image, grain: Option<Image>) -> Image {
    let (seen, grain) = see(plan, negative, grain);
    let grain = grain.map(|grain| spread(grain, &plan.transfer_spread));
    let seen = spread(seen, &plan.transfer_spread);

    let (value, mut grain) = respond(plan, seen, grain);
    if let Some(own) = &plan.print_grain {
        grain = Some(noise_at(own, &value, grain));
    }

    view(plan, value, grain.as_ref())
}

/// What each printer or scanner channel sees of the negative (its
/// transmittance under that channel's spectral weights), and of its
/// grain.
pub fn see(
    plan: &Plan,
    negative: Image,
    grain: Option<Image>,
) -> (Image, Option<Image>) {
    step_pixels(negative, grain, |amounts, change| {
        let transmittance = transmit(&plan.negative, amounts);
        let change = change.map(|change| {
            let more =
                transmittance_change(&plan.negative, &transmittance, change);
            under(&plan.transfer, &more)
        });

        (under(&plan.transfer, &transmittance), change)
    })
}

/// What the positive makes of the light it saw (print dye amounts, or
/// scene exposures when a scan is inverted), and of its grain.
pub fn respond(
    plan: &Plan,
    seen: Image,
    grain: Option<Image>,
) -> (Image, Option<Image>) {
    step_pixels(seen, grain, |light, change| {
        let log = log_light(light);
        let change = change.map(|change| {
            let slope = plan.response.slope(log);

            // d log10 v = dv / (v · ln 10); the table is flat below
            // the darkest light it reads
            std::array::from_fn(|k| match light[k] > DARKEST {
                true => slope[k] * change[k] / (light[k] * LN_10),
                false => 0.0,
            })
        });

        (plan.response.sample(log), change)
    })
}

/// A per-pixel step on an image and its grain, in place: `step` takes
/// a pixel of each, the grain's `None` if there is none, and gives
/// both back.
fn step_pixels(
    mut mean: Image,
    grain: Option<Image>,
    step: impl Fn(Pixel, Option<Pixel>) -> (Pixel, Option<Pixel>) + Sync,
) -> (Image, Option<Image>) {
    let Some(mut grain) = grain else {
        mean.pixels
            .par_iter_mut()
            .for_each(|m| *m = step(*m, None).0);
        return (mean, None);
    };
    assert_same_size(&mean, &grain);

    mean.pixels
        .par_iter_mut()
        .zip(grain.pixels.par_iter_mut())
        .for_each(|(m, g)| {
            let (mean, grain) = step(*m, Some(*g));
            *m = mean;
            *g = grain.expect("a grain in, a grain out");
        });

    (mean, Some(grain))
}

/// Grain belongs to an image of its own size.
fn assert_same_size(image: &Image, grain: &Image) {
    assert_eq!(
        (grain.width, grain.height),
        (image.width, image.height),
        "grain the size of its image",
    );
}

/// The log10 light a channel saw, as the response table reads it.
fn log_light(light: Pixel) -> Pixel {
    light.map(|v| v.max(DARKEST).log10())
}

/// Print dye amounts under the viewing light, or scene exposures
/// through their matrix, grain on them → encoded output RGB.
pub fn view(plan: &Plan, value: Image, grain: Option<&Image>) -> Image {
    if let Some(grain) = grain {
        assert_same_size(&value, grain);
    }

    let width = value.width;
    let mut output = value;
    output.update(|x, y, value| {
        let change = grain.map(|grain| grain.pixels[y * width + x]);

        let linear = match &plan.positive {
            Positive::Direct { to_rgb } => {
                let value = change.map_or(value, |c| add(value, c));
                transform(to_rgb, value)
            }
            Positive::Print {
                layers,
                view,
                to_rgb,
                flare,
            } => {
                let transmittance = transmit(layers, value);
                let mut xyz = under(view, &transmittance);
                if let Some(change) = change {
                    let more =
                        transmittance_change(layers, &transmittance, change);
                    xyz = add(xyz, under(view, &more));
                }

                transform(to_rgb, xyz).map(|v| v + flare)
            }
        };

        encode(plan.encoding, linear)
    });

    output
}

/// `a + b`.
fn add(a: Pixel, b: Pixel) -> Pixel {
    std::array::from_fn(|k| a[k] + b[k])
}

/// Spectral light under three channels' weights: `Σ weights · light`.
fn under(weights: &[Bands; 3], light: &[f32; BANDS]) -> Pixel {
    std::array::from_fn(|k| (0..BANDS).map(|i| weights[k][i] * light[i]).sum())
}

/// The change in `transmittance` that a small change in dye amounts
/// makes: `dT = −ln 10 · T · Σ dye · change`.
fn transmittance_change(
    layers: &Layers,
    transmittance: &[f32; BANDS],
    change: Pixel,
) -> [f32; BANDS] {
    std::array::from_fn(|i| {
        let density = change[0] * layers.dyes[0][i]
            + change[1] * layers.dyes[1][i]
            + change[2] * layers.dyes[2][i];

        transmittance[i] * (-LN_10 * density)
    })
}

/// Spectral transmittance of three dyes on their base.
fn transmit(layers: &Layers, amounts: Pixel) -> [f32; BANDS] {
    std::array::from_fn(|i| {
        let density = layers.dmin[i]
            + amounts[0] * layers.dyes[0][i]
            + amounts[1] * layers.dyes[1][i]
            + amounts[2] * layers.dyes[2][i];

        (-LN_10 * density).exp()
    })
}

/// Linear RGB → code values. Negative light does not exist.
fn encode(encoding: Encoding, linear: Pixel) -> Pixel {
    linear.map(|v| encoding.encode(v.max(0.0) as f64) as f32)
}
