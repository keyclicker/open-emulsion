//! End-to-end properties of the CPU reference pipeline.

use emulsion_core::colorimetry::RgbSpace;
use emulsion_core::emulsion::Emulsion;
use emulsion_core::image::{Image, Pixel};
use emulsion_core::plan::{Positive, grain_of};
use emulsion_core::spectrum::Edge;
use emulsion_core::stock::Stock;
use emulsion_core::{Library, Plan, Recipe, render};

const FILM: &str = "kodak_vision3_500t_5219";
const PRINT: &str = "kodak_vision_2383";

/// A recipe with the spatial effects off: only tone and colour.
fn clean(film: &str, print: &str) -> Recipe {
    let mut recipe = Recipe::new(film, print);
    recipe.film.grain = 0.0;
    recipe.film.halation = 0.0;
    recipe.film.scatter = 0.0;
    recipe.print.grain = 0.0;
    recipe.print.scatter = 0.0;
    recipe
}

/// Resolve a recipe for a small linear-sRGB image.
fn plan(recipe: &Recipe) -> Plan {
    let space = RgbSpace::parse("linear-srgb").unwrap();
    Plan::new(&Library::Embedded, recipe, &space, &space, 16, 16).unwrap()
}

/// Render one flat colour and return the centre pixel.
fn render_flat(plan: &Plan, colour: Pixel) -> Pixel {
    render::render(plan, &Image::new(16, 16, colour)).pixels[8 * 16 + 8]
}

fn assert_close(a: f32, b: f32, tolerance: f32, what: &str) {
    assert!((a - b).abs() <= tolerance, "{what}: {a} vs {b}");
}

#[test]
fn neutrals_expose_all_records_equally() {
    let plan = plan(&clean(FILM, PRINT));

    for gray in [0.01, 0.18, 1.0, 20.0] {
        let exposure = render::expose(&plan, &Image::new(4, 4, [gray; 3]));
        for record in exposure.pixels[0] {
            assert_close(record / gray, 1.0, 2e-3, "exposure of a gray");
        }
    }
}

#[test]
fn inhibition_leaves_uniform_neutrals_on_the_datasheet_curve() {
    let with = plan(&clean(FILM, PRINT));
    let without = {
        let mut recipe = clean(FILM, PRINT);
        recipe.film.adjacency = 0.0;
        plan(&recipe)
    };
    assert!(with.inhibition[0][0] > 0.0);
    assert_eq!(without.inhibition, [[0.0; 3]; 3]);

    for stops in -6..=6 {
        let exposure = Image::new(16, 16, [0.18 * 2f32.powi(stops); 3]);
        let a = render::develop(&with, exposure.clone()).pixels[0];
        let b = render::develop(&without, exposure).pixels[0];

        for k in 0..3 {
            assert_close(a[k], b[k], 2e-3, "dye amount of a neutral");
        }
    }
}

#[test]
fn interimage_steepens_a_single_record() {
    // A red-only exposure step develops more cyan contrast than the
    // same step inside a neutral: the other layers release no extra
    // inhibitor to hold it back
    let plan = plan(&clean(FILM, PRINT));
    let cyan = |exposure: Pixel| {
        render::develop(&plan, Image::new(16, 16, exposure)).pixels[0][0]
    };

    let neutral = cyan([0.36; 3]) - cyan([0.18; 3]);
    let separation = cyan([0.36, 0.18, 0.18]) - cyan([0.18; 3]);
    let ratio = separation / neutral;

    // Patents put working colour negatives at 1.1–1.35
    assert!((1.03..1.4).contains(&ratio), "gamma ratio {ratio}");
}

#[test]
fn the_reference_gray_prints_to_a_neutral_tenth_of_white() {
    let mut recipe = clean(FILM, PRINT);
    recipe.view.white = "light".into();
    recipe.view.flare = 0.0;
    let plan = plan(&recipe);

    // LAD: a 16 % gray prints to visual density 1.0
    let [r, g, b] = render_flat(&plan, [0.16; 3]);
    assert_close(g, 0.1, 0.004, "luminance of the LAD patch");
    assert_close(r / g, 1.0, 0.03, "red of the LAD patch");
    assert_close(b / g, 1.0, 0.03, "blue of the LAD patch");
}

#[test]
fn more_exposure_prints_lighter_and_tone_is_monotone() {
    let plan = plan(&clean(FILM, PRINT));

    let mut last = 0.0;
    for stops in -8..=8 {
        let [_, g, _] = render_flat(&plan, [0.18 * 2f32.powi(stops); 3]);
        assert!(g >= last, "tone reverses at {stops} stops");
        last = g;
    }
    assert!(last > 0.9, "eight stops over is near base white: {last}");
}

#[test]
fn a_calibrated_scan_prints_neutrals_like_the_optical_path() {
    let optical = plan(&clean(FILM, PRINT));
    let scanned = {
        let mut recipe = clean(FILM, PRINT);
        recipe.transfer.kind = "scan".into();
        recipe.transfer.scanner = "arriscan".into();
        plan(&recipe)
    };

    for stops in -4..=4 {
        let gray = [0.18 * 2f32.powi(stops); 3];
        let (a, b) = (render_flat(&optical, gray), render_flat(&scanned, gray));
        for k in 0..3 {
            assert_close(a[k], b[k], 4e-3, "scanned vs optical gray");
        }
    }

    // Colours are where the two differ: the scanner's narrow bands
    // see less crosstalk between the dyes
    let red = [0.5, 0.05, 0.05];
    let (a, b) = (render_flat(&optical, red), render_flat(&scanned, red));
    assert!((a[0] - b[0]).abs() + (a[1] - b[1]).abs() > 2e-3);
}

#[test]
fn inverting_a_scan_recovers_the_scene_grays() {
    let mut recipe = clean(FILM, "none");
    recipe.transfer.kind = "scan".into();
    recipe.transfer.scanner = "status_m".into();
    recipe.transfer.inversion = "exact".into();
    let plan = plan(&recipe);
    assert!(matches!(plan.positive, Positive::Direct { .. }));

    // On the straight line the inversion is exact; toe and shoulder
    // compress, as film does
    for gray in [0.045, 0.09, 0.18, 0.36, 0.72] {
        let [r, g, b] = render_flat(&plan, [gray; 3]);
        assert_close(g / gray, 1.0, 0.03, "recovered gray");
        assert_close(r / g, 1.0, 0.03, "recovered red");
        assert_close(b / g, 1.0, 0.03, "recovered blue");
    }
}

#[test]
fn paper_prints_brighter_than_projection_film() {
    let film = plan(&clean(FILM, PRINT));
    let paper = {
        let mut recipe = clean(FILM, "kodak_endura_premier");
        recipe.transfer.light = "enlarger".into();
        plan(&recipe)
    };

    // Print film aims its gray at a tenth of white for a dark room,
    // paper at 0.75 D for a lit one
    let gray = [0.18; 3];
    assert!(render_flat(&paper, gray)[1] > 1.5 * render_flat(&film, gray)[1]);
}

#[test]
fn grain_follows_selwyn_across_formats() {
    // The same film on a frame four times wider puts sixteen times
    // the area under a pixel: a quarter of the rms, before the dye
    // clouds take their share of it
    let sigma = |format: &str| {
        let mut recipe = Recipe::new(FILM, PRINT);
        recipe.film.format = format.into();
        let plan = plan(&recipe);
        plan.grain.unwrap().sigma.sample([0.8; 3])[1]
    };

    let ratio = sigma("36") / sigma("9");
    assert!((ratio - 0.25).abs() < 1e-4, "{ratio}");
}

#[test]
fn rem_jet_removes_halation_and_its_absence_adds_it() {
    let halation = |antihalation: &str| {
        let mut recipe = Recipe::new(FILM, PRINT);
        recipe.film.antihalation = antihalation.into();
        plan(&recipe).halation.map(|h| h.strength[0])
    };

    assert_eq!(halation("remjet"), None);

    let dyed = halation("dye_layer").unwrap();
    let bare = halation("none").unwrap();
    assert!(bare > 5.0 * dyed, "{bare} vs {dyed}");
}

#[test]
fn every_preset_resolves() {
    let library = Library::Embedded;
    let space = RgbSpace::parse("srgb").unwrap();

    let names = library.list("presets");
    assert!(names.len() >= 10);

    for name in names {
        let recipe = Recipe::preset(&library, &name)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        Plan::new(&library, &recipe, &space, &space, 64, 48)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
    }
}

#[test]
fn an_85_filter_brings_tungsten_film_back_to_neutral_in_daylight() {
    // Blue-to-red exposure ratio of a gray, per setup
    let cast = |light: &str, filter: &str| {
        let mut recipe = clean(FILM, PRINT);
        recipe.film.light = light.into();
        recipe.film.filter = filter.into();

        let exposure =
            render::expose(&plan(&recipe), &Image::new(4, 4, [0.18; 3]));
        exposure.pixels[0][2] / exposure.pixels[0][0]
    };

    let balanced = cast("balanced", "none");
    let daylight = cast("d55", "none");
    let corrected = cast("d55", "85");

    // Daylight on tungsten film is very blue; the 85 undoes most of it
    assert!((balanced - 1.0).abs() < 2e-3);
    assert!(daylight > 2.0, "{daylight}");
    assert!((corrected - 1.0).abs() < 0.25, "{corrected}");
}

#[test]
fn a_gamma_inverted_scan_keeps_the_films_shoulder() {
    let scan = |inversion: &str| {
        let mut recipe = clean(FILM, "none");
        recipe.transfer.kind = "scan".into();
        recipe.transfer.inversion = inversion.into();
        plan(&recipe)
    };
    let (gamma, exact) = (scan("gamma"), scan("exact"));

    // Mid gray comes back in both
    assert_close(render_flat(&gamma, [0.18; 3])[1], 0.18, 0.01, "gray");

    // Seven stops over, the exact inversion still returns the scene;
    // the straight-line one has rolled off with the film
    let bright = [0.18 * 128.0; 3];
    let (rolled, linear) = (
        render_flat(&gamma, bright)[1],
        render_flat(&exact, bright)[1],
    );
    assert!(rolled < 0.8 * linear, "{rolled} vs {linear}");

    // Unexposed film is black
    assert!(render_flat(&gamma, [0.0; 3])[1] < 1e-3);
}

#[test]
fn warm_colours_expose_every_film_alike() {
    // A warm colour once exposed Gold 200's red record 14 times too
    // much: its upsampled spectrum hid a spike in the far red, where
    // only some films are sensitive. Films differ in the red record
    // by tens of percent, not by factors.
    let library = Library::Embedded;
    let space = RgbSpace::parse("linear-srgb").unwrap();

    for film in library.stock_ids() {
        let recipe = clean(&film, PRINT);
        let Ok(plan) = Plan::new(&library, &recipe, &space, &space, 4, 4)
        else {
            continue;
        };

        for colour in [[0.5, 0.2, 0.15], [0.6, 0.1, 0.05], [0.5, 0.4, 0.1]] {
            let exposure = render::expose(&plan, &Image::new(4, 4, colour));
            let red = exposure.pixels[0][0] / colour[0];

            assert!((0.5..1.6).contains(&red), "{film} {colour:?}: ×{red}");
        }
    }
}

#[test]
fn the_print_stock_adds_its_own_grain_and_softness() {
    // 2383 publishes granularity and MTF: a contact print carries both
    let mut recipe = Recipe::new(FILM, PRINT);
    recipe.film.format = "super35".into();
    let space = RgbSpace::parse("linear-srgb").unwrap();
    let plan =
        Plan::new(&Library::Embedded, &recipe, &space, &space, 4096, 3072)
            .unwrap();

    assert!(plan.print_grain.is_some());
    assert_eq!(plan.transfer_spread.len(), 2);

    // Paper sheets publish neither: what softens the print is the
    // enlarging lens alone
    let mut paper = Recipe::new(FILM, "kodak_endura_premier");
    paper.transfer.light = "enlarger".into();
    let resolve = |recipe: &Recipe| {
        Plan::new(&Library::Embedded, recipe, &space, &space, 4096, 3072)
            .unwrap()
    };
    let plan = resolve(&paper);

    assert!(plan.print_grain.is_none());
    assert_eq!(plan.transfer_spread.len(), 1);

    paper.transfer.lens = "none".into();
    assert!(resolve(&paper).transfer_spread.is_empty());
}

#[test]
fn the_transfer_has_the_lens_of_its_kind() {
    // 6 µm pixels: Super 35 at 4K
    let space = RgbSpace::parse("linear-srgb").unwrap();
    let spread = |edit: &dyn Fn(&mut Recipe)| {
        let mut recipe = Recipe::new(FILM, PRINT);
        recipe.film.format = "24.576".into();
        recipe.print.scatter = 0.0;
        edit(&mut recipe);

        Plan::new(&Library::Embedded, &recipe, &space, &space, 4096, 3072)
            .unwrap()
            .transfer_spread
    };

    // Print film is contact printed
    assert!(spread(&|_| {}).is_empty());

    // A scan: the film scanner, half contrast at 43 cycles/mm, which
    // is a blur of 4.36 µm
    let scan = spread(&|recipe| recipe.transfer.kind = "scan".into());
    assert_eq!(scan.len(), 1);
    assert_eq!(scan[0].weight, [1.0; 3]);
    assert_close(scan[0].sigma[1], 4.358 / 6.0, 1e-3, "the scanner's blur");

    // An enlargement: the enlarging lens, softest in red
    let paper = spread(&|recipe| {
        recipe.print.stock = "kodak_endura_premier".into();
    });
    assert_close(paper[0].sigma[0], 4.358 / 6.0, 1e-3, "red through it");
    assert!(paper[0].sigma[2] < paper[0].sigma[1]);

    // Named: twice the frequency, half the blur; and it widens the
    // print stock's own scatter instead of adding a lobe
    let named = spread(&|recipe| recipe.transfer.lens = "86".into());
    assert_close(named[0].sigma[1], 0.5 * scan[0].sigma[1], 1e-3, "a lens");

    let alone = spread(&|recipe| recipe.print.scatter = 1.0);
    let both = spread(&|recipe| {
        recipe.print.scatter = 1.0;
        recipe.transfer.lens = "43".into();
    });
    assert_eq!(both.len(), alone.len());
    for (both, alone) in both.iter().zip(&alone) {
        let expected = alone.sigma[1].hypot(scan[0].sigma[1]);
        assert_close(both.sigma[1], expected, 1e-3, "variances add");
    }

    // A lens softens the grain with the picture
    let rms = |lens: &str| {
        let mut recipe =
            Recipe::preset(&Library::Embedded, "vision3_500t_scan").unwrap();
        recipe.film.format = "1.536".into();
        recipe.transfer.lens = lens.into();
        let plan =
            Plan::new(&Library::Embedded, &recipe, &space, &space, 256, 256)
                .unwrap();

        let output = render::render(&plan, &Image::new(256, 256, [0.18; 3]));
        let green = || output.pixels.iter().map(|p| p[1] as f64);
        let mean = green().sum::<f64>() / 65536.0;
        (green().map(|v| (v - mean).powi(2)).sum::<f64>() / 65536.0).sqrt()
    };
    let (sharp, soft) = (rms("none"), rms("auto"));
    assert!(soft < 0.75 * sharp, "{soft} against {sharp}");
}

#[test]
fn grain_reads_as_published_through_the_standard_aperture() {
    // 2 µm pixels resolve the dye clouds; the mean of a 48 µm disc of
    // them must still have the rms the datasheet gives for it
    let (side, pixel_um) = (640, 2.0);
    let space = RgbSpace::parse("linear-srgb").unwrap();

    let mut recipe = Recipe::new(FILM, PRINT);
    recipe.film.format = format!("{}", side as f64 * pixel_um * 1e-3);
    let plan =
        Plan::new(&Library::Embedded, &recipe, &space, &space, side, side)
            .unwrap();

    let flat = Image::new(side, side, [0.18; 3]);
    let negative = render::develop(&plan, render::expose(&plan, &flat));
    let grain = render::grain(&plan, &negative).expect("500T has grain");

    // Discs of 24 µm radius, every 12 pixels
    let radius = (24.0 / pixel_um) as isize;
    let centres: Vec<usize> = (radius as usize..side - radius as usize)
        .step_by(12)
        .collect();
    let mut sums = [0.0f64; 3];
    for &cy in &centres {
        for &cx in &centres {
            let (mut total, mut count) = ([0.0f64; 3], 0.0);
            for dy in -radius..=radius {
                for dx in -radius..=radius {
                    if dx * dx + dy * dy > radius * radius {
                        continue;
                    }
                    let x = (cx as isize + dx) as usize;
                    let y = (cy as isize + dy) as usize;
                    for k in 0..3 {
                        total[k] += grain.pixels[y * side + x][k] as f64;
                    }
                    count += 1.0;
                }
            }
            for k in 0..3 {
                sums[k] += (total[k] / count).powi(2);
            }
        }
    }

    let stock = Stock::load(&Library::Embedded, FILM).unwrap();
    let film = Emulsion::build(&Library::Embedded, &stock).unwrap();
    let published = grain_of(&Library::Embedded, &stock, &film)
        .unwrap()
        .expect("500T publishes granularity");

    let amounts = negative.pixels[0];
    for k in 0..3 {
        let read = (sums[k] / (centres.len() * centres.len()) as f64).sqrt();
        let sigma = published.sigma[k].eval(amounts[k] as f64, Edge::Hold);
        assert!(
            (read / sigma - 1.0).abs() < 0.06,
            "record {k}: {read} read, {sigma} published"
        );
    }

    // A pixel reads far less than Selwyn's law from that figure: the
    // clouds are as wide as it is
    let count = grain.pixels.len() as f64;
    let pixel = (grain
        .pixels
        .iter()
        .map(|p| (p[1] as f64).powi(2))
        .sum::<f64>()
        / count)
        .sqrt();
    let selwyn = published.sigma[1].eval(amounts[1] as f64, Edge::Hold)
        * (std::f64::consts::PI * 24.0f64.powi(2)).sqrt()
        / pixel_um;
    assert!(
        pixel < 0.5 * selwyn && pixel > 0.2 * selwyn,
        "{pixel}, {selwyn}"
    );
}

#[test]
fn grain_leaves_the_mean_colour_alone_at_any_pixel_size() {
    // Pixels of 1.5 µm carry 5 times the rms of the published 48 µm
    // figure; a patch of them must still average to the grainless
    // patch, through a print and through an inverted scan. Where the
    // noise reaches below black the display clips it, and the mean
    // with it: there, only as far as note 3 says
    let side = 256;
    let space = RgbSpace::parse("linear-srgb").unwrap();
    let scan = Recipe::preset(&Library::Embedded, "vision3_500t_scan").unwrap();
    let resolve = |recipe: &Recipe| {
        Plan::new(&Library::Embedded, recipe, &space, &space, side, side)
            .unwrap()
    };

    for (name, mut recipe) in
        [("print", Recipe::new(FILM, PRINT)), ("scan", scan)]
    {
        recipe.film.halation = 0.0;
        recipe.film.scatter = 0.0;

        // 1.5 µm, 6 µm and 140 µm per pixel
        for format in ["0.384", "1.536", "36"] {
            recipe.film.format = format.into();
            let grainless = {
                let mut recipe = recipe.clone();
                recipe.film.grain = 0.0;
                recipe.print.grain = 0.0;
                recipe
            };
            let (plan, flat) = (resolve(&recipe), resolve(&grainless));

            // The mean of a patch has grain of its own, by Selwyn's
            // law: 1 % rms on a patch 0.384 mm wide, over seeds. Three
            // times that is no shift
            let width_mm: f64 = format.parse().unwrap();
            let chance = (0.03 * 0.384 / width_mm).max(0.005);

            for colour in [[0.18; 3], [0.3, 0.12, 0.05]] {
                let input = Image::new(side, side, colour);
                let grainy = render::render(&plan, &input);
                let expected = render::render(&flat, &input).pixels[0];

                let count = grainy.pixels.len() as f64;
                for k in 0..3 {
                    let channel = || grainy.pixels.iter().map(|p| p[k] as f64);
                    let clipped = channel().filter(|&v| v <= 0.0).count();
                    let limit = match clipped as f64 > 0.002 * count {
                        true => 0.3,
                        false => chance,
                    };

                    let mean = channel().sum::<f64>() / count;
                    let error = mean / expected[k] as f64 - 1.0;
                    assert!(
                        error.abs() < limit,
                        "{name}, {format} mm, {colour:?}, channel {k}: {error:+.4}"
                    );
                }
            }
        }
    }
}
