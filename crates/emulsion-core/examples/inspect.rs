//! Print the derived model of a stock: `cargo run --example inspect -- <id>`.

use emulsion_core::Library;
use emulsion_core::emulsion::Emulsion;
use emulsion_core::plan::grain_of;
use emulsion_core::stock::Stock;

fn main() {
    let library = Library::Embedded;
    let ids: Vec<String> = std::env::args().skip(1).collect();
    let ids = if ids.is_empty() {
        library.stock_ids()
    } else {
        ids
    };

    for id in ids {
        match Emulsion::load(&library, &id) {
            Err(error) => println!("{id}: {error}"),
            Ok(emulsion) => {
                let curve = &emulsion.curves[1];
                println!(
                    "{id}: gray {:?}, amounts at ends {:.3?} .. {:.3?}, x {:.2} .. {:.2}",
                    emulsion.gray_log_exposure,
                    emulsion.develop([curve.lo(); 3]),
                    emulsion.develop([curve.hi(); 3]),
                    curve.lo(),
                    curve.hi(),
                );
                let stock = Stock::load(&library, &id).unwrap();
                if let Ok(Some(grain)) = grain_of(&library, &stock, &emulsion) {
                    println!(
                        "    grain: visual rms ×1000 at 0.5 / 1.0 / 1.5: \
                         {:.2} / {:.2} / {:.2}",
                        1e3 * grain.visual(0.5),
                        1e3 * grain.visual(1.0),
                        1e3 * grain.visual(1.5),
                    );
                }
                if let Some(gray) = emulsion.gray_log_exposure {
                    let amounts = emulsion.develop([gray; 3]);
                    println!(
                        "    gray: amounts {:.3?}, status {:.3?}, gamma {:.3?}",
                        amounts,
                        emulsion.status_density(amounts),
                        emulsion.gamma(gray),
                    );
                }
            }
        }
    }
}
