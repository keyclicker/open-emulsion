//! Seconds per stage of the default look over the test chart, on the
//! GPU and on the CPU reference.
//!
//! ```sh
//! cargo run --release -p emulsion-gpu --example bench [width]
//! ```
//!
//! `width` defaults to 6000: a 24-megapixel image, 3:2.

use std::time::{Duration, Instant};

use emulsion_core::colorimetry::RgbSpace;
use emulsion_core::{Image, Library, Plan, Recipe, chart, render};
use emulsion_gpu::blocking::Renderer;

/// Width of the benchmark image when none is given.
const WIDTH: usize = 6000;

/// GPU renders timed: the first one also pages the textures in.
const RUNS: usize = 3;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let width = match std::env::args().nth(1) {
        Some(width) => width.parse()?,
        None => WIDTH,
    };

    let library = Library::Embedded;
    let srgb = RgbSpace::parse("srgb")?;
    let linear = RgbSpace::parse("linear-srgb")?;
    let recipe = Recipe::new("kodak_vision3_500t_5219", "kodak_vision_2383");

    let input = chart::chart(&library, &linear, width)?;
    let megapixels = (input.width * input.height) as f64 / 1e6;
    println!(
        "{}, {} × {} px ({megapixels:.1} MP)",
        recipe.name, input.width, input.height
    );

    let (plan, planning) = timed(|| {
        Plan::new(&library, &recipe, &srgb, &srgb, input.width, input.height)
    });
    let plan = plan?;
    println!("plan      {:8.3} s", planning.as_secs_f64());

    // -----------------------------------------------------------------
    // GPU
    // -----------------------------------------------------------------

    let (renderer, start) = timed(Renderer::new);
    let renderer = renderer?;
    println!(
        "\n{}: ready in {:.3} s",
        renderer.adapter(),
        start.as_secs_f64()
    );

    let mut gpu = None;
    for run in 1..=RUNS {
        let (output, timings) = renderer.render_timed(&plan, &input)?;
        println!("run {run}");

        let steps = [
            ("upload", timings.upload),
            ("expose", timings.expose),
            ("scatter", timings.scatter),
            ("develop", timings.develop),
            ("print", timings.print),
            ("download", timings.download),
            ("total", timings.total()),
        ];
        for (step, time) in steps {
            println!("  {step:8}{:8.3} s", time.as_secs_f64());
        }

        gpu = Some(output);
    }

    // -----------------------------------------------------------------
    // CPU reference
    // -----------------------------------------------------------------

    println!("\nCPU reference, {} threads", rayon_threads());

    let (exposure, expose) = timed(|| render::expose(&plan, &input));
    let (scattered, scatter) = timed(|| render::scatter(&plan, exposure));
    let ((negative, grain), develop) = timed(|| {
        let negative = render::develop(&plan, scattered);
        let grain = render::grain(&plan, &negative);
        (negative, grain)
    });
    let (cpu, print) = timed(|| render::print(&plan, negative, grain));

    let steps = [
        ("expose", expose),
        ("scatter", scatter),
        ("develop", develop),
        ("print", print),
        ("total", expose + scatter + develop + print),
    ];
    for (step, time) in steps {
        println!("  {step:8}{:8.3} s", time.as_secs_f64());
    }

    let gpu = gpu.expect("at least one run");
    println!(
        "\nmax |GPU − CPU| of the output: {:.2e}",
        distance(&gpu, &cpu)
    );

    Ok(())
}

/// Run `work` and time it.
fn timed<T>(work: impl FnOnce() -> T) -> (T, Duration) {
    let start = Instant::now();
    let value = work();

    (value, start.elapsed())
}

/// Threads the CPU reference runs on.
fn rayon_threads() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get())
}

/// The largest difference between two images of one size.
fn distance(a: &Image, b: &Image) -> f32 {
    let pairs = a.pixels.iter().flatten().zip(b.pixels.iter().flatten());

    pairs.map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
}
