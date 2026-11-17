//! Follow one colour through every stage:
//! `cargo run --example trace -- <preset> <r> <g> <b>` (linear sRGB).

use emulsion_core::colorimetry::RgbSpace;
use emulsion_core::image::Image;
use emulsion_core::{Library, Plan, Recipe, render};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [preset, r, g, b] = args.as_slice() else {
        eprintln!("usage: trace <preset> <r> <g> <b>");
        std::process::exit(2);
    };
    let colour = [r, g, b].map(|v| v.parse::<f32>().expect("a number"));

    let library = Library::Embedded;
    let space = RgbSpace::parse("linear-srgb").unwrap();
    let mut recipe = Recipe::preset(&library, preset).unwrap();
    recipe.film.grain = 0.0;
    recipe.print.grain = 0.0;

    let plan = Plan::new(&library, &recipe, &space, &space, 8, 8).unwrap();
    let centre = |image: &Image| image.pixels[4 * 8 + 4];

    let exposure = render::expose(&plan, &Image::new(8, 8, colour));
    let scattered = render::scatter(&plan, exposure.clone());
    let negative = render::develop(&plan, scattered.clone());
    let output = render::print(&plan, negative.clone(), None);

    println!("input (linear sRGB)   {colour:.4?}");
    println!("exposure (white = 1)  {:.4?}", centre(&exposure));
    println!(
        "log exposure          {:.3?}",
        centre(&scattered).map(|v| v.max(1e-9).log10())
    );
    println!("negative dye amounts  {:.3?}", centre(&negative));
    println!("output (linear)       {:.4?}", centre(&output));
}
