//! Check the model against published numbers it was not built from:
//! `cargo run --example validate`.

use emulsion_core::colorimetry::Observer;
use emulsion_core::densitometry::Densitometer;
use emulsion_core::emulsion::Emulsion;
use emulsion_core::math::least_squares;
use emulsion_core::plan::{View, printer_light};
use emulsion_core::{Edge, Library, Recipe};

fn main() {
    let library = Library::Embedded;
    let observer = Observer::cie_1931(&library).unwrap();
    let status_m = Densitometer::status_m(&library).unwrap();
    let apd = Densitometer::apd(&library).unwrap();

    // ----------------------------------------------------------------
    // Print film: neutral of visual density 1.0 vs Kodak's LAD aim
    // ----------------------------------------------------------------

    println!("# Print: Status A of a visual neutral of density 1.0");
    println!("#   Kodak H-61B LAD aim for 2383: 1.09 1.06 1.03");
    println!("#   Fuji aim for 3513DI:          1.10 1.05 1.05");
    let recipe = Recipe::new("kodak_vision3_500t_5219", "kodak_vision_2383");
    let view = View::new(&library, &recipe, &observer, false).unwrap();

    let prints = [
        "kodak_vision_2383",
        "kodak_vision_premier_2393",
        "fuji_eterna_cp_3513di",
        "fuji_eterna_cp_3523xd",
    ];
    for id in prints {
        let Ok(print) = Emulsion::load(&library, id) else {
            continue;
        };
        let aim = view.neutral(&print, 1.0);
        let status_a = print.status_density(aim);

        // Slope of each record at the aim: H-61B implies 2.8
        let slopes: Vec<f64> = (0..3)
            .map(|k| {
                let curve = &print.curves[k];
                let x =
                    emulsion_core::math::bisect(curve.lo(), curve.hi(), |x| {
                        curve.eval(x, Edge::Hold) - aim[k]
                    });
                (curve.eval(x + 0.05, Edge::Hold)
                    - curve.eval(x - 0.05, Edge::Hold))
                    / 0.1
            })
            .collect();

        println!("{id:28} status A {status_a:.3?}  slope {slopes:.2?}");
    }

    // ----------------------------------------------------------------
    // Negatives: gray point, printing gamma, Status M → APD
    // ----------------------------------------------------------------

    println!();
    println!("# Negative: 18 % gray, and what a 2383 printer sees");
    println!("#   LAD (16 % gray) Status M:           0.80 1.20 1.60");
    println!("#   18 % gray above D-min, APD (ACES):  0.70");
    println!("#   printing gamma (7 points / stop):   0.58");
    println!("#   Status M → APD diagonal, 5219:      1.100 1.022 0.958");
    println!("#   Status M → APD diagonal, 5207:      1.087 1.023 0.955");

    let print = Emulsion::load(&library, "kodak_vision_2383").unwrap();
    let light = printer_light(&library, "printer").unwrap();
    let printer = Densitometer::new(print.sensitivity.map(|s| s * light));

    for id in library.stock_ids() {
        let Ok(film) = Emulsion::load(&library, &id) else {
            continue;
        };
        let Some(gray) = film.gray_log_exposure else {
            continue;
        };

        let density = |eyes: &Densitometer, x: f64| {
            eyes.density(&film.spectral_density(film.develop([x; 3])))
        };
        let base = |eyes: &Densitometer| eyes.density(&film.dmin);

        let gray_m = density(&status_m, gray);
        let gray_apd: Vec<f64> = (0..3)
            .map(|k| density(&apd, gray)[k] - base(&apd)[k])
            .collect();

        // Printing gamma over the two stops around gray
        let (lo, hi) =
            (density(&printer, gray - 0.3), density(&printer, gray + 0.3));
        let gamma: Vec<f64> = (0..3).map(|k| (hi[k] - lo[k]) / 0.6).collect();

        // Status M → APD over a set of colour patches: least squares
        // with an offset, as S-2008-002 Annex C does
        let mut rows = Vec::new();
        let mut targets: [Vec<f64>; 3] = Default::default();
        for step in 0..125 {
            let amounts =
                [step % 5, (step / 5) % 5, step / 25].map(|i| i as f64 * 0.5);
            let spectral = film.spectral_density(amounts);

            let m = status_m.density(&spectral);
            rows.push(vec![m[0], m[1], m[2], 1.0]);
            let a = apd.density(&spectral);
            for k in 0..3 {
                targets[k].push(a[k]);
            }
        }
        let diagonal: Vec<f64> = (0..3)
            .map(|k| least_squares(&rows, &targets[k]).unwrap()[k])
            .collect();

        println!(
            "{id:28} gray {gray:6.2}  M {gray_m:.2?}  APD−Dmin {gray_apd:.2?}  \
             γ_print {gamma:.2?}  M→APD {diagonal:.3?}"
        );
    }
}
