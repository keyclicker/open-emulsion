//! Run the numerical experiments behind `docs/papers`:
//! `cargo run -p emulsion-core --example experiments [-- <dir>]`.
//!
//! Every experiment is one function that writes plain CSV tables into
//! `<dir>` (default `.scratch/experiments/` in the repository;
//! `OE_SCRATCH` moves `.scratch`, as for the Python tools).
//! `tools/figures/plot.py` draws them.
//!
//! Nothing here tunes the model. The numbers are what the tree
//! computes, next to the published figures they are checked against.
//! Where an experiment needs something the core keeps private, the
//! few lines are repeated here and say so.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use emulsion_core::chart::colorchecker;
use emulsion_core::colorimetry::{
    Illuminant, Observer, RgbSpace, adaptation, chromaticity,
};
use emulsion_core::densitometry::Densitometer;
use emulsion_core::emulsion::Emulsion;
use emulsion_core::image::{Image, Pixel};
use emulsion_core::math::{Vec3, bisect, least_squares, mul_vec, solve};
use emulsion_core::plan::{
    View, grain_of, printer_light, scanner, sharpness_of,
};
use emulsion_core::spectrum::{BANDS, LAMBDA_STEP, wavelength};
use emulsion_core::stock::{Kind, Stock};
use emulsion_core::structure::{
    APERTURE_UM, Grain, Halation, Lens, Sharpness, fit_sharpness,
};
use emulsion_core::upsample::{self, Upsampler};
use emulsion_core::{Curve, Edge, Library, Plan, Recipe, Spectrum, render};

/// Names of the three records, in engine order.
const RECORDS: [&str; 3] = ["r", "g", "b"];

/// The print film cine negatives are checked on.
const PRINT_FILM: &str = "kodak_vision_2383";

/// One stop, in log10 exposure.
const STOP: f64 = std::f64::consts::LOG10_2;

fn main() {
    let out = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(default_dir);
    std::fs::create_dir_all(&out).expect("output directory");

    let bench = Bench::new(out);

    let experiments: &[(&str, fn(&Bench))] = &[
        ("A   stock data overview", stock_overview),
        ("B   unmixing", unmixing),
        ("C   spectral upsampling error", upsampling),
        ("D   MTF fits", mtf_fits),
        ("E1  print films: the LAD neutral", print_neutrals),
        ("E3  printing gamma", printing_gammas),
        ("E4  Status M → APD", status_m_to_apd),
        ("E5  densities of a gray card", gray_densities),
        ("E6  Kodak gray card red density", gray_cards),
        ("E7  ISO speed", iso_speeds),
        ("F   tone and colour of the looks", looks),
        ("G   scanner crosstalk", scanner_crosstalk),
        ("H1  halation", halation),
        ("H2  grain", grain),
        ("H3  edges and rendered MTF", edges_and_mtf),
    ];

    for (name, run) in experiments {
        println!("# {name}");
        run(&bench);
    }

    bench.save_skipped();
}

/// `experiments/` in the project's scratch: `$OE_SCRATCH`, or the
/// repository's git-ignored `.scratch`.
fn default_dir() -> PathBuf {
    let scratch = std::env::var("OE_SCRATCH").map(PathBuf::from);
    let scratch = scratch.unwrap_or_else(|_| {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.scratch")
    });

    scratch.join("experiments")
}

// ---------------------------------------------------------------------
// Bench: what every experiment needs
// ---------------------------------------------------------------------

/// The library, the observer and the output directory.
struct Bench {
    library: Library,
    observer: Observer,
    /// Linear sRGB: the scene space of every render here.
    srgb: RgbSpace,
    /// Where the CSV tables go.
    out: PathBuf,
    /// What could not be loaded or resolved, and why.
    skipped: RefCell<BTreeMap<String, String>>,
}

impl Bench {
    /// A bench over the embedded data, writing to `out`.
    fn new(out: PathBuf) -> Self {
        let library = Library::Embedded;

        Self {
            observer: Observer::cie_1931(&library).expect("observer"),
            srgb: RgbSpace::parse("linear-srgb").expect("sRGB"),
            library,
            out,
            skipped: RefCell::default(),
        }
    }

    /// Note that `what` was left out of the experiments.
    fn skip(&self, what: &str, why: &str) {
        self.skipped
            .borrow_mut()
            .insert(what.to_owned(), why.to_owned());
    }

    /// A stock as published and as modelled, or `None` (and a note)
    /// if it does not load.
    fn stock(&self, id: &str) -> Option<(Stock, Emulsion)> {
        let loaded = Stock::load(&self.library, id).and_then(|stock| {
            let emulsion = Emulsion::build(&self.library, &stock)?;
            Ok((stock, emulsion))
        });

        match loaded {
            Ok(pair) => Some(pair),
            Err(error) => {
                self.skip(id, &error.to_string());
                None
            }
        }
    }

    /// Every stock of `kind` that loads.
    fn stocks(&self, kind: Kind) -> Vec<(Stock, Emulsion)> {
        self.library
            .stock_ids()
            .iter()
            .filter_map(|id| self.stock(id))
            .filter(|(stock, _)| stock.meta.kind == kind)
            .collect()
    }

    /// Resolve `recipe` for a `width × height` linear-sRGB image shown
    /// in `output`, or `None` (and a note) if it does not resolve.
    fn plan(
        &self,
        recipe: &Recipe,
        output: &RgbSpace,
        width: usize,
        height: usize,
    ) -> Option<Plan> {
        let plan =
            Plan::new(&self.library, recipe, &self.srgb, output, width, height);

        match plan {
            Ok(plan) => Some(plan),
            Err(error) => {
                self.skip(&recipe.name, &error.to_string());
                None
            }
        }
    }

    /// Start the table `name` with these columns.
    fn csv(&self, name: &str, header: &[&str]) -> Csv {
        Csv {
            path: self.out.join(name),
            text: header.join(",") + "\n",
            columns: header.len(),
            rows: 0,
        }
    }

    /// Luminance of a linear-sRGB pixel.
    fn luminance(&self, rgb: Pixel) -> f64 {
        mul_vec(&self.srgb.to_xyz, wide(rgb))[1]
    }

    /// Write the list of everything skipped and print it.
    fn save_skipped(&self) {
        let mut csv = self.csv("skipped.csv", &["what", "why"]);
        for (what, why) in self.skipped.borrow().iter() {
            println!("skipped {what}: {why}");
            row!(csv, what, why.replace(',', ";"));
        }
        csv.save();
    }
}

// ---------------------------------------------------------------------
// CSV output
// ---------------------------------------------------------------------

/// One cell of a CSV row.
enum Cell {
    Text(String),
    Number(f64),
}

impl Cell {
    /// The cell as written: numbers to six decimals, tiny ones in
    /// scientific notation, non-finite ones empty.
    fn text(&self) -> String {
        match self {
            Self::Text(text) => text.clone(),
            Self::Number(v) if !v.is_finite() => String::new(),
            Self::Number(v) if *v == 0.0 => "0".into(),
            Self::Number(v) if v.abs() < 1e-3 => format!("{v:.5e}"),
            Self::Number(v) => format!("{v:.6}"),
        }
    }
}

impl From<&str> for Cell {
    fn from(text: &str) -> Self {
        Self::Text(text.to_owned())
    }
}

impl From<&String> for Cell {
    fn from(text: &String) -> Self {
        Self::Text(text.clone())
    }
}

impl From<String> for Cell {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

impl From<f64> for Cell {
    fn from(v: f64) -> Self {
        Self::Number(v)
    }
}

impl From<f32> for Cell {
    fn from(v: f32) -> Self {
        Self::Number(v as f64)
    }
}

impl From<usize> for Cell {
    fn from(v: usize) -> Self {
        Self::Text(v.to_string())
    }
}

impl From<i32> for Cell {
    fn from(v: i32) -> Self {
        Self::Text(v.to_string())
    }
}

impl From<Option<f64>> for Cell {
    fn from(v: Option<f64>) -> Self {
        Self::Number(v.unwrap_or(f64::NAN))
    }
}

/// Append a row of cells of mixed types to a [`Csv`].
macro_rules! row {
    ($csv:expr, $($cell:expr),+ $(,)?) => {
        $csv.row(&[$(Cell::from($cell)),+])
    };
}
use row;

/// A CSV table being written.
struct Csv {
    path: PathBuf,
    text: String,
    columns: usize,
    rows: usize,
}

impl Csv {
    /// Append one row. Cells must match the header and hold no comma.
    fn row(&mut self, cells: &[Cell]) {
        assert_eq!(cells.len(), self.columns, "{}", self.path.display());

        let cells: Vec<String> = cells.iter().map(Cell::text).collect();
        assert!(cells.iter().all(|cell| !cell.contains(',')));

        self.text.push_str(&cells.join(","));
        self.text.push('\n');
        self.rows += 1;
    }

    /// Write the table to disk.
    fn save(self) {
        std::fs::write(&self.path, &self.text).expect("writable output");

        let name = self.path.file_name().unwrap().to_string_lossy();
        println!("    {name}: {} rows", self.rows);
    }
}

// ---------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------

/// A pixel in `f64`.
fn wide(pixel: Pixel) -> Vec3 {
    pixel.map(f64::from)
}

/// Mean, root mean square and largest magnitude of a sample.
struct Stats {
    mean: f64,
    rms: f64,
    max_abs: f64,
    /// Index of the value of largest magnitude.
    worst: usize,
}

/// [`Stats`] of `values`.
fn stats(values: &[f64]) -> Stats {
    let n = values.len() as f64;
    let worst = (0..values.len())
        .max_by(|&a, &b| values[a].abs().total_cmp(&values[b].abs()))
        .unwrap_or(0);

    Stats {
        mean: values.iter().sum::<f64>() / n,
        rms: (values.iter().map(|v| v * v).sum::<f64>() / n).sqrt(),
        max_abs: values.get(worst).map_or(f64::NAN, |v| v.abs()),
        worst,
    }
}

/// Standard deviation of a sample.
fn deviation(values: &[f64]) -> f64 {
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    let variance = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>()
        / values.len() as f64;

    variance.sqrt()
}

/// A recipe with grain, halation and scatter off, in the film and in
/// the print: tone and colour only, as flat fields see it.
fn without_structure(mut recipe: Recipe) -> Recipe {
    recipe.film.grain = 0.0;
    recipe.film.halation = 0.0;
    recipe.film.scatter = 0.0;
    recipe.print.grain = 0.0;
    recipe.print.scatter = 0.0;
    recipe
}

/// Render a flat field of `colour` and return one pixel of it.
fn render_flat(plan: &Plan, colour: Pixel) -> Pixel {
    render::render(plan, &Image::new(4, 4, colour)).pixels[5]
}

/// The `film.format` that makes one pixel of a `pixels`-wide image
/// cover `pixel_um` of film: a bare frame width in mm.
fn format_for(pixels: usize, pixel_um: f64) -> String {
    (pixels as f64 * pixel_um / 1000.0).to_string()
}

/// CIE 1976 L*a*b* of `xyz` relative to `white`.
fn lab(xyz: Vec3, white: Vec3) -> Vec3 {
    const EPSILON: f64 = 216.0 / 24389.0;
    const KAPPA: f64 = 24389.0 / 27.0;

    let f = |t: f64| match t > EPSILON {
        true => t.cbrt(),
        false => (KAPPA * t + 16.0) / 116.0,
    };
    let [fx, fy, fz] = std::array::from_fn(|i| f(xyz[i] / white[i]));

    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

/// CIE Lab chroma `C*ab`.
fn chroma(lab: Vec3) -> f64 {
    lab[1].hypot(lab[2])
}

/// CIE Lab hue angle in degrees, 0–360.
fn hue(lab: Vec3) -> f64 {
    lab[2].atan2(lab[1]).to_degrees().rem_euclid(360.0)
}

/// The exposure at which `curve` first rises `rise` above its
/// minimum, walking up from its low end.
fn first_crossing(curve: &Curve, rise: f64) -> Option<f64> {
    const STEP: f64 = 0.001;

    let level = curve.min() + rise;
    let above = |x: f64| curve.eval(x, Edge::Hold) - level;

    let steps = ((curve.hi() - curve.lo()) / STEP) as usize;
    (1..=steps)
        .map(|step| curve.lo() + STEP * step as f64)
        .find(|&x| above(x) >= 0.0)
        .map(|x| bisect(x - STEP, x, above))
}

/// The log exposure at which a monotone amount curve reaches `amount`.
fn exposure_of(curve: &Curve, amount: f64) -> f64 {
    bisect(curve.lo(), curve.hi(), |x| {
        curve.eval(x, Edge::Hold) - amount
    })
}

// ---------------------------------------------------------------------
// A. Stock data overview
// ---------------------------------------------------------------------

/// Stocks drawn in full: two masked negatives with their own dyes or
/// a donor's, a Fuji negative, a print film and a paper.
const OVERVIEW: [&str; 5] = [
    "kodak_vision3_250d_5207",
    "kodak_portra_400",
    "fuji_pro_400h",
    "kodak_vision_2383",
    "kodak_endura_premier",
];

/// The model of each stock as the engine holds it, next to what the
/// datasheet plots.
///
/// - `a_stocks.csv`: every stock that loads, with where each part of
///   its model comes from, and the D-min read two ways: the minima of
///   the characteristic curves against the D-min spectrum through the
///   stock's densitometer.
/// - `a_sensitivity.csv`, `a_dyes.csv`, `a_curves.csv`: spectra and
///   curves of the [`OVERVIEW`] stocks.
fn stock_overview(bench: &Bench) {
    let mut stocks = bench.csv(
        "a_stocks.csv",
        &[
            "stock",
            "kind",
            "process",
            "speed",
            "densitometry",
            "gray_log_exposure",
            "dyes",
            "mtf",
            "grain",
            "curve_min_r",
            "curve_min_g",
            "curve_min_b",
            "dmin_spectrum_r",
            "dmin_spectrum_g",
            "dmin_spectrum_b",
            "roundtrip_max",
        ],
    );

    for id in bench.library.stock_ids() {
        let Some((stock, film)) = bench.stock(&id) else {
            continue;
        };
        let meta = &stock.meta;
        let model = &stock.model;

        // Where each part of the model comes from
        let source = |own: bool, donor: &Option<String>| match (own, donor) {
            (true, _) => "published".to_owned(),
            (false, Some(donor)) => format!("donor {donor}"),
            (false, None) => "none".to_owned(),
        };
        let grain = match (&stock.granularity, meta.granularity.rms) {
            (Some(_), _) => "published curves".to_owned(),
            (None, _) if model.grain_donor.is_some() => {
                source(false, &model.grain_donor)
            }
            (None, Some(_)) => "published rms".to_owned(),
            (None, None) => "none".to_owned(),
        };

        // The published curves, read back through the model
        let lo = stock.curves.iter().map(Curve::lo).fold(f64::MIN, f64::max);
        let hi = stock.curves.iter().map(Curve::hi).fold(f64::MAX, f64::min);
        let base = film.status_density([0.0; 3]);
        let roundtrip = (0..=200)
            .map(|step| lo + (hi - lo) * step as f64 / 200.0)
            .flat_map(|x| {
                let read = film.status_density(film.develop([x; 3]));
                let published: Vec3 = std::array::from_fn(|k| {
                    stock.curves[k].eval(x, Edge::Hold) - stock.curves[k].min()
                });

                (0..3).map(move |k| read[k] - base[k] - published[k])
            })
            .fold(0.0, |worst: f64, error| worst.max(error.abs()));

        let floor = stock.curves.each_ref().map(Curve::min);
        row!(
            stocks,
            &id,
            format!("{:?}", meta.kind),
            meta.process.as_deref().unwrap_or(""),
            meta.speed,
            meta.curves.densitometry.as_deref().unwrap_or("default"),
            film.gray_log_exposure,
            source(stock.dyes.is_some(), &model.dye_donor),
            source(stock.mtf.is_some(), &model.mtf_donor),
            grain,
            floor[0],
            floor[1],
            floor[2],
            stock.dmin.as_ref().map(|_| base[0]),
            stock.dmin.as_ref().map(|_| base[1]),
            stock.dmin.as_ref().map(|_| base[2]),
            roundtrip,
        );
    }
    stocks.save();

    // ----------------------------------------------------------------
    // Spectra and curves of the overview stocks
    // ----------------------------------------------------------------

    let mut sensitivity = bench.csv(
        "a_sensitivity.csv",
        &["stock", "wavelength_nm", "r", "g", "b", "reference_light"],
    );
    let mut dyes = bench.csv(
        "a_dyes.csv",
        &[
            "stock",
            "wavelength_nm",
            "cyan",
            "magenta",
            "yellow",
            "dmin",
            "midscale",
        ],
    );
    let mut curves = bench.csv(
        "a_curves.csv",
        &["stock", "series", "record", "log_exposure", "value"],
    );

    for id in OVERVIEW {
        let Some((stock, film)) = bench.stock(id) else {
            continue;
        };

        for i in 0..BANDS {
            let nm = wavelength(i);

            // The midscale neutral only where the datasheet plots it
            let midscale = stock
                .midscale
                .as_ref()
                .filter(|curve| (curve.lo()..=curve.hi()).contains(&nm))
                .map(|curve| curve.eval(nm, Edge::Hold));

            row!(
                sensitivity,
                id,
                nm,
                film.sensitivity[0][i],
                film.sensitivity[1][i],
                film.sensitivity[2][i],
                film.reference_light[i],
            );
            row!(
                dyes,
                id,
                nm,
                film.dyes[0][i],
                film.dyes[1][i],
                film.dyes[2][i],
                film.dmin[i],
                midscale,
            );
        }

        for k in 0..3 {
            let published = &stock.curves[k];
            for (x, y) in published.x.iter().zip(&published.y) {
                row!(curves, id, "published", RECORDS[k], *x, *y);
            }

            let amounts = &film.curves[k];
            for (x, y) in amounts.x.iter().zip(&amounts.y) {
                row!(curves, id, "amount", RECORDS[k], *x, *y);
            }
        }
    }

    sensitivity.save();
    dyes.save();
    curves.save();
}

// ---------------------------------------------------------------------
// B. Unmixing
// ---------------------------------------------------------------------

/// Least-squares amounts of three dye spectra explaining `target` on
/// the bands of `[lo, hi]` nm, and the residual there.
struct DyeFit {
    /// Amount of each dye.
    amounts: Vec3,
    /// `target − Σ amounts·dyes`, zero outside `[lo, hi]`.
    residual: Spectrum,
    /// rms of the residual and of the target over the fitted bands.
    rms: f64,
    target_rms: f64,
    /// Largest residual magnitude.
    max_abs: f64,
}

/// Fit `target ≈ Σ aᵢ·dyesᵢ` on `[lo, hi]` nm.
fn fit_dyes(
    dyes: &[Spectrum; 3],
    target: &Spectrum,
    lo: f64,
    hi: f64,
) -> DyeFit {
    let bands: Vec<usize> = (0..BANDS)
        .filter(|&i| (lo..=hi).contains(&wavelength(i)))
        .collect();

    let rows: Vec<Vec<f64>> = bands
        .iter()
        .map(|&i| dyes.iter().map(|dye| dye[i]).collect())
        .collect();
    let rhs: Vec<f64> = bands.iter().map(|&i| target[i]).collect();

    let fit = least_squares(&rows, &rhs).expect("dyes are independent");
    let amounts = [fit[0], fit[1], fit[2]];

    let mut residual = Spectrum::ZERO;
    for &i in &bands {
        let fitted: f64 = (0..3).map(|j| amounts[j] * dyes[j][i]).sum();
        residual[i] = target[i] - fitted;
    }
    let left: Vec<f64> = bands.iter().map(|&i| residual[i]).collect();

    DyeFit {
        amounts,
        residual,
        rms: stats(&left).rms,
        target_rms: stats(&rhs).rms,
        max_abs: stats(&left).max_abs,
    }
}

/// Are the published dye curves net of mask loss, and how far do
/// borrowed dyes have to bend?
///
/// - `b_unmixing.csv`: for every stock that plots its own dyes, a
///   D-min and a midscale neutral: the least-squares amounts in
///   `midscale − dmin ≈ Σ aᵢ·dyeᵢ` on the published spectra (in the
///   datasheet's peak-normalized units), the residual, and for
///   comparison the amounts the characteristic curves develop at the
///   gray exposure, converted to the same units.
/// - `b_donor_fits.csv`: for every stock whose dyes are a donor's:
///   the scale factors of the donor's dyes and the residual that the
///   engine then spreads over the dyes. This repeats the first half
///   of the private `emulsion::fit_to_midscale`.
/// - `b_spectra.csv`: the spectra of both fits, for the figure.
fn unmixing(bench: &Bench) {
    let mut own = bench.csv(
        "b_unmixing.csv",
        &[
            "stock",
            "lo_nm",
            "hi_nm",
            "cyan",
            "magenta",
            "yellow",
            "rms",
            "max_abs",
            "target_rms",
            "curves_cyan",
            "curves_magenta",
            "curves_yellow",
        ],
    );
    let mut borrowed = bench.csv(
        "b_donor_fits.csv",
        &[
            "stock",
            "donor",
            "lo_nm",
            "hi_nm",
            "scale_cyan",
            "scale_magenta",
            "scale_yellow",
            "rms",
            "max_abs",
            "target_rms",
        ],
    );
    let mut spectra = bench.csv(
        "b_spectra.csv",
        &[
            "stock",
            "wavelength_nm",
            "cyan",
            "magenta",
            "yellow",
            "dmin",
            "midscale",
            "fitted",
            "residual",
        ],
    );

    for (stock, film) in bench.stocks(Kind::Negative) {
        let id = &stock.meta.id;
        let (Some(dmin), Some(midscale)) = (&stock.dmin, &stock.midscale)
        else {
            continue;
        };

        // The published shapes: the stock's own or its donor's
        let donor = match (&stock.dyes, &stock.model.dye_donor) {
            (Some(_), _) => None,
            (None, Some(donor)) => match Stock::load(&bench.library, donor) {
                Ok(donor) => Some(donor),
                Err(_) => continue,
            },
            (None, None) => continue,
        };
        let Some(curves) = donor.as_ref().map_or(&stock.dyes, |d| &d.dyes)
        else {
            continue;
        };
        let shapes = curves.each_ref().map(|c| c.spectrum(Edge::Hold));

        // Fit where everything involved is plotted
        let plotted: Vec<&Curve> = match donor {
            Some(_) => vec![midscale],
            None => curves.iter().chain([dmin, midscale]).collect(),
        };
        let lo = plotted.iter().map(|c| c.lo()).fold(f64::MIN, f64::max);
        let hi = plotted.iter().map(|c| c.hi()).fold(f64::MAX, f64::min);

        let base = dmin.spectrum(Edge::Hold);
        let target = midscale.spectrum(Edge::Hold) - base;
        let fit = fit_dyes(&shapes, &target, lo, hi);
        let [c, m, y] = fit.amounts;

        match &donor {
            Some(donor) => row!(
                borrowed,
                id,
                &donor.meta.id,
                lo,
                hi,
                c,
                m,
                y,
                fit.rms,
                fit.max_abs,
                fit.target_rms,
            ),
            None => {
                // One engine unit of a dye reads 1.0 in its own
                // channel; the datasheet's unit is the plotted peak
                let (_, jacobian) = film
                    .densitometer
                    .density_and_jacobian(&base, &shapes, [0.0; 3]);
                let developed = film.gray_log_exposure.map(|gray| {
                    let amounts = film.develop([gray; 3]);
                    std::array::from_fn(|j| amounts[j] / jacobian[j][j])
                });
                let [dc, dm, dy] = developed.unwrap_or([f64::NAN; 3]);

                row!(
                    own,
                    id,
                    lo,
                    hi,
                    c,
                    m,
                    y,
                    fit.rms,
                    fit.max_abs,
                    fit.target_rms,
                    dc,
                    dm,
                    dy,
                );
            }
        }

        for i in 0..BANDS {
            let nm = wavelength(i);
            let inside = (lo..=hi).contains(&nm);
            let fitted = base[i] + target[i] - fit.residual[i];

            row!(
                spectra,
                id,
                nm,
                c * shapes[0][i],
                m * shapes[1][i],
                y * shapes[2][i],
                base[i],
                inside.then_some(midscale.eval(nm, Edge::Hold)),
                inside.then_some(fitted),
                inside.then_some(fit.residual[i]),
            );
        }
    }

    own.save();
    borrowed.save();
    spectra.save();
}

// ---------------------------------------------------------------------
// C. Spectral upsampling error
// ---------------------------------------------------------------------

/// Films the upsampling error is measured on: tungsten and daylight
/// cine negatives and two still films.
const UPSAMPLING_FILMS: [&str; 4] = [
    "kodak_vision3_500t_5219",
    "kodak_vision3_250d_5207",
    "kodak_portra_400",
    "fuji_pro_400h",
];

/// Brightnesses swept: luminance of the upsampled reflectance as a
/// share of the optimal colour's. The engine's is
/// [`upsample::BRIGHTNESS`].
const BRIGHTNESSES: [f64; 9] = [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9];

/// A measured reflectance and its name.
struct Patch {
    target: String,
    name: String,
    reflectance: Spectrum,
}

/// Every patch of every `reference/target_*.csv`.
fn reflectance_patches(bench: &Bench) -> Vec<Patch> {
    let files = bench.library.list("reference");
    let targets = files.iter().filter(|file| file.starts_with("target_"));

    let mut patches = Vec::new();
    for target in targets {
        let Ok(table) = bench.library.reference(&format!("{target}.csv"))
        else {
            continue;
        };

        for name in table.names().iter().skip(1) {
            if let Ok(curve) = table.curve(name) {
                patches.push(Patch {
                    target: target.clone(),
                    name: name.clone(),
                    reflectance: curve.spectrum(Edge::Hold),
                });
            }
        }
    }

    patches
}

/// Newton's method on three equations with a central-difference
/// Jacobian and backtracking. `None` if it stalls.
///
/// The iteration of the private `upsample::Solver::solve`, step for
/// step.
fn newton(start: Vec3, f: impl Fn(Vec3) -> Vec3) -> Option<Vec3> {
    const TOLERANCE: f64 = 1e-9;

    let norm = |r: Vec3| r.iter().map(|v| v.abs()).fold(0.0, f64::max);

    let mut c = start;
    let mut r = f(c);

    for _ in 0..60 {
        if norm(r) < TOLERANCE {
            return Some(c);
        }

        let columns: [Vec3; 3] = std::array::from_fn(|j| {
            let h = 1e-5 * c[j].abs().max(1.0);
            let (mut plus, mut minus) = (c, c);
            plus[j] += h;
            minus[j] -= h;

            let (rp, rm) = (f(plus), f(minus));
            std::array::from_fn(|i| (rp[i] - rm[i]) / (2.0 * h))
        });
        let jacobian = (0..3)
            .map(|i| (0..3).map(|j| columns[j][i]).collect())
            .collect();
        let step = solve(jacobian, r.iter().map(|v| -v).collect())?;

        // Halve the step until the residual shrinks
        let trial = (0..12).find_map(|halving| {
            let fraction = 0.5f64.powi(halving);
            let trial: Vec3 =
                std::array::from_fn(|i| c[i] + fraction * step[i]);

            (norm(f(trial)) < norm(r)).then_some(trial)
        })?;

        c = trial;
        r = f(c);
    }

    (norm(r) < TOLERANCE).then_some(c)
}

/// The engine's upsampling grid, opened up: its cells as spectra, and
/// the same construction at other brightnesses.
///
/// The engine solves its grid at [`upsample::BRIGHTNESS`] only and
/// keeps the optimal colours it is built on private. A cell's own
/// luminance gives them back: it is that share of its optimal
/// colour's.
struct Stand {
    upsampler: Upsampler,
    /// Colour-matching functions scaled so equal energy has Y = 1.
    cmf: [Spectrum; 3],
    /// Luminance of every cell's reflectance, as a one-column table
    /// for [`upsample::lookup`].
    luminance: Vec<[f64; 1]>,
}

impl Stand {
    /// Solve the engine's grid and measure its cells.
    fn new(observer: &Observer) -> Self {
        let upsampler = Upsampler::new(observer);
        let cmf = observer.cmf.map(|c| c * (1.0 / observer.cmf[1].integral()));

        let luminance = (0..upsample::GRID * upsample::GRID)
            .map(|index| {
                let (ix, iy) = (index % upsample::GRID, index / upsample::GRID);
                let rho = upsample::reflectance(upsampler.coefficients(ix, iy));

                [cmf[1].dot(&rho)]
            })
            .collect();

        Self {
            upsampler,
            cmf,
            luminance,
        }
    }

    /// Tristimulus of a reflectance under equal-energy light.
    fn xyz(&self, rho: &Spectrum) -> Vec3 {
        self.cmf.each_ref().map(|m| m.dot(rho))
    }

    /// The grid cell nearest to chromaticity `xy`.
    fn nearest(xy: [f64; 2]) -> (usize, usize) {
        let last = (upsample::GRID - 1) as f64;
        let index =
            |v: f64, max: f64| (v / max * last).round().clamp(0.0, last);

        (
            index(xy[0], upsample::X_MAX) as usize,
            index(xy[1], upsample::Y_MAX) as usize,
        )
    }

    /// The reflectance of the cell nearest to the chromaticity of
    /// `xyz`, scaled to its luminance: the spectrum the engine exposes
    /// the film with, up to the grid's interpolation.
    fn cell(&self, xyz: Vec3) -> Spectrum {
        let (ix, iy) = Self::nearest(chromaticity(xyz));
        let rho = upsample::reflectance(self.upsampler.coefficients(ix, iy));

        rho * (xyz[1] / self.xyz(&rho)[1])
    }

    /// The smooth reflectance with the chromaticity of `xyz` whose
    /// luminance is `brightness` of its optimal colour's, scaled to
    /// the luminance of `xyz`. `None` if Newton does not get there.
    ///
    /// Solved at the exact chromaticity, not on the grid: Newton
    /// starts from the nearest cell and walks the brightness from the
    /// engine's to the one asked for.
    fn at_brightness(&self, xyz: Vec3, brightness: f64) -> Option<Spectrum> {
        const STEP: f64 = 0.02;

        let xy = chromaticity(xyz);
        let limit =
            upsample::lookup(&self.luminance, xy)[0] / upsample::BRIGHTNESS;
        let unit = xyz.map(|v| v / xyz[1]);

        let (ix, iy) = Self::nearest(xy);
        let mut c = self.upsampler.coefficients(ix, iy);

        let span = brightness - upsample::BRIGHTNESS;
        let steps = (span.abs() / STEP).ceil() as usize;
        for step in 0..=steps {
            let t = match steps {
                0 => 0.0,
                _ => step as f64 / steps as f64,
            };
            let target =
                unit.map(|v| v * (upsample::BRIGHTNESS + t * span) * limit);

            c = newton(c, |c| {
                let seen = self.xyz(&upsample::reflectance(c));
                std::array::from_fn(|i| (seen[i] - target[i]) / target[1])
            })?;
        }

        let rho = upsample::reflectance(c);
        Some(rho * (xyz[1] / self.xyz(&rho)[1]))
    }
}

/// What a grid cell's reflectance looks like.
struct CellShape {
    /// Wavelength of its largest value, nm.
    peak_nm: f64,
    /// Its largest value from 400 to 700 nm.
    visible_peak: f64,
    /// Share of its luminance carried by the first and last band
    /// (360 and 780 nm), where the eye is all but blind.
    end_share: f64,
    /// Distance of its chromaticity from the cell's own: zero for a
    /// solved cell, more for one filled in from towards white.
    miss: f64,
}

impl CellShape {
    /// Describe cell `(ix, iy)` of the engine's grid.
    fn of(stand: &Stand, ix: usize, iy: usize) -> Self {
        use upsample::{GRID, X_MAX, Y_MAX};

        let rho = upsample::reflectance(stand.upsampler.coefficients(ix, iy));
        let peak = (0..BANDS).max_by(|&a, &b| rho[a].total_cmp(&rho[b]));
        let visible = (0..BANDS)
            .filter(|&i| (400.0..=700.0).contains(&wavelength(i)))
            .map(|i| rho[i]);

        let weights = stand.cmf[1];
        let ends = weights[0] * rho[0] + weights[BANDS - 1] * rho[BANDS - 1];

        let last = (GRID - 1) as f64;
        let [x, y] = chromaticity(stand.xyz(&rho));
        let miss =
            (x - X_MAX * ix as f64 / last).hypot(y - Y_MAX * iy as f64 / last);

        Self {
            peak_nm: wavelength(peak.unwrap_or(0)),
            visible_peak: visible.fold(0.0, f64::max),
            end_share: ends * LAMBDA_STEP / weights.dot(&rho),
            miss,
        }
    }

    /// Whether the cell has a spectrum of its own chromaticity.
    fn solved(&self) -> bool {
        self.miss < 1e-6
    }
}

/// Whether `point` lies inside the polygon (even-odd rule).
fn inside(polygon: &[[f64; 2]], point: [f64; 2]) -> bool {
    let mut odd = false;

    for (i, a) in polygon.iter().enumerate() {
        let b = polygon[(i + 1) % polygon.len()];

        // Edges that cross the horizontal ray to the right of `point`
        if (a[1] > point[1]) != (b[1] > point[1]) {
            let x = a[0] + (point[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
            odd ^= x > point[0];
        }
    }

    odd
}

/// What the film records of measured surface colours, against what
/// it records of their upsampled stand-ins.
///
/// The truth is `∫ ρ·L·s_k` with the measured reflectance `ρ` under
/// the film's reference light `L`. Three ways to the same patch:
///
/// - `metamer`: the patch's tristimulus under equal-energy light,
///   through the engine's chromaticity grid. Upsampling error alone.
/// - `srgb`: the patch as a linear-sRGB pixel lit by D65, through
///   [`render::expose`]: the pipeline as it runs, with the Bradford
///   adaptation from D65 to equal energy on top.
/// - `rgb`: no spectra at all, the linear-sRGB values taken as the
///   three exposures. The baseline upsampling has to beat.
///
/// Writes:
///
/// - `c_patches.csv`, `c_summary.csv`: log10 exposure error of every
///   patch, and its statistics per film, path and record.
/// - `c_brightness.csv`: the same statistics with the brightness
///   swept ([`Stand::at_brightness`]). The row at the engine's
///   brightness repeats the `metamer` path at exact chromaticities:
///   the two differ by the grid's interpolation.
/// - `c_cells.csv`, `c_spectra.csv`: the grid cell each patch falls
///   in ([`CellShape`]) and its reflectance scaled to the patch's
///   luminance, next to the measured one.
/// - `c_grid.csv`: [`CellShape`] of every second cell of the grid;
///   `c_locus.csv`: the spectral locus, to draw it on.
/// - `c_coverage.csv`: how much of each gamut the grid solves, and
///   how far the worst unsolved cell's spectrum is from its place.
fn upsampling(bench: &Bench) {
    let observer = &bench.observer;
    let patches = reflectance_patches(bench);
    let stand = Stand::new(observer);

    let d65 = Illuminant::parse("d65")
        .spectrum(&bench.library)
        .expect("D65");

    let films: Vec<(&str, Emulsion, Plan)> = UPSAMPLING_FILMS
        .iter()
        .filter_map(|&id| {
            let (_, film) = bench.stock(id)?;
            let recipe = without_structure(Recipe::new(id, PRINT_FILM));
            let plan = bench.plan(&recipe, &bench.srgb, 16, 16)?;

            Some((id, film, plan))
        })
        .collect();

    // ----------------------------------------------------------------
    // The engine's grid, three ways
    // ----------------------------------------------------------------

    let mut per_patch = bench.csv(
        "c_patches.csv",
        &[
            "film", "path", "target", "patch", "true_r", "true_g", "true_b",
            "error_r", "error_g", "error_b",
        ],
    );
    let mut summary = bench.csv(
        "c_summary.csv",
        &[
            "film",
            "path",
            "target",
            "record",
            "patches",
            "mean",
            "rms",
            "max_abs",
            "worst_patch",
        ],
    );

    // Statistics of one error per patch and record, per target
    let summarize =
        |csv: &mut Csv,
         keys: &[Cell],
         errors: &BTreeMap<&str, Vec<(usize, Vec3)>>| {
            for (target, errors) in errors {
                for k in 0..3 {
                    // A negative exposure has no logarithm: left out
                    let finite: Vec<(usize, f64)> = errors
                        .iter()
                        .map(|(index, error)| (*index, error[k]))
                        .filter(|(_, error)| error.is_finite())
                        .collect();
                    let values: Vec<f64> = finite.iter().map(|e| e.1).collect();
                    let s = stats(&values);

                    let mut cells: Vec<Cell> =
                        keys.iter().map(|key| Cell::Text(key.text())).collect();
                    cells.extend([
                        Cell::from(*target),
                        Cell::from(RECORDS[k]),
                        Cell::from(values.len()),
                        Cell::from(s.mean),
                        Cell::from(s.rms),
                        Cell::from(s.max_abs),
                        Cell::from(&patches[finite[s.worst].0].name),
                    ]);
                    csv.row(&cells);
                }
            }
        };

    for (id, film, plan) in &films {
        let light = film.reference_light;
        let expose = |rho: &Spectrum| film.exposure(&(*rho * light));
        let table = stand.upsampler.bake(expose);

        let mut errors: BTreeMap<&str, BTreeMap<&str, Vec<(usize, Vec3)>>> =
            BTreeMap::new();

        for (index, patch) in patches.iter().enumerate() {
            let truth = expose(&patch.reflectance);

            let xyz = stand.xyz(&patch.reflectance);
            let per_unit = upsample::lookup(&table, chromaticity(xyz));
            let metamer = per_unit.map(|v| v * xyz.iter().sum::<f64>());

            // A D65-lit linear-sRGB pixel through the pipeline
            let lit = patch.reflectance * d65;
            let pixel = mul_vec(
                &bench.srgb.from_xyz,
                observer.xyz_relative(&lit, &d65),
            )
            .map(|v| v as f32);
            let exposed = render::expose(plan, &Image::new(1, 1, pixel));

            let paths = [
                ("metamer", metamer),
                ("srgb", wide(exposed.pixels[0])),
                ("rgb", wide(pixel)),
            ];
            for (path, exposure) in paths {
                let error: Vec3 =
                    std::array::from_fn(|k| (exposure[k] / truth[k]).log10());

                row!(
                    per_patch,
                    *id,
                    path,
                    &patch.target,
                    &patch.name,
                    truth[0],
                    truth[1],
                    truth[2],
                    error[0],
                    error[1],
                    error[2],
                );
                errors
                    .entry(path)
                    .or_default()
                    .entry(patch.target.as_str())
                    .or_default()
                    .push((index, error));
            }
        }

        for (path, errors) in &errors {
            let keys = [Cell::from(*id), Cell::from(*path)];
            summarize(&mut summary, &keys, errors);
        }
    }

    per_patch.save();
    summary.save();

    // ----------------------------------------------------------------
    // The brightness, swept at exact chromaticities
    // ----------------------------------------------------------------

    let mut sweep = bench.csv(
        "c_brightness.csv",
        &[
            "film",
            "brightness",
            "target",
            "record",
            "patches",
            "mean",
            "rms",
            "max_abs",
            "worst_patch",
        ],
    );

    for brightness in BRIGHTNESSES {
        let stand_ins: Vec<Option<Spectrum>> = patches
            .iter()
            .map(|patch| {
                stand.at_brightness(stand.xyz(&patch.reflectance), brightness)
            })
            .collect();

        for (id, film, _) in &films {
            let light = film.reference_light;
            let expose = |rho: &Spectrum| film.exposure(&(*rho * light));

            let mut errors: BTreeMap<&str, Vec<(usize, Vec3)>> =
                BTreeMap::new();
            for (index, patch) in patches.iter().enumerate() {
                let Some(stand_in) = &stand_ins[index] else {
                    continue;
                };
                let (truth, seen) =
                    (expose(&patch.reflectance), expose(stand_in));

                errors.entry(&patch.target).or_default().push((
                    index,
                    std::array::from_fn(|k| (seen[k] / truth[k]).log10()),
                ));
            }

            let keys = [Cell::from(*id), Cell::from(brightness)];
            summarize(&mut sweep, &keys, &errors);
        }
    }
    sweep.save();

    // ----------------------------------------------------------------
    // The cells the patches fall in
    // ----------------------------------------------------------------

    let mut cells = bench.csv(
        "c_cells.csv",
        &[
            "target",
            "patch",
            "x",
            "y",
            "peak_nm",
            "visible_peak",
            "end_share",
            "miss",
            "scale",
        ],
    );
    let mut spectra = bench.csv(
        "c_spectra.csv",
        &["target", "patch", "wavelength_nm", "measured", "upsampled"],
    );

    for patch in &patches {
        let xyz = stand.xyz(&patch.reflectance);
        let [x, y] = chromaticity(xyz);
        let (ix, iy) = Stand::nearest([x, y]);

        let shape = CellShape::of(&stand, ix, iy);
        let scaled = stand.cell(xyz);
        let unscaled =
            upsample::reflectance(stand.upsampler.coefficients(ix, iy));

        row!(
            cells,
            &patch.target,
            &patch.name,
            x,
            y,
            shape.peak_nm,
            shape.visible_peak,
            shape.end_share,
            shape.miss,
            scaled.max() / unscaled.max(),
        );
        for i in 0..BANDS {
            row!(
                spectra,
                &patch.target,
                &patch.name,
                wavelength(i),
                patch.reflectance[i],
                scaled[i],
            );
        }
    }
    cells.save();
    spectra.save();

    // ----------------------------------------------------------------
    // The grid as a whole
    // ----------------------------------------------------------------

    let last = (upsample::GRID - 1) as f64;
    let xy_of = |ix: usize, iy: usize| {
        [
            upsample::X_MAX * ix as f64 / last,
            upsample::Y_MAX * iy as f64 / last,
        ]
    };

    let locus: Vec<[f64; 2]> = (0..BANDS)
        .map(|i| observer.cmf.each_ref().map(|m| m[i]))
        .filter(|cmf| cmf.iter().sum::<f64>() > 1e-4)
        .map(chromaticity)
        .collect();

    let mut grid = bench.csv(
        "c_grid.csv",
        &["x", "y", "peak_nm", "visible_peak", "end_share", "miss"],
    );
    let mut shapes = Vec::with_capacity(upsample::GRID * upsample::GRID);

    for iy in 0..upsample::GRID {
        for ix in 0..upsample::GRID {
            let shape = CellShape::of(&stand, ix, iy);
            if ix % 2 == 0 && iy % 2 == 0 {
                let [x, y] = xy_of(ix, iy);
                row!(
                    grid,
                    x,
                    y,
                    shape.peak_nm,
                    shape.visible_peak,
                    shape.end_share,
                    shape.miss,
                );
            }
            shapes.push((xy_of(ix, iy), shape));
        }
    }
    grid.save();

    let mut locus_csv = bench.csv("c_locus.csv", &["x", "y"]);
    for [x, y] in &locus {
        row!(locus_csv, *x, *y);
    }
    locus_csv.save();

    // Gamuts as polygons on the diagram
    let mut gamuts: Vec<(String, Vec<[f64; 2]>)> =
        vec![("spectral locus".into(), locus)];
    for name in ["rec2020", "display-p3", "srgb"] {
        let space = RgbSpace::parse(name).expect("a built-in space");
        let primaries = (0..3)
            .map(|j| chromaticity(space.to_xyz.map(|row| row[j])))
            .collect();

        gamuts.push((name.to_owned(), primaries));
    }

    let mut coverage = bench.csv(
        "c_coverage.csv",
        &[
            "gamut",
            "cells",
            "unsolved",
            "unsolved_share",
            "max_miss",
            "min_visible_peak",
            "max_end_share",
        ],
    );
    for (name, polygon) in &gamuts {
        let within: Vec<&CellShape> = shapes
            .iter()
            .filter(|(xy, _)| inside(polygon, *xy))
            .map(|(_, shape)| shape)
            .collect();
        let unsolved = within.iter().filter(|shape| !shape.solved()).count();
        let solved = || within.iter().filter(|shape| shape.solved());

        row!(
            coverage,
            name,
            within.len(),
            unsolved,
            unsolved as f64 / within.len() as f64,
            within.iter().map(|s| s.miss).fold(0.0, f64::max),
            solved().map(|s| s.visible_peak).fold(f64::MAX, f64::min),
            solved().map(|s| s.end_share).fold(0.0, f64::max),
        );
    }
    coverage.save();
}

// ---------------------------------------------------------------------
// D. MTF fits
// ---------------------------------------------------------------------

/// The sharpness model fitted to every published sharpness curve:
/// sine-wave MTF, or the square-wave CTF some sheets plot (`curve`).
///
/// - `d_mtf_fits.csv`: the fitted parameters per record, with the rms
///   error of the whole fit and of the record, in log10 response.
/// - `d_mtf_published.csv`: the published points.
/// - `d_mtf_model.csv`: the fit on a fine grid: `response` is what the
///   datasheet would plot (MTF or CTF), `total` the model's MTF, with
///   its optical (scatter) and chemical (adjacency) factors apart.
fn mtf_fits(bench: &Bench) {
    let mut fits = bench.csv(
        "d_mtf_fits.csv",
        &[
            "stock",
            "kind",
            "curve",
            "record",
            "core_weight",
            "core_um",
            "tail_um",
            "inhibition",
            "diffusion_um",
            "rms_log",
            "rms_log_record",
            "max_abs_log_record",
            "points",
            "peak_percent",
            "last_cycles_per_mm",
        ],
    );
    let mut published = bench.csv(
        "d_mtf_published.csv",
        &["stock", "record", "cycles_per_mm", "percent"],
    );
    let mut model = bench.csv(
        "d_mtf_model.csv",
        &[
            "stock",
            "record",
            "cycles_per_mm",
            "response",
            "total",
            "optical",
            "chemical",
        ],
    );

    for id in bench.library.stock_ids() {
        let Some((stock, _)) = bench.stock(&id) else {
            continue;
        };
        let Some(mtf) = &stock.mtf else {
            continue;
        };
        let square_wave = stock.meta.mtf.square_wave();
        let fit = fit_sharpness(mtf, square_wave);

        // One curve for all records is written once, as "all"
        let shared = mtf[0] == mtf[1] && mtf[1] == mtf[2];
        let records = if shared { 1 } else { 3 };

        for k in 0..records {
            let name = if shared { "all" } else { RECORDS[k] };
            let sharpness = fit.records[k];
            let optical = Sharpness {
                inhibition: 0.0,
                ..sharpness
            };

            let errors: Vec<f64> = mtf[k]
                .x
                .iter()
                .zip(&mtf[k].y)
                .map(|(&f, &percent)| {
                    let response = sharpness.response(f, square_wave);
                    response.log10() - (percent / 100.0).log10()
                })
                .collect();
            let s = stats(&errors);

            row!(
                fits,
                &id,
                format!("{:?}", stock.meta.kind),
                if square_wave { "ctf" } else { "mtf" },
                name,
                sharpness.core_weight,
                sharpness.core_um,
                sharpness.tail_um,
                sharpness.inhibition,
                sharpness.diffusion_um,
                fit.rms_log,
                s.rms,
                s.max_abs,
                errors.len(),
                mtf[k].max(),
                mtf[k].hi(),
            );

            for (f, percent) in mtf[k].x.iter().zip(&mtf[k].y) {
                row!(published, &id, name, *f, *percent);
            }

            // 1 to 200 cycles/mm, 40 points per decade
            for step in 0..=92 {
                let f = 10f64.powf(step as f64 / 40.0);
                let total = sharpness.mtf(f);
                let scatter = optical.mtf(f);

                row!(
                    model,
                    &id,
                    name,
                    f,
                    sharpness.response(f, square_wave),
                    total,
                    scatter,
                    total / scatter,
                );
            }
        }
    }

    fits.save();
    published.save();
    model.save();
}

// ---------------------------------------------------------------------
// E1, E2. Print films: the LAD neutral and the slope there
// ---------------------------------------------------------------------

/// Published Status A densities of a visual neutral of density 1.0
/// under xenon projection.
const LAD_AIMS: [(&str, Vec3, &str); 3] = [
    ("kodak_vision_2383", [1.09, 1.06, 1.03], "Kodak H-61B"),
    (
        "kodak_vision_premier_2393",
        [1.09, 1.06, 1.03],
        "Kodak H-61B",
    ),
    (
        "fuji_eterna_cp_3513di",
        [1.10, 1.05, 1.05],
        "Fuji film manual",
    ),
];

/// Lights the neutral is solved under: xenon projection (`auto`) and
/// two stand-ins for it, to show what the choice of lamp does.
const VIEWING_LIGHTS: [&str; 3] = ["auto", "d55", "5400k"];

/// Half-width, in log10 exposure, of the slope measured at the aim:
/// two printer points each way, as `validate.rs` does.
const SLOPE_SPAN: f64 = 0.05;

/// Status A of a visual neutral of density 1.0 on each print film,
/// and the slope of the print there.
///
/// - `e_print_neutral.csv`: the dye amounts that look neutral at a
///   tenth of the light's luminance, read on Status A, against the
///   published LAD aims.
/// - `e_print_slope.csv`: density per log exposure when all three
///   exposures move together: of each dye amount, of each Status A
///   reading and of the visual density. Kodak H-61B: 0.07 D per
///   printer point of 0.025, a slope of 2.8.
fn print_neutrals(bench: &Bench) {
    let mut neutral = bench.csv(
        "e_print_neutral.csv",
        &[
            "print",
            "light",
            "status_a_r",
            "status_a_g",
            "status_a_b",
            "aim_r",
            "aim_g",
            "aim_b",
            "aim_source",
            "cyan",
            "magenta",
            "yellow",
        ],
    );
    let mut slope = bench.csv(
        "e_print_slope.csv",
        &[
            "print",
            "light",
            "amount_slope_r",
            "amount_slope_g",
            "amount_slope_b",
            "status_a_slope_r",
            "status_a_slope_g",
            "status_a_slope_b",
            "visual_slope",
        ],
    );

    for (stock, print) in bench.stocks(Kind::PrintFilm) {
        let id = &stock.meta.id;
        let aim = LAD_AIMS.iter().find(|aim| aim.0 == id);

        for light in VIEWING_LIGHTS {
            let mut recipe = Recipe::new("kodak_vision3_500t_5219", id);
            recipe.view.light = light.into();

            let view =
                View::new(&bench.library, &recipe, &bench.observer, false);
            let Ok(view) = view else {
                bench.skip(&format!("{id} under {light}"), "no such light");
                continue;
            };

            let amounts = view.neutral(&print, 1.0);
            let status_a = print.status_density(amounts);

            row!(
                neutral,
                id,
                light,
                status_a[0],
                status_a[1],
                status_a[2],
                aim.map(|aim| aim.1[0]),
                aim.map(|aim| aim.1[1]),
                aim.map(|aim| aim.1[2]),
                aim.map_or("", |aim| aim.2),
                amounts[0],
                amounts[1],
                amounts[2],
            );

            // ----------------------------------------------------------
            // Move all three exposures together around the aim
            // ----------------------------------------------------------

            let at: Vec3 = std::array::from_fn(|k| {
                exposure_of(&print.curves[k], amounts[k])
            });
            let shifted = |delta: f64| -> Vec3 {
                std::array::from_fn(|k| {
                    print.curves[k].eval(at[k] + delta, Edge::Hold)
                })
            };
            let visual = |amounts: Vec3| {
                -(view.xyz(&print, amounts)[1] / view.white[1]).log10()
            };

            let (under, over) = (shifted(-SLOPE_SPAN), shifted(SLOPE_SPAN));
            let (read_under, read_over) =
                (print.status_density(under), print.status_density(over));
            let per_log_e = |difference: f64| difference / (2.0 * SLOPE_SPAN);

            row!(
                slope,
                id,
                light,
                per_log_e(over[0] - under[0]),
                per_log_e(over[1] - under[1]),
                per_log_e(over[2] - under[2]),
                per_log_e(read_over[0] - read_under[0]),
                per_log_e(read_over[1] - read_under[1]),
                per_log_e(read_over[2] - read_under[2]),
                per_log_e(visual(over) - visual(under)),
            );
        }
    }

    neutral.save();
    slope.save();
}

// ---------------------------------------------------------------------
// E3. Printing gamma and through-gamma
// ---------------------------------------------------------------------

/// What [`PRINT_FILM`] sees of a negative: its sensitivities under
/// the printer's lamphouse.
fn printer(bench: &Bench) -> Option<(Emulsion, Densitometer)> {
    let (_, print) = bench.stock(PRINT_FILM)?;
    let light = printer_light(&bench.library, "printer").ok()?;
    let eyes = Densitometer::new(print.sensitivity.map(|s| s * light));

    Some((print, eyes))
}

/// The printing gamma of every negative, and the gamma of negative
/// and print together.
///
/// Writes `e_printing_gamma.csv`:
///
/// - `gamma_*`: slope of the printing density (as [`PRINT_FILM`] sees
///   the negative through the printer light) over one stop either
///   side of the gray card. Kodak H-61: 7 printer points per stop,
///   0.58.
/// - `through_gamma`: slope of the print's visual density against
///   log scene exposure over the same two stops, measured on rendered
///   flat fields (open gate as white, no flare). `through_local` is
///   the same over a third of a stop either side. H-61: 0.58 × 2.8 =
///   1.63.
/// - `print_density`: visual density the gray card prints to.
fn printing_gammas(bench: &Bench) {
    let Some((_, eyes)) = printer(bench) else {
        return;
    };

    let mut csv = bench.csv(
        "e_printing_gamma.csv",
        &[
            "stock",
            "process",
            "gamma_r",
            "gamma_g",
            "gamma_b",
            "through_gamma",
            "through_local",
            "print_density",
        ],
    );

    for (stock, film) in bench.stocks(Kind::Negative) {
        let id = &stock.meta.id;
        let Some(gray) = film.gray_log_exposure else {
            continue;
        };

        let seen =
            |x: f64| eyes.density(&film.spectral_density(film.develop([x; 3])));
        let (under, over) = (seen(gray - STOP), seen(gray + STOP));
        let gamma: Vec3 =
            std::array::from_fn(|k| (over[k] - under[k]) / (2.0 * STOP));

        // The rendered print, as visual density over the open gate
        let mut recipe = without_structure(Recipe::new(id, PRINT_FILM));
        recipe.view.white = "light".into();
        recipe.view.flare = 0.0;
        let Some(plan) = bench.plan(&recipe, &bench.srgb, 16, 16) else {
            continue;
        };
        let density = |stops: f64| {
            let scene = 0.18 * 2f32.powf(stops as f32);
            -bench.luminance(render_flat(&plan, [scene; 3])).log10()
        };
        let through = |stops: f64| {
            (density(-stops) - density(stops)) / (2.0 * stops * STOP)
        };

        row!(
            csv,
            id,
            stock.meta.process.as_deref().unwrap_or(""),
            gamma[0],
            gamma[1],
            gamma[2],
            through(1.0),
            through(1.0 / 3.0),
            density(0.0),
        );
    }

    csv.save();
}

// ---------------------------------------------------------------------
// E4. Status M → APD
// ---------------------------------------------------------------------

/// Status M → APD of SMPTE S-2008-002 Annex C: per APD channel, the
/// three Status M coefficients, then the offset.
const ANNEX_C: [(&str, [[f64; 4]; 3]); 2] = [
    (
        "kodak_vision3_500t_5219",
        [
            [1.100481, -0.017433, -0.000160, -0.046520],
            [-0.005245, 1.021893, 0.009767, -0.025677],
            [-0.008288, 0.028113, 0.957600, 0.010549],
        ],
    ),
    (
        "kodak_vision3_250d_5207",
        [
            [1.087370, -0.008372, 0.001454, -0.015931],
            [-0.010327, 1.022765, 0.017075, -0.032591],
            [-0.007220, 0.028536, 0.955400, 0.012734],
        ],
    ),
];

/// Dye amounts of the two patch sets a matrix is fitted on.
///
/// - `grid`: 125 amounts, 0 to 2 in steps of 0.5 per dye. What
///   `validate.rs` uses; reaches combinations no exposure produces.
/// - `exposed`: 125 exposures of the film model, each record 3 stops
///   under to 3 over the gray card in steps of 1.5: the way Annex C
///   made its patches, with a film recorder.
fn patch_sets(film: &Emulsion, gray: f64) -> [(&'static str, Vec<Vec3>); 2] {
    let cube = |level: fn(usize) -> f64| -> Vec<[f64; 3]> {
        (0..125)
            .map(|i| [i % 5, (i / 5) % 5, i / 25].map(level))
            .collect()
    };

    let grid = cube(|i| i as f64 * 0.5);
    let exposed = cube(|i| (i as f64 - 2.0) * 1.5 * STOP)
        .into_iter()
        .map(|offset| film.develop(offset.map(|v| gray + v)))
        .collect();

    [("grid", grid), ("exposed", exposed)]
}

/// The Status M → APD matrix of every negative, fitted the way
/// S-2008-002 Annex C fits it: `APD = M·StatusM + offset` by least
/// squares over colour patches.
///
/// - `e_apd_matrix.csv`: the fitted rows, next to the published ones
///   for the stocks in [`ANNEX_C`].
/// - `e_apd_fit.csv`: residuals of the fit, and how far the published
///   matrix puts the same patches from the model's own APD: over all
///   patches and at the gray card.
fn status_m_to_apd(bench: &Bench) {
    let status_m = Densitometer::status_m(&bench.library).expect("Status M");
    let apd = Densitometer::apd(&bench.library).expect("APD");

    let mut matrix = bench.csv(
        "e_apd_matrix.csv",
        &[
            "stock",
            "patches",
            "apd",
            "m_r",
            "m_g",
            "m_b",
            "offset",
            "published_m_r",
            "published_m_g",
            "published_m_b",
            "published_offset",
        ],
    );
    let mut quality = bench.csv(
        "e_apd_fit.csv",
        &[
            "stock",
            "patches",
            "rms",
            "max_abs",
            "published_rms",
            "published_max_abs",
            "published_gray_r",
            "published_gray_g",
            "published_gray_b",
        ],
    );

    for (stock, film) in bench.stocks(Kind::Negative) {
        let id = &stock.meta.id;
        let Some(gray) = film.gray_log_exposure else {
            continue;
        };
        let published = ANNEX_C.iter().find(|entry| entry.0 == id);

        // Both densitometers on the film holding these amounts
        let read = |amounts: Vec3| {
            let spectral = film.spectral_density(amounts);
            (status_m.density(&spectral), apd.density(&spectral))
        };
        let through = |rows: &[[f64; 4]; 3], m: Vec3| -> Vec3 {
            std::array::from_fn(|k| {
                let [r, g, b, offset] = rows[k];
                r * m[0] + g * m[1] + b * m[2] + offset
            })
        };

        for (name, amounts) in patch_sets(&film, gray) {
            let readings: Vec<(Vec3, Vec3)> =
                amounts.into_iter().map(read).collect();
            let rows: Vec<Vec<f64>> = readings
                .iter()
                .map(|(m, _)| vec![m[0], m[1], m[2], 1.0])
                .collect();

            let fitted: [[f64; 4]; 3] = std::array::from_fn(|k| {
                let targets: Vec<f64> =
                    readings.iter().map(|(_, a)| a[k]).collect();
                let fit = least_squares(&rows, &targets).expect("patches");

                [fit[0], fit[1], fit[2], fit[3]]
            });

            for k in 0..3 {
                let theirs = published.map(|entry| entry.1[k]);
                row!(
                    matrix,
                    id,
                    name,
                    RECORDS[k],
                    fitted[k][0],
                    fitted[k][1],
                    fitted[k][2],
                    fitted[k][3],
                    theirs.map(|row| row[0]),
                    theirs.map(|row| row[1]),
                    theirs.map(|row| row[2]),
                    theirs.map(|row| row[3]),
                );
            }

            // Residuals of a matrix over the patch set
            let residuals = |rows: &[[f64; 4]; 3]| -> Vec<f64> {
                readings
                    .iter()
                    .flat_map(|(m, a)| {
                        let predicted = through(rows, *m);
                        (0..3).map(move |k| predicted[k] - a[k])
                    })
                    .collect()
            };
            let own = stats(&residuals(&fitted));
            let theirs = published.map(|entry| stats(&residuals(&entry.1)));

            let at_gray = published.map(|entry| {
                let (m, a) = read(film.develop([gray; 3]));
                let predicted = through(&entry.1, m);
                [0, 1, 2].map(|k| predicted[k] - a[k])
            });

            row!(
                quality,
                id,
                name,
                own.rms,
                own.max_abs,
                theirs.as_ref().map(|s| s.rms),
                theirs.as_ref().map(|s| s.max_abs),
                at_gray.map(|d| d[0]),
                at_gray.map(|d| d[1]),
                at_gray.map(|d| d[2]),
            );
        }
    }

    matrix.save();
    quality.save();
}

// ---------------------------------------------------------------------
// E5. Densities of a gray card
// ---------------------------------------------------------------------

/// Where each negative puts an 18 % gray card.
///
/// Writes `e_gray_density.csv`:
///
/// - `apd_*`: Academy Printing Density above D-min. ACES assumes
///   0.70, Cineon 0.75 (Kennel & Snider 1993).
/// - `status_m_*` and `above_*`: Status M, total and above D-min.
/// - `lad_*`: Status M of a 16 % gray, the scene object of Kodak's
///   LAD patch, whose nominal densities are 0.80, 1.20, 1.60 (H-61A).
fn gray_densities(bench: &Bench) {
    let status_m = Densitometer::status_m(&bench.library).expect("Status M");
    let apd = Densitometer::apd(&bench.library).expect("APD");

    let mut csv = bench.csv(
        "e_gray_density.csv",
        &[
            "stock",
            "process",
            "gray_log_exposure",
            "apd_r",
            "apd_g",
            "apd_b",
            "status_m_r",
            "status_m_g",
            "status_m_b",
            "above_r",
            "above_g",
            "above_b",
            "lad_r",
            "lad_g",
            "lad_b",
        ],
    );

    for (stock, film) in bench.stocks(Kind::Negative) {
        let Some(gray) = film.gray_log_exposure else {
            continue;
        };

        let read = |eyes: &Densitometer, x: f64| {
            eyes.density(&film.spectral_density(film.develop([x; 3])))
        };
        let above = |eyes: &Densitometer| -> Vec3 {
            let (card, base) = (read(eyes, gray), eyes.density(&film.dmin));
            std::array::from_fn(|k| card[k] - base[k])
        };

        let (printing, over_base) = (above(&apd), above(&status_m));
        let card = read(&status_m, gray);
        let lad = read(&status_m, gray + (0.16f64 / 0.18).log10());

        row!(
            csv,
            &stock.meta.id,
            stock.meta.process.as_deref().unwrap_or(""),
            gray,
            printing[0],
            printing[1],
            printing[2],
            card[0],
            card[1],
            card[2],
            over_base[0],
            over_base[1],
            over_base[2],
            lad[0],
            lad[1],
            lad[2],
        );
    }

    csv.save();
}

// ---------------------------------------------------------------------
// E6. Kodak's gray card red density
// ---------------------------------------------------------------------

/// The metering constant of ISO 2721 as the engine uses it: a gray
/// card is exposed at `10 / S` lux-seconds.
const METER_CONSTANT: f64 = 10.0;

/// Red Status M density of a normally exposed gray card on every
/// stock whose datasheet prints a range for it.
///
/// The engine anchors such a stock at the middle of that range
/// unless the datasheet marks the gray exposure itself, so the
/// published curve at the anchor (`curve_red_at_anchor`) is the
/// range's centre by construction. The independent numbers are the
/// red densities at the metered exposure `10 / S` and at Kodak's
/// "Log H Ref", read off the same curve.
///
/// `*_at_anchor` are the model's own Status M readings. They sit
/// off the curve by as much as the D-min spectrum reads off the
/// curve's minimum (see `a_stocks.csv`). Writes `e_gray_card.csv`.
fn gray_cards(bench: &Bench) {
    let mut csv = bench.csv(
        "e_gray_card.csv",
        &[
            "stock",
            "speed",
            "range_lo",
            "range_hi",
            "anchor",
            "gray_log_exposure",
            "h_times_s",
            "curve_red_at_anchor",
            "red_at_anchor",
            "green_at_anchor",
            "blue_at_anchor",
            "red_at_meter",
            "log_h_ref",
            "red_at_log_h_ref",
        ],
    );

    for (stock, film) in bench.stocks(Kind::Negative) {
        let meta = &stock.meta;
        let (Some([lo, hi]), Some(gray), Some(speed)) = (
            meta.normal_exposure.gray_card_red_density,
            film.gray_log_exposure,
            meta.speed,
        ) else {
            continue;
        };

        let anchor = match meta.curves.gray_log_exposure {
            Some(_) => "marked on the curves",
            None => "centre of the range",
        };
        let red = |x: f64| stock.curves[0].eval(x, Edge::Hold);
        let at_anchor = film.status_density(film.develop([gray; 3]));
        let reference = meta.curves.log_h_ref;

        row!(
            csv,
            &meta.id,
            speed,
            lo,
            hi,
            anchor,
            gray,
            10f64.powf(gray) * speed,
            red(gray),
            at_anchor[0],
            at_anchor[1],
            at_anchor[2],
            red((METER_CONSTANT / speed).log10()),
            reference,
            reference.map(red),
        );
    }

    csv.save();
}

// ---------------------------------------------------------------------
// E7. ISO speed
// ---------------------------------------------------------------------

/// ISO 5800 speed of every negative plotted against lux-seconds.
///
/// The speed points are where each record's published curve passes
/// 0.15 above its minimum; `H_m = √(H_G · H_slowest)`, `S = √2 / H_m`.
/// The minimum of a plotted curve is the film's D-min only if the
/// plot reaches it: `toe_slope` is the slope of the green curve over
/// its first 0.2 log H, and anything well above zero means the true
/// speed point lies further left (a faster film) than computed.
/// ISO 5800 is for still films; cine stocks carry an exposure index.
/// Writes `e_iso_speed.csv`.
fn iso_speeds(bench: &Bench) {
    let mut csv = bench.csv(
        "e_iso_speed.csv",
        &[
            "stock",
            "process",
            "box_speed",
            "log_h_r",
            "log_h_g",
            "log_h_b",
            "slowest",
            "log_h_m",
            "speed",
            "stops_from_box",
            "toe_slope",
        ],
    );

    for (stock, _) in bench.stocks(Kind::Negative) {
        let meta = &stock.meta;
        if meta.curves.axis.as_deref() != Some("lux_seconds") {
            continue;
        }
        let Some(box_speed) = meta.speed else {
            continue;
        };

        let points = stock.curves.each_ref().map(|c| first_crossing(c, 0.15));
        let [Some(r), Some(g), Some(b)] = points else {
            bench.skip(&format!("{} ISO speed", meta.id), "no speed point");
            continue;
        };

        // The least sensitive record needs the most exposure
        let log_h = [r, g, b];
        let slowest = (0..3)
            .max_by(|&i, &j| log_h[i].total_cmp(&log_h[j]))
            .unwrap();
        let log_h_m = 0.5 * (g + log_h[slowest]);
        let speed = 2f64.sqrt() / 10f64.powf(log_h_m);

        let green = &stock.curves[1];
        let toe_slope = (green.eval(green.lo() + 0.2, Edge::Hold)
            - green.eval(green.lo(), Edge::Hold))
            / 0.2;

        row!(
            csv,
            &meta.id,
            meta.process.as_deref().unwrap_or(""),
            box_speed,
            r,
            g,
            b,
            RECORDS[slowest],
            log_h_m,
            speed,
            (speed / box_speed).log2(),
            toe_slope,
        );
    }

    csv.save();
}

// ---------------------------------------------------------------------
// F. Tone and colour of the looks
// ---------------------------------------------------------------------

/// Stops the gray scale reaches either side of an 18 % gray.
const GRAY_STOPS: f64 = 8.0;

/// Fields rendered per stop of the gray scale: the 17 whole stops,
/// and the quarters between them for a smooth curve.
const FIELDS_PER_STOP: usize = 4;

/// Presets whose ColorChecker rendition is written out.
const RENDITIONS: [&str; 5] = [
    "vision3_250d_2383",
    "vision3_500t_2383",
    "portra_400_endura",
    "eterna_250d_3513",
    "vision3_500t_scan",
];

/// A preset with the spatial effects off, or `None` (and a note).
fn preset(bench: &Bench, name: &str) -> Option<Recipe> {
    match Recipe::preset(&bench.library, name) {
        Ok(recipe) => Some(without_structure(recipe)),
        Err(error) => {
            bench.skip(&format!("preset {name}"), &error.to_string());
            None
        }
    }
}

/// Render the ColorChecker through `recipe` and write one row per
/// patch to `csv`: scene and rendered colour as linear sRGB (for
/// display) and as CIE Lab, with ΔE*ab, chroma ratio and hue shift.
/// Returns the scene and rendered chroma of every patch.
///
/// The scene is the chart under D65. The render goes to ACES2065-1,
/// whose primaries hold every real colour, so no patch is clipped
/// before it is measured; each side's Lab is relative to its own
/// white.
fn rendition(
    bench: &Bench,
    label: &str,
    recipe: &Recipe,
    csv: &mut Csv,
) -> Option<Vec<(f64, f64)>> {
    let wide_gamut = RgbSpace::parse("linear-aces2065-1").expect("ACES");
    let plan = bench.plan(recipe, &wide_gamut, 16, 16)?;

    let chart = bench
        .library
        .reference("target_colorchecker_classic.csv")
        .ok()?;
    let names: Vec<&String> = chart
        .names()
        .iter()
        .skip(1)
        .filter(|name| chart.has(name))
        .collect();
    let scene = colorchecker(&bench.library, &bench.srgb).ok()?;

    // Rendered tristimulus → linear sRGB, for showing the colour
    let to_display = adaptation(wide_gamut.white, bench.srgb.white);

    let mut chromas = Vec::new();
    for (index, (name, &patch)) in names.iter().zip(&scene).enumerate() {
        let rendered =
            mul_vec(&wide_gamut.to_xyz, wide(render_flat(&plan, patch)));
        let shown =
            mul_vec(&bench.srgb.from_xyz, mul_vec(&to_display, rendered));

        let before =
            lab(mul_vec(&bench.srgb.to_xyz, wide(patch)), bench.srgb.white);
        let after = lab(rendered, wide_gamut.white);

        let delta_e = (0..3)
            .map(|i| (after[i] - before[i]).powi(2))
            .sum::<f64>()
            .sqrt();
        let hue_shift =
            (hue(after) - hue(before) + 180.0).rem_euclid(360.0) - 180.0;

        row!(
            csv,
            label,
            index + 1,
            *name,
            patch[0],
            patch[1],
            patch[2],
            shown[0],
            shown[1],
            shown[2],
            before[0],
            before[1],
            before[2],
            after[0],
            after[1],
            after[2],
            delta_e,
            chroma(before),
            chroma(after),
            chroma(after) / chroma(before),
            hue_shift,
        );
        chromas.push((chroma(before), chroma(after)));
    }

    Some(chromas)
}

/// Columns of the tables [`rendition`] writes.
const RENDITION_COLUMNS: [&str; 20] = [
    "preset",
    "index",
    "patch",
    "scene_r",
    "scene_g",
    "scene_b",
    "out_r",
    "out_g",
    "out_b",
    "scene_l",
    "scene_a",
    "scene_b_star",
    "out_l",
    "out_a",
    "out_b_star",
    "delta_e",
    "scene_chroma",
    "out_chroma",
    "chroma_ratio",
    "hue_shift_deg",
];

/// The tone curve of every preset and the colour rendition of a few.
///
/// - `f_tone.csv`: a gray scale of flat fields from 8 stops under to
///   8 over an 18 % gray (the 17 whole stops and the quarters between
///   them), with grain, halation and scatter off: output linear sRGB,
///   its luminance and its drift from neutral (`r/g`, `b/g`).
/// - `f_gamma.csv`: per preset, the slope of log luminance against
///   log exposure from one stop under to one over; the luminance of
///   the gray card, of a 90 % white and of both ends of the scale.
/// - `f_colorchecker.csv`: see [`rendition`], for [`RENDITIONS`]; a
///   print-less scan is rendered with both of its inversions.
fn looks(bench: &Bench) {
    let mut tone = bench.csv(
        "f_tone.csv",
        &[
            "preset",
            "stops",
            "scene",
            "r",
            "g",
            "b",
            "luminance",
            "r_over_g",
            "b_over_g",
        ],
    );
    let mut gamma = bench.csv(
        "f_gamma.csv",
        &[
            "preset",
            "film",
            "print",
            "transfer",
            "gamma",
            "gray",
            "white_90",
            "darkest",
            "lightest",
            "worst_r_over_g",
            "worst_b_over_g",
        ],
    );

    for name in bench.library.list("presets") {
        let Some(recipe) = preset(bench, &name) else {
            continue;
        };
        let Some(plan) = bench.plan(&recipe, &bench.srgb, 16, 16) else {
            continue;
        };

        let render = |scene: f32| {
            let rgb = render_flat(&plan, [scene; 3]);
            (rgb, bench.luminance(rgb))
        };
        let at = |stops: f64| render(0.18 * 2f32.powf(stops as f32)).1;

        // Drift from neutral, as the largest departure from 1
        let mut drift = [1.0f64; 2];
        for field in 0..=(2.0 * GRAY_STOPS) as usize * FIELDS_PER_STOP {
            let stops = field as f64 / FIELDS_PER_STOP as f64 - GRAY_STOPS;
            let scene = 0.18 * 2f32.powf(stops as f32);
            let (rgb, luminance) = render(scene);
            let ratios = [rgb[0] / rgb[1], rgb[2] / rgb[1]].map(f64::from);

            for (worst, ratio) in drift.iter_mut().zip(ratios) {
                if (ratio.ln()).abs() > worst.ln().abs() {
                    *worst = ratio;
                }
            }

            row!(
                tone, &name, stops, scene, rgb[0], rgb[1], rgb[2], luminance,
                ratios[0], ratios[1],
            );
        }

        let transfer = match recipe.transfer.kind.as_str() {
            "scan" => format!("scan {}", recipe.transfer.scanner),
            _ => format!("optical {}", recipe.transfer.light),
        };
        row!(
            gamma,
            &name,
            &recipe.film.stock,
            &recipe.print.stock,
            transfer,
            (at(1.0) / at(-1.0)).log10() / (2.0 * STOP),
            at(0.0),
            render(0.9).1,
            at(-GRAY_STOPS),
            at(GRAY_STOPS),
            drift[0],
            drift[1],
        );
    }

    tone.save();
    gamma.save();

    // ----------------------------------------------------------------
    // ColorChecker rendition
    // ----------------------------------------------------------------

    let mut patches = bench.csv("f_colorchecker.csv", &RENDITION_COLUMNS);
    for name in RENDITIONS {
        let Some(recipe) = preset(bench, name) else {
            continue;
        };
        rendition(bench, name, &recipe, &mut patches);

        // A print-less scan is inverted in one of two ways: both
        if recipe.print.stock == "none" {
            let other = match recipe.transfer.inversion.as_str() {
                "exact" => "gamma",
                _ => "exact",
            };
            let mut inverted = recipe.clone();
            inverted.transfer.inversion = other.into();

            let label = format!("{name}_{other}");
            rendition(bench, &label, &inverted, &mut patches);
        }
    }
    patches.save();
}

// ---------------------------------------------------------------------
// G. Scanner crosstalk
// ---------------------------------------------------------------------

/// The negative the scanners look at.
const SCANNED: &str = "kodak_vision3_250d_5207";

/// Scanners by recipe name.
const SCANNERS: [&str; 5] = [
    "status_m",
    "apd",
    "arriscan",
    "scanity",
    "camera:nikon_d850:led_b3",
];

/// Portra 400 on Endura three ways: enlarger, narrow-band scan,
/// camera scan.
const PORTRA_PATHS: [&str; 3] = [
    "portra_400_endura",
    "portra_400_minilab",
    "portra_400_camera_scan",
];

/// How cleanly each way of looking at a negative separates its dyes,
/// and what that does to colour.
///
/// - `g_weights.csv`: channel weights of each scanner and of two
///   optical printers: [`PRINT_FILM`] under the printer lamphouse and
///   Endura paper under an enlarger.
/// - `g_crosstalk.csv`: channel density per unit dye amount of
///   [`SCANNED`] at its gray-card amounts, each channel divided by
///   its own dye's entry (`diagonal`).
/// - `g_purity.csv`: the determinant of that normalized matrix (1 for
///   a scanner that sees each dye alone) and its mean and largest
///   off-diagonal magnitude.
/// - `g_colorchecker.csv`, `g_chroma.csv`: the ColorChecker through
///   [`PORTRA_PATHS`] (see [`rendition`]) and the mean chroma of its
///   18 coloured patches.
fn scanner_crosstalk(bench: &Bench) {
    let Some((_, film)) = bench.stock(SCANNED) else {
        return;
    };
    let gray = film.gray_log_exposure.expect("camera film");
    let amounts = film.develop([gray; 3]);

    // Scanners, then the print materials as scanners
    let mut eyes: Vec<(String, Densitometer)> = SCANNERS
        .iter()
        .filter_map(|name| match scanner(&bench.library, name) {
            Ok(scanner) => Some((name.replace(':', " "), scanner)),
            Err(error) => {
                bench.skip(&format!("scanner {name}"), &error.to_string());
                None
            }
        })
        .collect();

    let printers = [
        ("print kodak_vision_2383", PRINT_FILM, "printer"),
        (
            "print kodak_endura_premier",
            "kodak_endura_premier",
            "enlarger",
        ),
    ];
    for (label, stock, light) in printers {
        let Some((_, print)) = bench.stock(stock) else {
            continue;
        };
        let Ok(light) = printer_light(&bench.library, light) else {
            continue;
        };
        let seen = Densitometer::new(print.sensitivity.map(|s| s * light));

        eyes.push((label.to_owned(), seen));
    }

    let mut weights = bench.csv(
        "g_weights.csv",
        &["scanner", "wavelength_nm", "r", "g", "b"],
    );
    let mut crosstalk = bench.csv(
        "g_crosstalk.csv",
        &[
            "scanner", "channel", "cyan", "magenta", "yellow", "diagonal",
        ],
    );
    let mut purity = bench.csv(
        "g_purity.csv",
        &[
            "scanner",
            "determinant",
            "mean_off_diagonal",
            "max_off_diagonal",
        ],
    );

    for (name, eyes) in &eyes {
        for i in 0..BANDS {
            let [r, g, b] = eyes.products.each_ref().map(|p| p[i]);
            row!(weights, name, wavelength(i), r, g, b);
        }

        let (_, jacobian) =
            eyes.density_and_jacobian(&film.dmin, &film.dyes, amounts);
        let normalized: [Vec3; 3] =
            std::array::from_fn(|k| jacobian[k].map(|v| v / jacobian[k][k]));

        for k in 0..3 {
            let [c, m, y] = normalized[k];
            row!(crosstalk, name, RECORDS[k], c, m, y, jacobian[k][k]);
        }

        let off: Vec<f64> = (0..9)
            .filter(|i| i / 3 != i % 3)
            .map(|i| normalized[i / 3][i % 3])
            .collect();
        row!(
            purity,
            name,
            determinant(&normalized),
            off.iter().map(|v| v.abs()).sum::<f64>() / 6.0,
            stats(&off).max_abs,
        );
    }

    weights.save();
    crosstalk.save();
    purity.save();

    // ----------------------------------------------------------------
    // The visible consequence
    // ----------------------------------------------------------------

    let mut patches = bench.csv("g_colorchecker.csv", &RENDITION_COLUMNS);
    let mut chroma = bench.csv(
        "g_chroma.csv",
        &["preset", "scanner", "mean_chroma", "scene_chroma", "ratio"],
    );

    for name in PORTRA_PATHS {
        let Some(recipe) = preset(bench, name) else {
            continue;
        };
        let Some(chromas) = rendition(bench, name, &recipe, &mut patches)
        else {
            continue;
        };

        // The last six patches are the gray scale
        let coloured = &chromas[..chromas.len().saturating_sub(6)];
        let mean = |pick: fn(&(f64, f64)) -> f64| {
            coloured.iter().map(pick).sum::<f64>() / coloured.len() as f64
        };
        let (scene, rendered) = (mean(|c| c.0), mean(|c| c.1));

        let seen_by = match recipe.transfer.kind.as_str() {
            "scan" => recipe.transfer.scanner.replace(':', " "),
            _ => format!("optical {}", recipe.transfer.light),
        };
        row!(chroma, name, seen_by, rendered, scene, rendered / scene);
    }

    patches.save();
    chroma.save();
}

/// Determinant of a 3×3 matrix.
fn determinant(m: &[Vec3; 3]) -> f64 {
    m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
}

// ---------------------------------------------------------------------
// H1. Halation
// ---------------------------------------------------------------------

/// The engine's halation model on a base of this material, with this
/// thickness and antihalation type.
///
/// Built through [`Halation::of`] on a stock of that material, so the
/// refractive index, the undercoat density and the strengths are the
/// engine's own; only the thickness is set here.
fn halation_on(
    bench: &Bench,
    material: &str,
    thickness_um: f64,
    antihalation: &str,
) -> Option<Halation> {
    let stock = bench
        .library
        .stock_ids()
        .iter()
        .filter_map(|id| Stock::load(&bench.library, id).ok())
        .find(|stock| stock.meta.base.material.as_deref() == Some(material))?;

    Some(Halation {
        thickness_um,
        ..Halation::of(&stock, Some(antihalation))?
    })
}

/// The halo of a point of light, by base and antihalation.
///
/// - `h_halation.csv`: ring radius, the share of the halo energy
///   that survives the antihalation layer, and the resulting strength
///   per record, for three textbook bases and for every negative as
///   the engine models it.
/// - `h_halation_profile.csv`: returned irradiance per unit area
///   against radius for the three bases, as [`Halation::profile`]
///   gives it (not normalized: 1 would be all light sent back).
fn halation(bench: &Bench) {
    let cases = [
        ("acetate 130 µm no antihalation", "acetate", 130.0, "none"),
        ("acetate 130 µm dye layer", "acetate", 130.0, "dye_layer"),
        (
            "polyester 120 µm dye layer",
            "polyester",
            120.0,
            "dye_layer",
        ),
        (
            "polyester 120 µm no antihalation",
            "polyester",
            120.0,
            "none",
        ),
    ];

    let mut table = bench.csv(
        "h_halation.csv",
        &[
            "case",
            "thickness_um",
            "index",
            "antihalation_density",
            "ring_um",
            "survival",
            "strength_r",
            "strength_g",
            "strength_b",
        ],
    );
    let mut profile =
        bench.csv("h_halation_profile.csv", &["case", "r_um", "profile"]);

    let mut describe = |name: &str, h: &Halation| {
        let survival = h.survival();
        row!(
            table,
            name,
            h.thickness_um,
            h.index,
            h.antihalation_density,
            h.ring_um(),
            survival,
            h.strength[0] * survival,
            h.strength[1] * survival,
            h.strength[2] * survival,
        );
    };

    for (name, material, thickness, antihalation) in cases {
        let Some(h) = halation_on(bench, material, thickness, antihalation)
        else {
            bench.skip(&format!("halation: {name}"), "no such base");
            continue;
        };
        describe(name, &h);

        for step in 0..=600 {
            let r = step as f64 * 2.0;
            row!(profile, name, r, h.profile(r));
        }
    }

    // Every negative as the engine models it; rem-jet films have none
    for (stock, _) in bench.stocks(Kind::Negative) {
        if let Some(h) = Halation::of(&stock, None) {
            describe(&stock.meta.id, &h);
        }
    }

    table.save();
    profile.save();
}

// ---------------------------------------------------------------------
// H2. Grain
// ---------------------------------------------------------------------

/// Stocks whose granularity curves are written: three measured, two
/// borrowed and scaled.
const GRAINS: [&str; 5] = [
    "kodak_vision3_500t_5219",
    "kodak_vision3_250d_5207",
    "kodak_vision3_50d_5203",
    "kodak_portra_400",
    "fuji_pro_400h",
];

/// Stocks rendered as grainy flat fields: the finest and the
/// coarsest of the measured ones.
const GRAIN_FIELDS: [&str; 2] =
    ["kodak_vision3_50d_5203", "kodak_vision3_500t_5219"];

/// Side of the rendered grain fields, pixels.
const FIELD: usize = 1024;

/// Side of the crop of a field written out for the figure, pixels.
const CROP: usize = 192;

/// Area of the standard microdensitometer aperture, µm².
fn aperture_area() -> f64 {
    std::f64::consts::PI * (APERTURE_UM / 2.0).powi(2)
}

/// A flat 18 % gray on `id` at `pixel_um` per pixel, grain on:
/// the negative's dye amounts and the print on [`PRINT_FILM`] as
/// sRGB code values. `print_grain` is the amount of the print
/// stock's own grain: 0 leaves the negative's alone. `seed` picks the
/// grain pattern.
fn grain_field(
    bench: &Bench,
    id: &str,
    pixel_um: f64,
    print_grain: f64,
    seed: u32,
) -> Option<(Image, Image)> {
    let mut recipe = Recipe::new(id, PRINT_FILM);
    recipe.film.seed = seed;
    recipe.film.halation = 0.0;
    recipe.film.scatter = 0.0;
    recipe.film.format = format_for(FIELD, pixel_um);
    recipe.print.scatter = 0.0;
    recipe.print.grain = print_grain;

    let display = RgbSpace::parse("srgb").expect("sRGB");
    let plan = bench.plan(&recipe, &display, FIELD, FIELD)?;
    assert!((plan.pixel_um - pixel_um).abs() < 1e-9);

    let scene = Image::new(FIELD, FIELD, [0.18; 3]);
    let exposure = render::scatter(&plan, render::expose(&plan, &scene));
    let negative = render::develop(&plan, exposure);
    let grain = render::grain(&plan, &negative);

    // The negative as a microdensitometer reads it: mean and grain
    let read = match &grain {
        Some(grain) => Image::from_fn(FIELD, FIELD, |x, y| {
            let (m, g) =
                (negative.pixels[y * FIELD + x], grain.pixels[y * FIELD + x]);
            std::array::from_fn(|k| m[k] + g[k])
        }),
        None => negative.clone(),
    };
    let print = render::print(&plan, negative, grain);

    Some((read, print))
}

/// Granularity as the engine holds it, and as it comes out of a
/// render.
///
/// - `h_grain_sigma.csv`: rms granularity (σ_D · 1000, 48 µm
///   aperture) of each record against dye amount, for [`GRAINS`].
/// - `h_grain_field.csv`: a crop of a rendered flat 18 % gray at
///   6 µm per pixel for [`GRAIN_FIELDS`], as sRGB code values, with
///   the negative's grain alone.
/// - `h_grain_rendered.csv`: rms of each record's dye amount in those
///   renders against the published curve carried to the pixel's area
///   through the dye clouds.
/// - `h_grain_print.csv`: rms of the print (relative luminance,
///   visual density, 8-bit sRGB code values), without and with the
///   print stock's own grain.
/// - `h_grain_selwyn.csv`: the rms of the negative after averaging
///   over square boxes, against Selwyn's law `σ·√area = const`
///   anchored on the published 48 µm figure and against the model,
///   which leaves the law where the box nears the dye clouds; at 6 µm
///   and at 1.5 µm per pixel.
/// - `h_grain_aperture.csv`: the law and the model against the side
///   of a square aperture, as multiples of the published figure.
/// - `h_grain_spectrum.csv`: the noise power spectrum `W(f) / W(0)` of
///   the model, of each population of clouds, and as a slit scan
///   measures it on 1.5 µm renders of the coarsest stock; and what is
///   left of it through the film scanner's lens.
fn grain(bench: &Bench) {
    let mut sigma = bench.csv(
        "h_grain_sigma.csv",
        &["stock", "source", "amount", "r", "g", "b", "visual"],
    );
    let mut rendered = bench.csv(
        "h_grain_rendered.csv",
        &[
            "stock",
            "pixel_um",
            "record",
            "amount",
            "rms_amount",
            "expected",
        ],
    );
    let mut printed = bench.csv(
        "h_grain_print.csv",
        &[
            "stock",
            "pixel_um",
            "print_grain",
            "luminance",
            "rms_luminance_relative",
            "rms_visual_density",
            "rms_code_r",
            "rms_code_g",
            "rms_code_b",
        ],
    );
    let mut field =
        bench.csv("h_grain_field.csv", &["stock", "y", "x", "r", "g", "b"]);
    let mut selwyn = bench.csv(
        "h_grain_selwyn.csv",
        &[
            "stock", "pixel_um", "box_px", "box_um", "record", "rms", "selwyn",
            "model", "ratio",
        ],
    );
    let mut aperture =
        bench.csv("h_grain_aperture.csv", &["side_um", "selwyn", "model"]);
    let mut spectrum = bench.csv(
        "h_grain_spectrum.csv",
        &[
            "cycles_per_mm",
            "model",
            "single",
            "cluster",
            "measured",
            "lens",
            "scanned",
        ],
    );

    // ----------------------------------------------------------------
    // The curves
    // ----------------------------------------------------------------

    let grain_of_stock = |id: &str| -> Option<(Stock, Grain)> {
        let (stock, film) = bench.stock(id)?;
        let grain = grain_of(&bench.library, &stock, &film).ok()??;

        Some((stock, grain))
    };

    for id in GRAINS {
        let Some((stock, grain)) = grain_of_stock(id) else {
            bench.skip(&format!("grain of {id}"), "no granularity");
            continue;
        };
        let source = match (&stock.granularity, &stock.model.grain_donor) {
            (Some(_), _) => "published".to_owned(),
            (None, Some(donor)) => format!("donor {donor}"),
            (None, None) => "published rms".to_owned(),
        };

        for step in 0..=100 {
            let amount = step as f64 * 0.025;
            let [r, g, b] = grain
                .sigma
                .each_ref()
                .map(|curve| 1e3 * curve.eval(amount, Edge::Hold));

            row!(
                sigma,
                id,
                &source,
                amount,
                r,
                g,
                b,
                1e3 * grain.visual(amount)
            );
        }
    }
    sigma.save();

    // ----------------------------------------------------------------
    // Rendered fields
    // ----------------------------------------------------------------

    let display = RgbSpace::parse("srgb").expect("sRGB");

    // Slit scans of fine fields, and the grain they are scans of
    let mut scans: Vec<Vec<(f64, f64)>> = Vec::new();
    let mut clouds: Option<Grain> = None;

    for id in GRAIN_FIELDS {
        let Some((_, grain)) = grain_of_stock(id) else {
            continue;
        };

        for pixel_um in [6.0, 1.5] {
            let Some((negative, print)) =
                grain_field(bench, id, pixel_um, 0.0, 0)
            else {
                continue;
            };
            let record = |image: &Image, k: usize| -> Vec<f64> {
                image.pixels.iter().map(|p| p[k] as f64).collect()
            };
            let amounts: Vec3 = std::array::from_fn(|k| {
                let values = record(&negative, k);
                values.iter().sum::<f64>() / values.len() as f64
            });

            // What the published figure becomes on a square: by
            // Selwyn's law, and through the dye clouds
            let published =
                |k: usize| grain.sigma[k].eval(amounts[k], Edge::Hold);
            let law = |side_um: f64| aperture_area().sqrt() / side_um;

            for box_px in [1, 2, 4, 8, 16, 32] {
                let averaged = negative.downsample(box_px);
                let side = box_px as f64 * pixel_um;

                for k in 0..3 {
                    let rms = deviation(&record(&averaged, k));
                    let model = published(k) * grain.square_rms(side);

                    row!(
                        selwyn,
                        id,
                        pixel_um,
                        box_px,
                        side,
                        RECORDS[k],
                        rms,
                        published(k) * law(side),
                        model,
                        rms / model,
                    );
                }
            }

            // The spectrum a slit scan reads, on the pixels that
            // resolve the clouds: every stock has the same, so one
            // stock, and a few patterns of its grain
            if pixel_um != 6.0 && id == GRAIN_FIELDS[1] {
                let heights: Vec3 = std::array::from_fn(|k| {
                    published(k).powi(2) * aperture_area()
                        / grain.aperture_reading()
                });

                scans.push(slit_spectrum(&negative, pixel_um, heights));
                for seed in 1..SCANS {
                    let Some((negative, _)) =
                        grain_field(bench, id, pixel_um, 0.0, seed)
                    else {
                        continue;
                    };
                    scans.push(slit_spectrum(&negative, pixel_um, heights));
                }
                clouds = Some(grain.clone());
            }

            if pixel_um != 6.0 {
                continue;
            }

            for k in 0..3 {
                row!(
                    rendered,
                    id,
                    pixel_um,
                    RECORDS[k],
                    amounts[k],
                    deviation(&record(&negative, k)),
                    published(k) * grain.square_rms(pixel_um),
                );
            }

            // The print, with the negative's grain alone and with its own
            let with_print_grain =
                grain_field(bench, id, pixel_um, 1.0, 0).map(|pair| pair.1);
            let prints =
                [(0.0, Some(&print)), (1.0, with_print_grain.as_ref())];

            for (print_grain, image) in prints {
                let Some(image) = image else {
                    continue;
                };
                let luminance: Vec<f64> = image
                    .pixels
                    .iter()
                    .map(|p| {
                        let linear =
                            p.map(|v| display.encoding.decode(v as f64) as f32);
                        bench.luminance(linear)
                    })
                    .collect();
                let mean =
                    luminance.iter().sum::<f64>() / luminance.len() as f64;
                let density: Vec<f64> =
                    luminance.iter().map(|y| -y.log10()).collect();
                let [r, g, b] =
                    [0, 1, 2].map(|k| 255.0 * deviation(&record(image, k)));

                row!(
                    printed,
                    id,
                    pixel_um,
                    print_grain,
                    mean,
                    deviation(&luminance) / mean,
                    deviation(&density),
                    r,
                    g,
                    b,
                );
            }

            for y in 0..CROP {
                for x in 0..CROP {
                    let [r, g, b] = print.pixels[y * FIELD + x];
                    row!(field, id, y, x, r, g, b);
                }
            }
        }
    }

    // ----------------------------------------------------------------
    // From the aperture to any square
    // ----------------------------------------------------------------

    if let Some(grain) = clouds {
        for step in 0..=120 {
            let side = 10f64.powf(step as f64 * 0.025);
            let law = aperture_area().sqrt() / side;

            row!(aperture, side, law, grain.square_rms(side));
        }

        // ------------------------------------------------------------
        // The spectrum
        // ------------------------------------------------------------

        let lens = Lens::SCANNER;
        for band in 0..scans[0].len() {
            let cycles_per_mm = scans[0][band].0;
            let measured = scans.iter().map(|scan| scan[band].1).sum::<f64>()
                / scans.len() as f64;

            let model = grain.spectrum(cycles_per_mm);
            let [single, cluster] = grain
                .clouds
                .map(|cloud| cloud.share * cloud.power(cycles_per_mm));
            let passed = lens.mtf(1, cycles_per_mm).powi(2);

            row!(
                spectrum,
                cycles_per_mm,
                model,
                single,
                cluster,
                measured,
                passed,
                model * passed,
            );
        }
    }

    rendered.save();
    printed.save();
    field.save();
    selwyn.save();
    aperture.save();
    spectrum.save();
}

/// Grain patterns the measured spectrum is the mean of.
const SCANS: u32 = 5;

/// Width of a band of the measured spectrum, cycles/mm.
const BAND: f64 = 8.0;

/// The highest frequency of the measured spectrum, cycles/mm.
const SPECTRUM_TOP: f64 = 200.0;

/// The noise power spectrum of a square `field` as a slit scan
/// measures it, relative to `heights`, the `W(0)` of each record in
/// (dye amount · µm)²: band centre in cycles/mm, and the mean over
/// the band's frequencies, the records and both directions.
///
/// A slit as long as the field and a pixel wide reads the profile
/// along the scan; the power of its Fourier components, times the
/// slit's length, is a section of the field's spectrum through
/// `sinc²` of the slit's width, which is divided out.
fn slit_spectrum(
    field: &Image,
    pixel_um: f64,
    heights: Vec3,
) -> Vec<(f64, f64)> {
    let side = field.width;
    let length_um = side as f64 * pixel_um;

    // Profiles along x and along y, per record, about their means
    let mut profiles: Vec<(usize, Vec<f64>)> = Vec::new();
    for k in 0..3 {
        for along_x in [true, false] {
            let mut profile: Vec<f64> = (0..side)
                .map(|i| {
                    (0..side)
                        .map(|j| {
                            let (x, y) = if along_x { (i, j) } else { (j, i) };
                            field.pixels[y * side + x][k] as f64
                        })
                        .sum::<f64>()
                        / side as f64
                })
                .collect();

            let mean = profile.iter().sum::<f64>() / side as f64;
            profile.iter_mut().for_each(|v| *v -= mean);
            profiles.push((k, profile));
        }
    }

    // Component `n` is `n` cycles per field. A Hann window keeps the
    // strong low frequencies from leaking into the weak high ones
    let window: Vec<f64> = (0..side)
        .map(|i| {
            let turn = (i as f64 + 0.5) / side as f64;
            0.5 - 0.5 * (std::f64::consts::TAU * turn).cos()
        })
        .collect();
    let gain: f64 = window.iter().map(|w| w * w).sum();

    let power = |profile: &[f64], n: usize| {
        let (mut re, mut im) = (0.0, 0.0);
        for (i, v) in profile.iter().enumerate() {
            let angle =
                std::f64::consts::TAU * ((n * i) % side) as f64 / side as f64;
            re += window[i] * v * angle.cos();
            im += window[i] * v * angle.sin();
        }

        (re * re + im * im) * pixel_um / gain
    };

    let per_band = (BAND * length_um * 1e-3).round().max(1.0) as usize;
    let bands = (SPECTRUM_TOP / BAND) as usize;
    (0..bands)
        .map(|band| {
            let components = 1 + band * per_band..=(band + 1) * per_band;
            let frequency = |n: usize| n as f64 / (length_um * 1e-3);

            let mut sum = 0.0;
            for n in components.clone() {
                let phase =
                    std::f64::consts::PI * frequency(n) * pixel_um * 1e-3;
                let slit = (phase.sin() / phase).powi(2);

                for (k, profile) in &profiles {
                    sum += power(profile, n) * length_um / (slit * heights[*k]);
                }
            }

            let centre = 0.5
                * (frequency(*components.start())
                    + frequency(*components.end()));
            (centre, sum / (per_band * profiles.len()) as f64)
        })
        .collect()
}

// ---------------------------------------------------------------------
// H3. Edges and the rendered MTF
// ---------------------------------------------------------------------

/// Stocks whose sharpness is measured on renders.
const SHARPNESS_STOCKS: [&str; 2] =
    ["kodak_vision3_250d_5207", "kodak_portra_400"];

/// Film per pixel in the sharpness renders, µm: fine enough to sample
/// the narrowest scatter lobe.
const FINE_UM: f64 = 0.5;

/// Width of the sharpness renders, pixels: 4.096 mm of film.
const SWEEP: usize = 8192;

/// Film left out at each end of a render, µm: the blurs repeat the
/// edge pixels there.
const MARGIN_UM: f64 = 400.0;

/// Modulations of the sine exposures: nearly linear, and strong.
/// Kodak does not publish the modulation of its MTF test in the
/// sheets read: these are choices.
const MODULATIONS: [f64; 2] = [0.1, 0.6];

/// Scatter and development of `id` at [`FINE_UM`] per pixel, with
/// grain and halation off.
fn sharpness_plan(bench: &Bench, id: &str, adjacency: f64) -> Option<Plan> {
    let mut recipe = Recipe::new(id, PRINT_FILM);
    recipe.film.grain = 0.0;
    recipe.film.halation = 0.0;
    recipe.film.adjacency = adjacency;
    recipe.film.format = format_for(SWEEP, FINE_UM);

    bench.plan(&recipe, &bench.srgb, SWEEP, 4)
}

/// Expose a neutral pattern that varies along x only and develop it:
/// per pixel of the middle row, the scattered exposure and the dye
/// amounts of the three records.
fn develop_pattern(
    plan: &Plan,
    exposure: impl Fn(f64) -> f64 + Sync,
) -> (Vec<Vec3>, Vec<Vec3>) {
    let pattern = Image::from_fn(SWEEP, 4, |x, _| {
        [exposure(x as f64 * FINE_UM) as f32; 3]
    });
    let scattered = render::scatter(plan, pattern);
    let developed = render::develop(plan, scattered.clone());

    let middle = |image: &Image| -> Vec<Vec3> {
        image.pixels[SWEEP..2 * SWEEP]
            .iter()
            .map(|&p| wide(p))
            .collect()
    };
    (middle(&scattered), middle(&developed))
}

/// Edges and sine waves through the scatter and development stages.
///
/// - `h_edge.csv`: a neutral step from one stop under to one stop
///   over an 18 % gray: exposure after scatter and the dye amounts
///   with and without development adjacency, across the edge.
/// - `h_edge_summary.csv`: the overshoot and undershoot of each
///   record as a share of the step in dye amount.
/// - `h_mtf_rendered.csv`: the MTF measured on rendered sine
///   exposures, the way a datasheet measures it: dye amounts are
///   taken back to effective exposure through the film's own neutral
///   curve and the modulation of its fundamental is divided by the
///   modulation exposed. Next to it the fitted model and the
///   published curve. This closes the loop published MTF → fit →
///   pipeline → measured MTF.
fn edges_and_mtf(bench: &Bench) {
    let mut edge = bench.csv(
        "h_edge.csv",
        &[
            "stock",
            "record",
            "x_um",
            "exposure",
            "scattered",
            "amount",
            "amount_no_adjacency",
        ],
    );
    let mut summary = bench.csv(
        "h_edge_summary.csv",
        &[
            "stock",
            "record",
            "amount_low",
            "amount_high",
            "overshoot",
            "undershoot",
        ],
    );
    let mut measured = bench.csv(
        "h_mtf_rendered.csv",
        &[
            "stock",
            "record",
            "cycles_per_mm",
            "published",
            "model",
            "rendered_10",
            "rendered_60",
        ],
    );

    let length_um = SWEEP as f64 * FINE_UM;

    for id in SHARPNESS_STOCKS {
        let Some((stock, film)) = bench.stock(id) else {
            continue;
        };
        let (Some(plan), Some(plain)) = (
            sharpness_plan(bench, id, 1.0),
            sharpness_plan(bench, id, 0.0),
        ) else {
            continue;
        };
        let Ok(Some(sharpness)) = sharpness_of(&bench.library, &stock) else {
            bench.skip(&format!("sharpness of {id}"), "no MTF");
            continue;
        };

        // ------------------------------------------------------------
        // A step edge in the middle of the frame
        // ------------------------------------------------------------

        let step = |x_um: f64| match x_um < length_um / 2.0 {
            true => 0.09,
            false => 0.36,
        };
        let (scattered, amounts) = develop_pattern(&plan, step);
        let (_, without) = develop_pattern(&plain, step);

        // Every other pixel, 500 µm either side of the edge
        let centre = SWEEP / 2;
        let reach = (500.0 / FINE_UM) as usize;
        for k in 0..3 {
            for x in (centre - reach..centre + reach).step_by(2) {
                let x_um = x as f64 * FINE_UM;
                row!(
                    edge,
                    id,
                    RECORDS[k],
                    x_um - length_um / 2.0,
                    step(x_um),
                    scattered[x][k],
                    amounts[x][k],
                    without[x][k],
                );
            }

            // Plateaus are the amounts far from the edge
            let margin = (MARGIN_UM / FINE_UM) as usize;
            let (low, high) = (amounts[margin][k], amounts[SWEEP - margin][k]);
            let column = |range: std::ops::Range<usize>| {
                amounts[range].iter().map(move |a| a[k])
            };
            let peak = column(centre..SWEEP - margin).fold(f64::MIN, f64::max);
            let dip = column(margin..centre).fold(f64::MAX, f64::min);

            row!(
                summary,
                id,
                RECORDS[k],
                low,
                high,
                (peak - high) / (high - low),
                (low - dip) / (high - low),
            );
        }

        // ------------------------------------------------------------
        // Sine exposures, 2 to 100 cycles/mm
        // ------------------------------------------------------------

        for step in 0..=17 {
            let cycles_per_mm = 2.0 * 10f64.powf(step as f64 / 10.0);
            let phase =
                |x_um: f64| std::f64::consts::TAU * cycles_per_mm * x_um * 1e-3;

            let response: Vec<Vec3> = MODULATIONS
                .iter()
                .map(|&modulation| {
                    let (_, amounts) = develop_pattern(&plan, |x_um| {
                        0.18 * (1.0 + modulation * phase(x_um).sin())
                    });

                    std::array::from_fn(|k| {
                        // Dye amount → the exposure that develops it
                        let effective = |amount: f64| {
                            10f64.powf(exposure_of(&film.curves[k], amount))
                        };
                        let margin = (MARGIN_UM / FINE_UM) as usize;
                        let (rows, values): (Vec<Vec<f64>>, Vec<f64>) = (margin
                            ..SWEEP - margin)
                            .map(|x| {
                                let at = phase(x as f64 * FINE_UM);
                                (
                                    vec![1.0, at.sin(), at.cos()],
                                    effective(amounts[x][k]),
                                )
                            })
                            .unzip();

                        // Mean and fundamental by least squares
                        let fit = least_squares(&rows, &values)
                            .expect("a sine over many cycles");
                        fit[1].hypot(fit[2]) / fit[0] / modulation
                    })
                })
                .collect();

            for k in 0..3 {
                let published = stock.mtf.as_ref().and_then(|mtf| {
                    let curve = &mtf[k];
                    (curve.lo()..=curve.hi())
                        .contains(&cycles_per_mm)
                        .then(|| curve.eval(cycles_per_mm, Edge::Hold) / 100.0)
                });

                row!(
                    measured,
                    id,
                    RECORDS[k],
                    cycles_per_mm,
                    published,
                    sharpness[k].mtf(cycles_per_mm),
                    response[0][k],
                    response[1][k],
                );
            }
        }
    }

    edge.save();
    summary.save();
    measured.save();
}
