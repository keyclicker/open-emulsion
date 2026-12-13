//! The four stages of the pipeline as passes over GPU images.
//!
//! This file reads side by side with `emulsion_core::render`: same
//! stages, same order, same arithmetic. Each stage takes its input by
//! value and recycles it once read. Grain is an image of its own,
//! beside the one it is on, as in the reference.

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

    /// `grain.wgsl`: three pixels, six table entries.
    pub const GRAIN: u64 = 9;

    /// `print.wgsl`: two dye stacks, wavelength by wavelength. No
    /// texture is read in the loop: eight bands go by in the time of
    /// one read.
    pub const PRINT: u64 = BANDS as u64 / 4;

    /// `print.wgsl` with grain: what the dyes change of the light,
    /// beside the light itself, half as much again.
    pub const PRINT_GRAINED: u64 = PRINT * 3 / 2;
}

/// The taps of one [`Image::blur`](emulsion_core::Image::blur) or
/// [`Image::filter`](emulsion_core::Image::filter).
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
    pub fn expose<'s>(
        &'s self,
        plan: &Plan,
        input: GpuImage<'s>,
    ) -> GpuImage<'s> {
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
    pub fn scatter<'s>(
        &'s self,
        plan: &Plan,
        exposure: GpuImage<'s>,
    ) -> GpuImage<'s> {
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
    fn scatter_lobes<'s>(
        &'s self,
        image: GpuImage<'s>,
        lobes: &[Lobe],
    ) -> GpuImage<'s> {
        let mut image = Some(image);
        let mut sum: Option<GpuImage<'s>> = None;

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
    fn halate<'s>(
        &'s self,
        image: GpuImage<'s>,
        halation: &HalationPlan,
    ) -> GpuImage<'s> {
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
    fn downsample(&self, source: &GpuImage<'_>, factor: usize) -> GpuImage<'_> {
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
        &self,
        source: &GpuImage<'_>,
        halation: &HalationPlan,
    ) -> GpuImage<'_> {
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
    fn blur<'s>(
        &'s self,
        source: GpuImage<'s>,
        sigma: [f32; 3],
    ) -> GpuImage<'s> {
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

    /// `Image::filter`: both passes, or none for a single tap of 1.
    fn filter<'s>(
        &'s self,
        source: GpuImage<'s>,
        taps: &[f32],
    ) -> GpuImage<'s> {
        if taps == [1.0] {
            return source;
        }

        let weights: Vec<Pixel> = taps.iter().map(|&tap| [tap; 3]).collect();
        let taps = Taps {
            radius: taps.len() / 2,
            weights: self.table(&vec4s(&weights)),
        };

        let rows = self.blur_pass(&source, &taps, ALONG_X, UNITY, None);
        self.recycle(source);

        let filtered = self.blur_pass(&rows, &taps, ALONG_Y, UNITY, None);
        self.recycle(rows);

        filtered
    }

    /// One pass of a blur along `direction`: `gain ⊙ Σ taps`, added
    /// to `base` if there is one.
    fn blur_pass(
        &self,
        source: &GpuImage<'_>,
        taps: &Taps,
        direction: [i32; 2],
        gain: Pixel,
        base: Option<&GpuImage<'_>>,
    ) -> GpuImage<'_> {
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

    /// Exposure → dye amounts of the negative: the mean, without grain.
    pub fn develop<'s>(
        &'s self,
        plan: &Plan,
        exposure: GpuImage<'s>,
    ) -> GpuImage<'s> {
        // First pass: what would develop with no inhibition feedback
        let first = self.develop_pass(&exposure, &plan.develop, None);

        let inhibited = plan.inhibition.iter().flatten().any(|&v| v != 0.0);
        let amounts = match inhibited {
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

        amounts
    }

    /// One pass through `curves`, at the log exposure the `inhibitor`
    /// (its matrix and the blurred dye amounts it acts by) leaves.
    fn develop_pass(
        &self,
        exposure: &GpuImage<'_>,
        curves: &Lut,
        inhibitor: Option<(&plan::Matrix, &GpuImage<'_>)>,
    ) -> GpuImage<'_> {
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

    // -----------------------------------------------------------------
    // Grain
    // -----------------------------------------------------------------

    /// The negative's grain: the change in dye amount it makes at each
    /// pixel of `negative`. `None` if the film has none.
    pub fn grain<'s>(
        &'s self,
        plan: &Plan,
        negative: &GpuImage<'s>,
    ) -> Option<GpuImage<'s>> {
        let grain = plan.grain.as_ref()?;

        Some(self.noise_at(grain, negative, None))
    }

    /// The noise field at the rms each pixel of `mean` has, on top of
    /// `base`, the grain of the stages before, if there is one: the
    /// white field of each population of dye clouds through its
    /// filter.
    fn noise_at<'s>(
        &'s self,
        grain: &GrainPlan,
        mean: &GpuImage<'s>,
        base: Option<GpuImage<'s>>,
    ) -> GpuImage<'s> {
        let lut = self.table(&params::lut(&grain.sigma));
        let mut sum = base;

        for (index, cloud) in grain.clouds.iter().enumerate() {
            // A field of its own per population and channel
            let params = self.uniform(&params::Noise {
                seed: grain.seed,
                first: 3 * index as u32,
                pad: [0; 2],
            });

            let white = self.like(mean);
            self.run(&self.passes.noise, &[&params], &[], &white, work::NOISE);
            let clouds = self.filter(white, &cloud.taps);

            let params = self.uniform(&params::Grain {
                accumulate: sum.is_some() as u32,
                gain: cloud.gain,
                pad: [0; 2],
            });

            // The slot of an absent sum still wants an image
            let output = self.like(mean);
            self.run(
                &self.passes.grain,
                &[&params, &lut],
                &[mean, &clouds, sum.as_ref().unwrap_or(&clouds)],
                &output,
                work::GRAIN,
            );

            self.recycle(clouds);
            if let Some(previous) = sum.replace(output) {
                self.recycle(previous);
            }
        }

        sum.expect("grain is made of clouds")
    }

    // -----------------------------------------------------------------
    // Negative → positive → display
    // -----------------------------------------------------------------

    /// Dye amounts of the negative and their grain → encoded output
    /// RGB.
    pub fn print<'s>(
        &'s self,
        plan: &Plan,
        negative: GpuImage<'s>,
        grain: Option<GpuImage<'s>>,
    ) -> GpuImage<'s> {
        // Nothing spatial between negative and positive: one pass
        // does it all
        if plan.transfer_spread.is_empty() && plan.print_grain.is_none() {
            let output = self.print_pass(
                plan,
                params::STAGE_ALL,
                &negative,
                grain.as_ref(),
                false,
            );

            self.recycle(negative);
            self.recycle_grain(grain);
            return output;
        }

        let (mut seen, mut grain) =
            self.print_step(plan, params::STAGE_SEE, negative, grain);
        if !plan.transfer_spread.is_empty() {
            grain = grain
                .map(|grain| self.scatter_lobes(grain, &plan.transfer_spread));
            seen = self.scatter_lobes(seen, &plan.transfer_spread);
        }

        let (value, mut grain) =
            self.print_step(plan, params::STAGE_RESPOND, seen, grain);
        if let Some(own) = &plan.print_grain {
            grain = Some(self.noise_at(own, &value, grain));
        }

        let output = self.print_pass(
            plan,
            params::STAGE_VIEW,
            &value,
            grain.as_ref(),
            false,
        );

        self.recycle(value);
        self.recycle_grain(grain);
        output
    }

    /// Step `stage` of the positive (`params::STAGE_SEE` or
    /// `STAGE_RESPOND`) on `mean` and on its grain.
    fn print_step<'s>(
        &'s self,
        plan: &Plan,
        stage: u32,
        mean: GpuImage<'s>,
        grain: Option<GpuImage<'s>>,
    ) -> (GpuImage<'s>, Option<GpuImage<'s>>) {
        // The grain's step reads the mean before it: it goes first
        let grain = grain.map(|grain| {
            let next = self.print_pass(plan, stage, &mean, Some(&grain), true);

            self.recycle(grain);
            next
        });
        let next = self.print_pass(plan, stage, &mean, None, false);

        self.recycle(mean);
        (next, grain)
    }

    /// One run of `print.wgsl`: `stage` (a `params::STAGE_*`) on
    /// `mean` and its `grain`, writing what the step makes of the
    /// grain if `writes_grain`.
    fn print_pass(
        &self,
        plan: &Plan,
        stage: u32,
        mean: &GpuImage<'_>,
        grain: Option<&GpuImage<'_>>,
        writes_grain: bool,
    ) -> GpuImage<'_> {
        let params = self.uniform(&params::Print::new(
            plan,
            stage,
            grain.is_some(),
            writes_grain,
        ));
        let lut = self.table(&params::lut(&plan.response));

        // The slot of an absent grain still wants an image
        let output = self.like(mean);
        self.run(
            &self.passes.print,
            &[&params, &lut],
            &[mean, grain.unwrap_or(mean)],
            &output,
            match grain {
                Some(_) => work::PRINT_GRAINED,
                None => work::PRINT,
            },
        );

        output
    }

    /// [`Session::recycle`] a grain, if there is one.
    fn recycle_grain(&self, grain: Option<GpuImage<'_>>) {
        if let Some(grain) = grain {
            self.recycle(grain);
        }
    }
}
