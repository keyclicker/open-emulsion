//! `emulsion`: run a film look over an image.

mod io;

use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use emulsion_core::colorimetry::RgbSpace;
use emulsion_core::recipe::FORMATS;
use emulsion_core::stock::Stock;
use emulsion_core::{Image, Library, Plan, Recipe, render};
use emulsion_gpu::blocking::Renderer;

/// Physically based film emulation.
#[derive(Parser)]
#[command(name = "emulsion", version, about)]
struct Cli {
    /// Read stocks and presets from this directory instead of the
    /// data built into the binary.
    #[arg(long, global = true)]
    data: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Develop an image.
    Render(RenderArgs),
    /// List stocks, presets or formats.
    List {
        /// What to list.
        #[arg(value_parser = ["stocks", "presets", "formats"])]
        what: String,
    },
    /// Print a preset as TOML, to start a recipe of your own from.
    Show {
        /// Preset name.
        preset: String,
    },
    /// Write the scene-linear test chart.
    Chart {
        /// Output image; OpenEXR keeps its 16 stops.
        #[arg(short, long)]
        output: PathBuf,
        /// Width in pixels. The chart is 3:2.
        #[arg(long, default_value_t = 1800)]
        width: usize,
    },
}

#[derive(Parser)]
struct RenderArgs {
    /// Input image: PNG, JPEG, TIFF or OpenEXR.
    input: PathBuf,

    /// Output image. The extension picks the format.
    #[arg(short, long)]
    output: PathBuf,

    /// Preset to start from.
    #[arg(short, long, conflicts_with = "recipe")]
    preset: Option<String>,

    /// Recipe file to start from.
    #[arg(short, long)]
    recipe: Option<PathBuf>,

    /// Camera film stock id.
    #[arg(long)]
    film: Option<String>,

    /// Print stock id, or "none".
    #[arg(long)]
    print: Option<String>,

    /// Exposure compensation, stops.
    #[arg(short, long, allow_negative_numbers = true)]
    exposure: Option<f64>,

    /// Override any recipe field: `--set film.grain=0.5`.
    #[arg(long = "set", value_name = "KEY=VALUE")]
    overrides: Vec<String>,

    /// Colour space of the input. Default: sRGB, or linear sRGB for
    /// OpenEXR.
    #[arg(long)]
    input_space: Option<String>,

    /// Colour space of the output. Default: sRGB, or linear sRGB for
    /// OpenEXR.
    #[arg(long)]
    output_space: Option<String>,

    /// Render with the CPU reference instead of the GPU.
    #[arg(long)]
    cpu: bool,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let library = match cli.data {
        Some(dir) => Library::Directory(dir),
        None => Library::Embedded,
    };

    match cli.command {
        Command::Render(args) => run_render(&library, &args),
        Command::List { what } => {
            list(&library, &what);
            Ok(())
        }
        Command::Show { preset } => {
            print!("{}", Recipe::preset(&library, &preset)?.to_toml());
            Ok(())
        }
        Command::Chart { output, width } => {
            let space = RgbSpace::parse("linear-srgb")?;
            let chart = emulsion_core::chart::chart(&library, &space, width)?;
            io::write(&output, &chart)
                .with_context(|| format!("writing {}", output.display()))
        }
    }
}

/// `emulsion list`.
fn list(library: &Library, what: &str) {
    match what {
        "stocks" => {
            for id in library.stock_ids() {
                match Stock::load(library, &id) {
                    Ok(stock) => {
                        println!(
                            "{id:32} {:?}: {}",
                            stock.meta.kind, stock.meta.name
                        )
                    }
                    Err(error) => println!("{id:32} unreadable: {error}"),
                }
            }
        }
        "presets" => {
            for name in library.list("presets") {
                match Recipe::preset(library, &name) {
                    Ok(recipe) => println!("{name:32} {}", recipe.description),
                    Err(error) => println!("{name:32} unreadable: {error}"),
                }
            }
        }
        _ => {
            for format in FORMATS {
                println!(
                    "{:16} {:6.2} × {:.2} mm",
                    format.name, format.width_mm, format.height_mm
                );
            }
        }
    }
}

/// `emulsion render`.
fn run_render(library: &Library, args: &RenderArgs) -> Result<()> {
    let recipe = recipe(library, args)?;

    let is_exr = |path: &PathBuf| path.extension().is_some_and(|e| e == "exr");
    let space =
        |explicit: &Option<String>, path: &PathBuf| -> Result<RgbSpace> {
            let name = match explicit {
                Some(name) => name.as_str(),
                None if is_exr(path) => "linear-srgb",
                None => "srgb",
            };
            Ok(RgbSpace::parse(name)?)
        };
    let input_space = space(&args.input_space, &args.input)?;
    let output_space = space(&args.output_space, &args.output)?;

    let input = io::read(&args.input, &input_space)
        .with_context(|| format!("reading {}", args.input.display()))?;

    let plan = Plan::new(
        library,
        &recipe,
        &input_space,
        &output_space,
        input.width,
        input.height,
    )?;

    let output = match args.cpu {
        true => render::render(&plan, &input),
        false => render_gpu(&plan, &input)?,
    };

    io::write(&args.output, &output)
        .with_context(|| format!("writing {}", args.output.display()))?;

    eprintln!(
        "{}: {} × {} px, {:.1} µm per pixel",
        recipe.name, input.width, input.height, plan.pixel_um
    );
    Ok(())
}

/// Render on the GPU, or on the CPU reference if this machine has no
/// adapter that can.
fn render_gpu(plan: &Plan, input: &Image) -> Result<Image> {
    let renderer = match Renderer::new() {
        Ok(renderer) => renderer,
        Err(error) => {
            eprintln!("warning: {error}; rendering on the CPU");
            return Ok(render::render(plan, input));
        }
    };

    renderer
        .render(plan, input)
        .context("rendering on the GPU (--cpu does without it)")
}

/// The recipe a render runs: preset or file, then flags on top.
fn recipe(library: &Library, args: &RenderArgs) -> Result<Recipe> {
    let base = match (&args.preset, &args.recipe) {
        (Some(name), _) => Recipe::preset(library, name)?,
        (_, Some(path)) => {
            let text = std::fs::read_to_string(path)
                .with_context(|| format!("reading {}", path.display()))?;
            Recipe::parse(&path.display().to_string(), &text)?
        }
        (None, None) => {
            let film = args.film.as_deref().context(
                "name a look: --preset, --recipe, or at least --film",
            )?;
            Recipe::new(film, "kodak_vision_2383")
        }
    };

    // Overrides edit the recipe as a TOML tree with every field
    // written out, so each is reachable and its type is known
    let mut tree: toml::Table = base.to_toml().parse()?;

    let mut overrides = args.overrides.clone();
    if let Some(film) = &args.film {
        overrides.push(format!("film.stock={film}"));
    }
    if let Some(print) = &args.print {
        overrides.push(format!("print.stock={print}"));
    }
    if let Some(exposure) = args.exposure {
        overrides.push(format!("film.exposure={exposure}"));
    }

    for item in &overrides {
        let (key, value) = item
            .split_once('=')
            .with_context(|| format!("--set wants KEY=VALUE, got {item:?}"))?;
        set(&mut tree, key, value)?;
    }

    let text = toml::to_string(&tree)?;
    Ok(Recipe::parse("recipe", &text)?)
}

/// Set field `a.b` of a recipe tree, keeping the field's type: text
/// stays text even when it looks like a number (`film.format=70`).
fn set(tree: &mut toml::Table, key: &str, value: &str) -> Result<()> {
    let unknown = || format!("no recipe field {key:?}");

    let mut path: Vec<&str> = key.split('.').collect();
    let leaf = path.pop().with_context(unknown)?;

    let mut table = tree;
    for part in path {
        table = table
            .get_mut(part)
            .and_then(toml::Value::as_table_mut)
            .with_context(unknown)?;
    }
    let field = table.get_mut(leaf).with_context(unknown)?;

    *field = match field {
        toml::Value::String(_) => toml::Value::String(value.to_owned()),
        _ => format!("v = {value}")
            .parse::<toml::Table>()
            .ok()
            .and_then(|mut parsed| parsed.remove("v"))
            .with_context(|| format!("{key}: cannot read {value:?}"))?,
    };

    Ok(())
}
