//! Fit the sharpness model to every stock's MTF: `cargo run --example mtf`.

use emulsion_core::Library;
use emulsion_core::stock::Stock;
use emulsion_core::structure::fit_sharpness;

fn main() {
    let library = Library::Embedded;

    for id in library.stock_ids() {
        let Ok(stock) = Stock::load(&library, &id) else {
            continue;
        };
        let Some(mtf) = &stock.mtf else {
            println!("{id}: no MTF");
            continue;
        };

        let fit = fit_sharpness(mtf, stock.meta.mtf.square_wave());
        println!("{id}: rms {:.4} log10", fit.rms_log);
        for (name, s) in ["r", "g", "b"].iter().zip(fit.records) {
            println!(
                "  {name}: core {:.2} × {:.1} µm, tail {:.1} µm, \
                 inhibition {:.3} over {:.1} µm",
                s.core_weight,
                s.core_um,
                s.tail_um,
                s.inhibition,
                s.diffusion_um
            );
        }
    }
}
