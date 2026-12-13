//! The GPU pipeline against the CPU reference: every stage and the
//! whole render, for recipes that exercise every branch of the plan.
//!
//! Each stage is fed the reference's own input, so a stage's number is
//! its own error and not what it inherited. Run with `--nocapture` to
//! see the numbers; without an adapter the tests pass with a note.
//!
//! `WGPU_ADAPTER_NAME=llvmpipe` runs them on a software rasterizer,
//! which neither fuses multiply-adds nor divides through reciprocals:
//! there `expose` and `scatter` are bit-exact, which is how to tell
//! float noise from a difference in logic.
//!
//! The tolerances are in absolute terms what a stage's own functions
//! may cost; next to each is what the two adapters gave when written.

use std::sync::OnceLock;

use emulsion_core::colorimetry::RgbSpace;
use emulsion_core::image::{Pixel, blur_radius};
use emulsion_core::{Image, Library, Plan, Recipe, chart, noise, render};
use emulsion_gpu::blocking::Renderer;

// ---------------------------------------------------------------------
// Tolerances
// ---------------------------------------------------------------------

/// How far a GPU value may be from the reference's:
/// `absolute + relative · |reference|`.
#[derive(Clone, Copy)]
struct Tolerance {
    relative: f32,
    absolute: f32,
}

/// Exposures. The arithmetic is the reference's own, but the table is
/// steep at saturated chromaticities (the red record changes by 30 %
/// from one cell to the next around the sRGB red): there an ulp of
/// table position, which a fused multiply-add is enough to move, is
/// 5e-6 of the result. A Radeon 890M reaches 1.6e-5 on colours past
/// the spectral locus and 9e-7 on the chart.
const EXPOSURE: Tolerance = Tolerance {
    relative: 3e-5,
    absolute: 1e-6,
};

/// Sums of taps: nothing but fused multiply-adds apart.
const SAME_MATHS: Tolerance = Tolerance {
    relative: 1e-5,
    absolute: 1e-6,
};

/// Dye amounts: one `log` apart. RADV and llvmpipe both give 5e-7.
const DYE_AMOUNTS: Tolerance = Tolerance {
    relative: 0.0,
    absolute: 1e-5,
};

/// The grain of dye amounts: `log` and `cos` of the noise apart. Where
/// a variate's radius is all but 0, `log` near 1 has no digits left:
/// llvmpipe is 1.1e-5 off on one pixel in a million, RADV 8e-7.
const GRAIN: Tolerance = Tolerance {
    relative: 0.0,
    absolute: 2e-4,
};

/// Encoded output of one stage: `exp` over two dye stacks, `log`,
/// `pow`, and grain through the slope of a table. RADV gives 2.6e-5,
/// llvmpipe 2.5e-5.
const CODE_VALUES: Tolerance = Tolerance {
    relative: 0.0,
    absolute: 1e-4,
};

/// Encoded output of the whole pipeline, every difference above
/// carried through. RADV gives 2.6e-5, llvmpipe 2.5e-5.
const RENDERED: Tolerance = Tolerance {
    relative: 0.0,
    absolute: 1e-3,
};

// ---------------------------------------------------------------------
// Scenes and looks
// ---------------------------------------------------------------------

/// Frame widths, mm, that give a 96-pixel image the pixels of a real
/// scan. With the named formats an image this small has pixels of
/// 60 µm and more, and nothing of the film's structure shows.
mod frame {
    /// 4.2 µm pixels, as Super 35 at 6K: scatter, halation at 1/11
    /// scale, inhibition and grain clouds are all on.
    pub const FINE: &str = "0.4";

    /// 0.94 µm pixels, as Super 8 at 6K: every blur reaches past the
    /// image, and the halo is two pixels wide.
    pub const FINEST: &str = "0.09";

    /// 29 µm pixels, as 8×10 at 8K: one scatter lobe stays sharp, and
    /// halation runs at full size with the widest kernel.
    pub const COARSE: &str = "2.8";
}

/// The default look: Vision3 500T printed on 2383.
fn vision3() -> Recipe {
    Recipe::new("kodak_vision3_500t_5219", "kodak_vision_2383")
}

/// The scene-linear test chart, `width` pixels wide.
fn chart(width: usize) -> Image {
    let space = RgbSpace::parse("linear-srgb").expect("built in");

    chart::chart(&Library::Embedded, &space, width).expect("chart data")
}

/// A scene with no structure: every pixel on its own, over 16 stops,
/// with the odd black, negative and out-of-gamut value.
fn scramble(width: usize, height: usize) -> Image {
    let uniform = |x: usize, y: usize, salt: u32| {
        let key = noise::hash(x as u32 ^ noise::hash(y as u32 ^ salt));
        (noise::hash(key) >> 8) as f32 / 16_777_216.0
    };

    Image::from_fn(width, height, |x, y| {
        let stops = 16.0 * uniform(x, y, 1) - 12.0;
        let level = 2f32.powf(stops);

        let rgb: Pixel = std::array::from_fn(|c| {
            let v = uniform(x, y, 2 + c as u32);
            level * (1.2 * v - 0.1)
        });

        match noise::hash((y * width + x) as u32) % 29 {
            0 => [0.0; 3],
            1 => [-0.5, 0.25, 0.0],
            _ => rgb,
        }
    })
}

// ---------------------------------------------------------------------
// Comparison
// ---------------------------------------------------------------------

/// The renderer every test shares, if this machine has an adapter.
fn renderer() -> Option<&'static Renderer> {
    static RENDERER: OnceLock<Option<Renderer>> = OnceLock::new();

    RENDERER
        .get_or_init(|| match Renderer::new() {
            Ok(renderer) => {
                println!("rendering on {}", renderer.adapter());
                Some(renderer)
            }
            Err(error) => {
                println!("skipped: {error}");
                None
            }
        })
        .as_ref()
}

/// The spatial work a plan asks for, in a line: which branches a
/// comparison went through.
fn structure(plan: &Plan) -> String {
    let scatter = match plan.scatter.iter().map(|l| blur_radius(l.sigma)).max()
    {
        Some(radius) => format!("scatter ±{radius} px"),
        None => "no scatter".into(),
    };
    let halation = match &plan.halation {
        Some(h) => format!("halation 1/{} ±{}", h.factor, h.radius),
        None => "no halation".into(),
    };
    let grain = match &plan.grain {
        Some(g) => {
            let reach = g.clouds.iter().map(|cloud| cloud.taps.len() / 2).max();
            format!("grain clouds ±{} px", reach.unwrap_or(0))
        }
        None => "no grain".into(),
    };

    format!(
        "{:.2} µm/px, {scatter}, {halation}, inhibition σ {:.2} px, {grain}",
        plan.pixel_um, plan.inhibition_sigma
    )
}

/// The largest deviation of `gpu` from `cpu`: absolute, and in units
/// of `tolerance` (1.0 is the limit).
fn deviation(gpu: &Image, cpu: &Image, tolerance: Tolerance) -> (f32, f32) {
    assert_eq!((gpu.width, gpu.height), (cpu.width, cpu.height));

    let mut worst = (0.0f32, 0.0f32);
    for (g, c) in gpu.pixels.iter().zip(&cpu.pixels) {
        for k in 0..3 {
            let error = (g[k] - c[k]).abs();
            let allowed = tolerance.absolute + tolerance.relative * c[k].abs();

            // A NaN on either side is a failure, not a zero
            let error = if error.is_nan() { f32::INFINITY } else { error };

            worst.0 = worst.0.max(error);
            worst.1 = worst.1.max(error / allowed);
        }
    }

    worst
}

/// Every stage and the whole render of `recipe` over `input`.
fn compare(renderer: &Renderer, name: &str, recipe: &Recipe, input: &Image) {
    let srgb = RgbSpace::parse("srgb").expect("built in");
    let plan = Plan::new(
        &Library::Embedded,
        recipe,
        &srgb,
        &srgb,
        input.width,
        input.height,
    )
    .expect("the recipe resolves");

    println!(
        "{name}, {} × {}: {}",
        input.width,
        input.height,
        structure(&plan)
    );

    // The reference, each stage kept
    let exposure = render::expose(&plan, input);
    let scattered = render::scatter(&plan, exposure.clone());
    let negative = render::develop(&plan, scattered.clone());
    let grain = render::grain(&plan, &negative);
    let output = render::print(&plan, negative.clone(), grain.clone());

    let gpu = |result: Result<Image, emulsion_gpu::Error>| {
        result.expect("the GPU renders")
    };

    // Both have grain or neither has; the stage is compared if they do
    let gpu_grain = renderer.grain(&plan, &negative).expect("the GPU renders");
    assert_eq!(gpu_grain.is_some(), grain.is_some(), "{name}: grain or not");
    let grain_stage = gpu_grain
        .zip(grain.as_ref())
        .map(|(gpu, cpu)| ("grain", gpu, cpu, GRAIN));
    let stages = [
        (
            "expose",
            gpu(renderer.expose(&plan, input)),
            &exposure,
            EXPOSURE,
        ),
        (
            "scatter",
            gpu(renderer.scatter(&plan, &exposure)),
            &scattered,
            SAME_MATHS,
        ),
        (
            "develop",
            gpu(renderer.develop(&plan, &scattered)),
            &negative,
            DYE_AMOUNTS,
        ),
        (
            "print",
            gpu(renderer.print(&plan, &negative, grain.as_ref())),
            &output,
            CODE_VALUES,
        ),
        (
            "render",
            gpu(renderer.render(&plan, input)),
            &output,
            RENDERED,
        ),
    ];

    let mut failed = Vec::new();
    for (stage, gpu, cpu, tolerance) in stages.iter().chain(&grain_stage) {
        let (absolute, scaled) = deviation(gpu, cpu, *tolerance);
        println!(
            "    {stage:8} max |Δ| {absolute:8.2e}  {scaled:5.3} of tolerance"
        );

        if scaled > 1.0 {
            failed.push(*stage);
        }
    }

    assert!(failed.is_empty(), "{name}: {failed:?} out of tolerance");
}

/// `recipe` over the test chart and over a scramble of an odd size.
fn compare_all(name: &str, recipe: &Recipe) {
    let Some(renderer) = renderer() else {
        return;
    };

    compare(renderer, name, recipe, &chart(96));
    compare(renderer, name, recipe, &scramble(61, 37));
}

// ---------------------------------------------------------------------
// Looks: every kind of positive
// ---------------------------------------------------------------------

#[test]
fn print_film() {
    compare_all("5219 → 2383", &vision3());
}

#[test]
fn super8() {
    let mut recipe = vision3();
    recipe.film.format = "super8".into();

    compare_all("super8", &recipe);
}

/// The rem-jet backing removed: strong halation.
#[test]
fn no_antihalation() {
    let mut recipe = vision3();
    recipe.film.antihalation = "none".into();

    compare_all("no antihalation", &recipe);
}

/// A paper print under an enlarger.
#[test]
fn paper() {
    let mut recipe = vision3();
    recipe.print.stock = "kodak_endura_premier".into();
    recipe.transfer.light = "enlarger".into();

    compare_all("paper", &recipe);
}

/// The negative scanned, the print exposed from the scan.
#[test]
fn scan_to_print() {
    let mut recipe = vision3();
    recipe.transfer.kind = "scan".into();
    recipe.transfer.scanner = "arriscan".into();

    compare_all("scan → print", &recipe);
}

/// The negative scanned and inverted: no print.
#[test]
fn scan_direct() {
    let mut recipe = vision3();
    recipe.transfer.kind = "scan".into();
    recipe.print.stock = "none".into();

    compare_all("scan, no print", &recipe);
}

// ---------------------------------------------------------------------
// Structure: every blur, at every scale
// ---------------------------------------------------------------------

/// `frame` with the film as made, and with its backing removed.
fn compare_frame(name: &str, frame: &str) {
    let mut recipe = vision3();
    recipe.film.format = frame.into();
    compare_all(name, &recipe);

    recipe.film.antihalation = "none".into();
    compare_all(&format!("{name}, no antihalation"), &recipe);
}

#[test]
fn fine_pixels() {
    compare_frame("fine", frame::FINE);
}

#[test]
fn finest_pixels() {
    compare_frame("finest", frame::FINEST);
}

#[test]
fn coarse_pixels() {
    compare_frame("coarse", frame::COARSE);
}

/// A lens between negative and positive, at pixels it reaches across:
/// alone on a scan and on a paper print, per channel on paper, and
/// widening the scatter of a print film. And no lens at all on a
/// scan, where one pass does the whole positive.
#[test]
fn every_lens_path() {
    let scan = |recipe: &mut Recipe| {
        recipe.transfer.kind = "scan".into();
        recipe.print.stock = "none".into();
    };
    let paper = |recipe: &mut Recipe| {
        recipe.print.stock = "kodak_endura_premier".into();
        recipe.transfer.light = "enlarger".into();
    };

    let paths: [(&str, &dyn Fn(&mut Recipe)); 4] = [
        ("scan through its lens", &scan),
        ("scan, no lens", &|recipe| {
            scan(recipe);
            recipe.transfer.lens = "none".into();
        }),
        ("paper through its lens", &paper),
        ("print film through a lens", &|recipe| {
            recipe.transfer.lens = "60".into();
        }),
    ];

    for (name, edit) in paths {
        let mut recipe = vision3();
        recipe.film.format = frame::FINE.into();
        edit(&mut recipe);

        compare_all(name, &recipe);
    }
}

/// Grain on either stock, both or neither, at pixels the print's
/// scatter reaches across: the passes that skip the grain image, and
/// the print's grain with none to add to.
#[test]
fn every_grain_path() {
    for (name, film, print) in [
        ("no grain", 0.0, 0.0),
        ("film grain only", 1.0, 0.0),
        ("print grain only", 0.0, 1.0),
    ] {
        let mut recipe = vision3();
        recipe.film.format = frame::FINE.into();
        recipe.film.grain = film;
        recipe.print.grain = print;

        compare_all(name, &recipe);
    }
}

/// Super 8 on an image large enough for its structure to show: wide
/// blurs, and grain clouds a pixel resolves.
#[test]
fn super8_resolved() {
    let Some(renderer) = renderer() else {
        return;
    };

    let mut recipe = vision3();
    recipe.film.format = "super8".into();
    recipe.film.seed = 7;

    compare(renderer, "super8 resolved", &recipe, &chart(1536));
}

// ---------------------------------------------------------------------
// Edges
// ---------------------------------------------------------------------

/// Pixels that are not numbers come out as the reference makes them:
/// black, and their neighbours untouched.
#[test]
fn non_finite_input() {
    let Some(renderer) = renderer() else {
        return;
    };

    let mut recipe = vision3();
    recipe.film.format = frame::FINE.into();

    let mut input = scramble(40, 24);
    input.pixels[5 * 40 + 7] = [f32::NAN, 0.5, 0.5];
    input.pixels[9 * 40 + 20] = [f32::INFINITY, 1.0, 1.0];
    input.pixels[20 * 40 + 33] = [0.2, f32::NEG_INFINITY, 0.1];

    compare(renderer, "non-finite", &recipe, &input);
}

/// Images narrower than a workgroup, and than the blurs' reach.
#[test]
fn tiny_images() {
    let Some(renderer) = renderer() else {
        return;
    };

    let mut recipe = vision3();
    recipe.film.format = frame::FINE.into();

    for (width, height) in [(1, 1), (3, 17), (9, 2)] {
        compare(renderer, "tiny", &recipe, &scramble(width, height));
    }
}

/// An image no texture can hold is refused, not attempted.
#[test]
fn oversized_images_are_refused() {
    let Some(renderer) = renderer() else {
        return;
    };

    // A megapixel in one row: past any device's texture limit
    let input = Image::new(1 << 20, 1, [0.18; 3]);

    let srgb = RgbSpace::parse("srgb").expect("built in");
    let plan = Plan::new(
        &Library::Embedded,
        &vision3(),
        &srgb,
        &srgb,
        input.width,
        input.height,
    )
    .expect("the recipe resolves");

    let refusal = renderer.render(&plan, &input);
    assert!(
        matches!(refusal, Err(emulsion_gpu::Error::TooLarge { .. })),
        "{:?}",
        refusal.map(|image| (image.width, image.height))
    );
}
