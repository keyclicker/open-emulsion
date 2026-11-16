//! The four stages of the pipeline as passes over GPU images.
//!
//! This file reads side by side with `emulsion_core::render`: same
//! stages, same order, same arithmetic. Each stage takes its input by
//! value and recycles it once read.

use bytemuck::Zeroable;
use emulsion_core::image::{Pixel, blur_radius, blur_weights};
use emulsion_core::lut::Lut;
use emulsion_core::plan::{self, GrainPlan, HalationPlan, Lobe, Plan};
use emulsion_core::spectrum::BANDS;

use crate::params::{self, matrix, vec4, vec4s};
use crate::session::{GpuImage, Session};

/// A blur pass along x.
const ALONG_X: [i32; 2] = [1, 0];

/// A blur pass along y.
const ALONG_Y: [i32; 2] = [0, 1];

/// The gain of a plain blur.
const UNITY: Pixel = [1.0; 3];

/// Cost of the passes per output pixel, in texel reads, roughly: what
/// [`Session::run`] cuts strips by. Arithmetic counts for what it
/// costs next to a read.
mod work {
    use super::BANDS;

    /// `expose.wgsl`: a pixel and four table cells.
    pub const EXPOSE: u64 = 8;

    /// `halate.wgsl`: a pixel and four of the halo's.
    pub const HALATE: u64 = 8;

    /// `develop.wgsl`: two pixels, six table entries, a logarithm.
    pub const DEVELOP: u64 = 12;

    /// `noise.wgsl`: twelve hashes, three logarithms and cosines.
    pub const NOISE: u64 = 16;

    /// `grain.wgsl`: two pixels, six table entries.
    pub const GRAIN: u64 = 8;

    /// `print.wgsl`: two dye stacks, wavelength by wavelength. No
    /// texture is read in the loop: eight bands go by in the time of
    /// one read.
    pub const PRINT: u64 = BANDS as u64 / 4;
}

/// The taps of one [`Image::blur`](emulsion_core::Image::blur).
struct Taps {
    radius: usize,
    /// `2·radius + 1` weights per channel.
    weights: wgpu::Buffer,
}

impl Session<'_> {
    // -----------------------------------------------------------------
    // Exposure
    // -----------------------------------------------------------------

    /// Scene-linear RGB → exposure of the three records.
    pub fn expose(&mut self, plan: &Plan, input: GpuImage) -> GpuImage {
        let params = self.uniform(&params::Expose {
            input_to_xyz: matrix(&plan.input_to_xyz),
        });
        let table = self.table(&vec4s(&plan.exposure));

        let output = self.like(&input);
        self.run(
            &self.passes.expose,
            &[&params, &table],
            &[&input],
            &output,
            work::EXPOSE,
        );

        self.recycle(input);
        output
    }

    // -----------------------------------------------------------------
    // Optics in the film
    // -----------------------------------------------------------------

    /// Light scatter in the emulsion, then halation off the base.
    pub fn scatter(&mut self, plan: &Plan, exposure: GpuImage) -> GpuImage {
        let mut image = exposure;

        if !plan.scatter.is_empty() {
            image = self.scatter_lobes(image, &plan.scatter);
        }
        if let Some(halation) = &plan.halation {
            image = self.halate(image, halation);
        }

        image
    }

    /// `Σ weight ⊙ blur(image, sigma)` over `lobes`, which are not
    /// empty.
    fn scatter_lobes(&mut self, image: GpuImage, lobes: &[Lobe]) -> GpuImage {
        let mut image = Some(image);
        let mut sum: Option<GpuImage> = None;

        for (index, lobe) in lobes.iter().enumerate() {
            let taps = self.taps(lobe.sigma);

            let source = image.as_ref().expect("kept until the last lobe");
            let rows = self.blur_pass(source, &taps, ALONG_X, UNITY, None);

            // The last lobe has read the image: its texture is free
            // to hold the sum
            if index + 1 == lobes.len() {
                self.recycle(image.take().expect("taken once"));
            }

            let next = self.blur_pass(
                &rows,
                &taps,
                ALONG_Y,
                lobe.weight,
                sum.as_ref(),
            );
            self.recycle(rows);

            if let Some(previous) = sum.replace(next) {
                self.recycle(previous);
            }
        }

        sum.expect("at least one lobe")
    }

    /// Halation: the image, shrunk, spread by the kernel and mixed
    /// back in.
    fn halate(&mut self, image: GpuImage, halation: &HalationPlan) -> GpuImage {
        // At factor 1 the image is its own downsample
        let halo = match halation.factor {
            0 | 1 => self.convolve(&image, halation),
            factor => {
                let small = self.downsample(&image, factor);
                let halo = self.convolve(&small, halation);

                self.recycle(small);
                halo
            }
        };

        let params = self.uniform(&params::Halate {
            strength: vec4(halation.strength),
            factor: halation.factor.max(1) as u32,
            pad: [0; 3],
        });

        let output = self.like(&image);
        self.run(
            &self.passes.halate,
            &[&params],
            &[&image, &halo],
            &output,
            work::HALATE,
        );

        self.recycle(image);
        self.recycle(halo);
        output
    }

    /// `Image::downsample`.
    fn downsample(&mut self, source: &GpuImage, factor: usize) -> GpuImage {
        let params = self.uniform(&params::Downsample {
            factor: factor as u32,
            pad: [0; 3],
        });

        let (width, height) = source.size();
        let output = self.image(
            width.div_ceil(factor as u32),
            height.div_ceil(factor as u32),
        );
        self.run(
            &self.passes.downsample,
            &[&params],
            &[source],
            &output,
            (factor * factor) as u64,
        );

        output
    }

    /// `Image::convolve` with the halation kernel.
    fn convolve(
        &mut self,
        source: &GpuImage,
        halation: &HalationPlan,
    ) -> GpuImage {
        let params = self.uniform(&params::Convolve {
            radius: halation.radius as i32,
            pad: [0; 3],
        });
        let kernel = self.table(&halation.kernel);

        let output = self.like(source);
        self.run(
            &self.passes.convolve,
            &[&params, &kernel],
            &[source],
            &output,
            halation.kernel.len() as u64,
        );

        output
    }

    // -----------------------------------------------------------------
    // Blur
    // -----------------------------------------------------------------

    /// `Image::blur`: both passes, or none when no sigma reaches a
    /// neighbour.
    fn blur(&mut self, source: GpuImage, sigma: [f32; 3]) -> GpuImage {
        let taps = self.taps(sigma);
        if taps.radius == 0 {
            return source;
        }

        let rows = self.blur_pass(&source, &taps, ALONG_X, UNITY, None);
        self.recycle(source);

        let blurred = self.blur_pass(&rows, &taps, ALONG_Y, UNITY, None);
        self.recycle(rows);

        blurred
    }

    /// The taps of a blur with these sigmas.
    fn taps(&self, sigma: [f32; 3]) -> Taps {
        let radius = blur_radius(sigma);
        let weights = self.table(&vec4s(&blur_weights(sigma, radius)));

        Taps { radius, weights }
    }

    /// One pass of a blur along `direction`: `gain ⊙ Σ taps`, added
    /// to `base` if there is one.
    fn blur_pass(
        &mut self,
        source: &GpuImage,
        taps: &Taps,
        direction: [i32; 2],
        gain: Pixel,
        base: Option<&GpuImage>,
    ) -> GpuImage {
        let params = self.uniform(&params::Blur {
            gain: vec4(gain),
            direction,
            radius: taps.radius as i32,
            accumulate: base.is_some() as u32,
        });

        // The slot of an absent base still wants an image
        let inputs = [source, base.unwrap_or(source)];

        let output = self.like(source);
        self.run(
            &self.passes.blur,
            &[&params, &taps.weights],
            &inputs,
            &output,
            2 * taps.radius as u64 + 2,
        );

        output
    }

    // -----------------------------------------------------------------
    // Development
    // -----------------------------------------------------------------

    /// Exposure → dye amounts of the negative, grain included.
    pub fn develop(&mut self, plan: &Plan, exposure: GpuImage) -> GpuImage {
        // First pass: what would develop with no inhibition feedback
        let first = self.develop_pass(&exposure, &plan.develop, None);

        let inhibited = plan.inhibition.iter().flatten().any(|&v| v != 0.0);
        let mut amounts = match inhibited {
            false => first,
            true => {
                // The inhibitor diffuses before it acts
                let spread = self.blur(first, [plan.inhibition_sigma; 3]);
                let amounts = self.develop_pass(
                    &exposure,
                    &plan.develop_corrected,
                    Some((&plan.inhibition, &spread)),
                );

                self.recycle(spread);
                amounts
            }
        };
        self.recycle(exposure);

        if let Some(grain) = &plan.grain {
            amounts = self.grain(amounts, grain);
        }

        amounts
    }

    /// One pass through `curves`, at the log exposure the `inhibitor`
    /// (its matrix and the blurred dye amounts it acts by) leaves.
    fn develop_pass(
        &mut self,
        exposure: &GpuImage,
        curves: &Lut,
        inhibitor: Option<(&plan::Matrix, &GpuImage)>,
    ) -> GpuImage {
        // The slot of absent donors still wants an image
        let (inhibition, donors) = match inhibitor {
            Some((inhibition, donors)) => (matrix(inhibition), donors),
            None => (Zeroable::zeroed(), exposure),
        };

        let params = self.uniform(&params::Develop {
            inhibition,
            inhibited: inhibitor.is_some() as u32,
            pad: [0; 3],
        });
        let lut = self.table(&params::lut(curves));

        let output = self.like(exposure);
        self.run(
            &self.passes.develop,
            &[&params, &lut],
            &[exposure, donors],
            &output,
            work::DEVELOP,
        );

        output
    }

    /// Dye amounts + the noise field at the rms each amount has.
    fn grain(&mut self, amounts: GpuImage, grain: &GrainPlan) -> GpuImage {
        let params = self.uniform(&params::Noise {
            seed: grain.seed,
            pad: [0; 3],
        });

        let mut field = self.like(&amounts);
        self.run(&self.passes.noise, &[&params], &[], &field, work::NOISE);

        if grain.blur > 0.0 {
            field = self.blur(field, [grain.blur; 3]);
        }

        let lut = self.table(&params::lut(&grain.sigma));

        let output = self.like(&amounts);
        self.run(
            &self.passes.grain,
            &[&lut],
            &[&amounts, &field],
            &output,
            work::GRAIN,
        );

        self.recycle(amounts);
        self.recycle(field);
        output
    }

    // -----------------------------------------------------------------
    // Negative → positive → display
    // -----------------------------------------------------------------

    /// Dye amounts of the negative → encoded output RGB.
    pub fn print(&mut self, plan: &Plan, negative: GpuImage) -> GpuImage {
        // Nothing spatial in the print stock: one pass does it all
        if plan.print_scatter.is_empty() && plan.print_grain.is_none() {
            return self.print_pass(plan, negative, params::STAGE_ALL);
        }

        let mut seen = self.print_pass(plan, negative, params::STAGE_SEE);
        if !plan.print_scatter.is_empty() {
            seen = self.scatter_lobes(seen, &plan.print_scatter);
        }

        let mut value = self.print_pass(plan, seen, params::STAGE_RESPOND);
        if let Some(grain) = &plan.print_grain {
            value = self.grain(value, grain);
        }

        self.print_pass(plan, value, params::STAGE_VIEW)
    }

    /// One step of the positive: `stage` is a `params::STAGE_*`.
    fn print_pass(
        &mut self,
        plan: &Plan,
        source: GpuImage,
        stage: u32,
    ) -> GpuImage {
        let params = self.uniform(&params::Print::new(plan, stage));
        let lut = self.table(&params::lut(&plan.response));

        let output = self.like(&source);
        self.run(
            &self.passes.print,
            &[&params, &lut],
            &[&source],
            &output,
            work::PRINT,
        );

        self.recycle(source);
        output
    }
}
