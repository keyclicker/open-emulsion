//! The CPU reference renderer: a [`Plan`] executed in plain Rust.
//!
//! This is the specification of the pipeline. `emulsion-gpu` runs the
//! same stages in WGSL and is tested against these functions, stage
//! by stage. Arithmetic is `f32` throughout, as on the GPU.

use crate::colorimetry::Encoding;
use crate::image::{Image, Pixel};
use crate::noise;
use crate::plan::{EXPOSURE_FLOOR, Layers, Matrix, Plan, Positive};
use crate::spectrum::BANDS;
use crate::upsample::{GRID, X_MAX, Y_MAX};

/// `ln 10`: densities are base-10 logs.
const LN_10: f32 = std::f32::consts::LN_10;

/// Run the whole pipeline: scene-linear input → encoded output.
pub fn render(plan: &Plan, input: &Image) -> Image {
    let exposure = scatter(plan, &expose(plan, input));
    let negative = develop(plan, &exposure);

    print(plan, &negative)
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
        if sum <= 0.0 {
            return [0.0; 3];
        }

        let per_unit = chromaticity_lookup(&plan.exposure, xyz[0] / sum, xyz[1] / sum);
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
pub fn scatter(plan: &Plan, exposure: &Image) -> Image {
    let mut image = exposure.clone();

    if !plan.scatter.is_empty() {
        let mut sum = Image::new(image.width, image.height, [0.0; 3]);
        for lobe in &plan.scatter {
            let blurred = image.blur(lobe.sigma);
            sum = sum.zip(&blurred, |s, b| {
                std::array::from_fn(|k| s[k] + lobe.weight[k] * b[k])
            });
        }
        image = sum;
    }

    if let Some(halation) = &plan.halation {
        let halo = image
            .downsample(halation.factor)
            .convolve(&halation.kernel, halation.radius);

        // A uniform field must keep its exposure: the film's speed was
        // measured with its halation in it
        let (width, strength) = (image.width, halation.strength);
        image = Image::from_fn(image.width, image.height, |x, y| {
            let direct = image.pixels[y * width + x];
            let back = halo.sample_upscaled(x, y, halation.factor);

            std::array::from_fn(|k| {
                (direct[k] + strength[k] * back[k]) / (1.0 + strength[k])
            })
        });
    }

    image
}

// ---------------------------------------------------------------------
// Development
// ---------------------------------------------------------------------

/// Exposure → dye amounts of the negative, grain included.
pub fn develop(plan: &Plan, exposure: &Image) -> Image {
    let log_exposure = exposure.map(|e| e.map(|v| v.max(EXPOSURE_FLOOR).log10()));

    // First pass: what would develop with no inhibition feedback
    let first = log_exposure.map(|u| plan.develop.sample(u));

    let inhibited = plan.inhibition.iter().flatten().any(|&v| v != 0.0);
    let mut amounts = match inhibited {
        false => first,
        true => {
            // The inhibitor diffuses before it acts
            let spread = first.blur([plan.inhibition_sigma; 3]);

            log_exposure.zip(&spread, |u, donors| {
                let loss = transform(&plan.inhibition, donors);
                plan.develop_corrected
                    .sample(std::array::from_fn(|k| u[k] - loss[k]))
            })
        }
    };

    if let Some(grain) = &plan.grain {
        let (width, height) = (amounts.width, amounts.height);
        let mut field = Image::from_fn(width, height, |x, y| {
            std::array::from_fn(|c| {
                noise::gaussian(x as u32, y as u32, c as u32, grain.seed)
            })
        });
        if grain.blur > 0.0 {
            field = field.blur([grain.blur; 3]);
        }

        amounts = amounts.zip(&field, |amount, noise| {
            let sigma = grain.sigma.sample(amount);
            std::array::from_fn(|k| (amount[k] + sigma[k] * noise[k]).max(0.0))
        });
    }

    amounts
}

// ---------------------------------------------------------------------
// Negative → positive → display
// ---------------------------------------------------------------------

/// Dye amounts of the negative → encoded output RGB.
pub fn print(plan: &Plan, negative: &Image) -> Image {
    negative.map(|amounts| {
        let transmittance = transmit(&plan.negative, amounts);

        // What each printer or scanner channel sees
        let seen: Pixel = std::array::from_fn(|k| {
            let sum: f32 = (0..BANDS)
                .map(|i| plan.transfer[k][i] * transmittance[i])
                .sum();
            sum.max(1e-12).log10()
        });
        let value = plan.response.sample(seen);

        let linear = match &plan.positive {
            Positive::Direct { to_rgb } => transform(to_rgb, value),
            Positive::Print {
                layers,
                view,
                to_rgb,
                flare,
            } => {
                let transmittance = transmit(layers, value);
                let xyz: Pixel = std::array::from_fn(|i| {
                    (0..BANDS).map(|b| view[i][b] * transmittance[b]).sum()
                });

                transform(to_rgb, xyz).map(|v| v + flare)
            }
        };

        encode(plan.encoding, linear)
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
