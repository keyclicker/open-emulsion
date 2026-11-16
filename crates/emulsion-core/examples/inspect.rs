//! Print the derived model of a stock: `cargo run --example inspect -- <id>`.

use emulsion_core::Library;
use emulsion_core::emulsion::Emulsion;

fn main() {
    let library = Library::Embedded;
    let ids: Vec<String> = std::env::args().skip(1).collect();
    let ids = if ids.is_empty() { library.stock_ids() } else { ids };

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
