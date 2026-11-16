//! Film stocks as published: `data/stocks/<id>/`.
//!
//! Nothing here is derived. [`Stock`] holds what the datasheet prints;
//! [`crate::film`] and [`crate::print`] turn it into a model.

use serde::Deserialize;

use crate::spectrum::Curve;
use crate::table::Table;
use crate::{Error, Library};

/// What a material is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Camera negative.
    Negative,
    /// Motion-picture print film, viewed by projection.
    PrintFilm,
    /// Colour paper, viewed by reflection.
    Paper,
    /// Duplicating film. Loaded, not yet used by the pipeline.
    Intermediate,
}

/// The light a camera film is balanced for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Balance {
    /// 5500 K daylight.
    Daylight,
    /// 3200 K tungsten.
    Tungsten,
}

/// `[base]`: the support.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Base {
    /// `acetate`, `polyester` or `rc_paper`.
    pub material: Option<String>,
    /// Thickness, µm.
    pub thickness_um: Option<f64>,
    /// `remjet`, `dye_layer` or `none`, if the datasheet says.
    pub antihalation: Option<String>,
}

/// `[curves]`: how the characteristic curves were measured.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct CurvesMeta {
    /// `status_m` or `status_a`.
    pub densitometry: Option<String>,
    /// `lux_seconds` or `relative`.
    pub axis: Option<String>,
    /// `transmission` (default) or `reflection`.
    pub mode: Option<String>,
    /// log10 exposure of a normally exposed 18 % gray card, where the
    /// datasheet marks it.
    pub gray_log_exposure: Option<f64>,
    /// Kodak's "Log H Ref", as printed.
    pub log_h_ref: Option<f64>,
    /// How far each record's curve is drawn from its true place along
    /// log exposure. Fuji draws print-film curves 1.0 apart "to avoid
    /// overlapping"; `curves.csv` keeps them as drawn.
    pub plotted_offset: Option<PerRecord>,
}

/// One number per record, written `{ r = .., g = .., b = .. }`.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub struct PerRecord {
    pub r: f64,
    pub g: f64,
    pub b: f64,
}

impl PerRecord {
    /// As an array in r, g, b order.
    pub fn array(self) -> [f64; 3] {
        [self.r, self.g, self.b]
    }
}

/// `[mtf]`: what kind of sharpness curve the datasheet plots.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct MtfMeta {
    /// `"ctf"` for a square-wave (contrast transfer) curve, as Fuji's
    /// motion-picture sheets plot; absent for a sine-wave MTF.
    pub kind: Option<String>,
}

impl MtfMeta {
    /// Whether the curve is the response to a square wave.
    pub fn square_wave(&self) -> bool {
        self.kind.as_deref() == Some("ctf")
    }
}

/// `[granularity]`: scalar grain figures.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct GranularityMeta {
    /// Diffuse rms granularity ×1000 (48 µm aperture).
    pub rms: Option<f64>,
}

/// `[normal_exposure]`: Kodak's "Judging Negative Exposures" table.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct NormalExposure {
    /// Range of red Status M density of a normally exposed gray card.
    pub gray_card_red_density: Option<[f64; 2]>,
}

/// `model.toml`: modelling choices that are not on the datasheet.
///
/// Kept apart from `stock.toml` so that file stays a transcript of the
/// publication. Everything here is an assumption and is documented as
/// one in `docs/papers`.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Model {
    /// Stock whose per-dye spectra stand in when the datasheet only
    /// plots D-min and a midscale neutral.
    pub dye_donor: Option<String>,
    /// Stock whose MTF stands in when the datasheet plots none.
    pub mtf_donor: Option<String>,
    /// Read the MTF figure's "R" curve as blue and its "B" as red:
    /// for a figure whose labels are judged to be swapped.
    #[serde(default)]
    pub mtf_swap_red_blue: bool,
    /// Antihalation type when the datasheet is silent.
    pub antihalation: Option<String>,
    /// Stock whose measured granularity curves stand in when the
    /// datasheet gives one number or a Print Grain Index.
    pub grain_donor: Option<String>,
    /// Visual diffuse rms granularity ×1000 at density 1.0 above
    /// D-min that the donor's curves are scaled to.
    pub grain_rms: Option<f64>,
}

/// `stock.toml`: identity and scalars of a stock.
#[derive(Clone, Debug, Deserialize)]
pub struct StockMeta {
    pub id: String,
    pub name: String,
    pub manufacturer: String,
    pub kind: Kind,
    pub process: Option<String>,
    pub balance: Option<Balance>,
    /// ISO speed or exposure index.
    pub speed: Option<f64>,
    #[serde(default)]
    pub base: Base,
    #[serde(default)]
    pub curves: CurvesMeta,
    #[serde(default)]
    pub mtf: MtfMeta,
    #[serde(default)]
    pub granularity: GranularityMeta,
    #[serde(default)]
    pub normal_exposure: NormalExposure,
}

/// A stock with all its published curves.
#[derive(Clone, Debug)]
pub struct Stock {
    pub meta: StockMeta,
    /// Modelling choices from `model.toml`, all unset if there is none.
    pub model: Model,
    /// log10 spectral sensitivity of the r, g, b records, each as the
    /// branches the datasheet plots (see [`Table::branches`]).
    pub sensitivity: [Vec<Curve>; 3],
    /// Spectral density of the cyan, magenta, yellow dyes, if plotted.
    pub dyes: Option<[Curve; 3]>,
    /// Spectral density of unexposed, processed film, if plotted.
    pub dmin: Option<Curve>,
    /// Spectral density of a midscale neutral, if plotted.
    pub midscale: Option<Curve>,
    /// Density of the r, g, b records against log10 exposure.
    pub curves: [Curve; 3],
    /// Response in percent against cycles/mm, per record.
    pub mtf: Option<[Curve; 3]>,
    /// rms granularity (σ_D · 1000) against log10 exposure, per record.
    pub granularity: Option<[Curve; 3]>,
    /// Density against the exposure axis of `granularity`, where the
    /// datasheet draws its own (cine films: a relative axis, read on
    /// other equipment than the characteristic curves).
    pub granularity_density: Option<[Curve; 3]>,
}

impl Stock {
    /// Load `stocks/<id>/` from the library.
    pub fn load(library: &Library, id: &str) -> Result<Self, Error> {
        let dir = format!("stocks/{id}");
        let toml_path = format!("{dir}/stock.toml");

        if !library.exists(&toml_path) {
            return Err(Error::Unknown {
                kind: "stock",
                name: id.to_owned(),
            });
        }

        let meta: StockMeta = toml::from_str(&library.read(&toml_path)?)
            .map_err(|e| Error::data(&toml_path, e.to_string()))?;

        let model_path = format!("{dir}/model.toml");
        let model: Model = match library.exists(&model_path) {
            true => toml::from_str(&library.read(&model_path)?)
                .map_err(|e| Error::data(&model_path, e.to_string()))?,
            false => Model::default(),
        };

        let table = |file: &str| library.table(&format!("{dir}/{file}"));
        let optional = |file: &str| -> Result<Option<Table>, Error> {
            match library.exists(&format!("{dir}/{file}")) {
                true => table(file).map(Some),
                false => Ok(None),
            }
        };

        let dye_table = table("dye_density.csv")?;
        let dyes = match dye_table.has("cyan") {
            true => Some(dye_table.curves(["cyan", "magenta", "yellow"])?),
            false => None,
        };
        let column = |name: &str| dye_table.curve(name).ok();

        let sensitivity = table("sensitivity.csv")?;

        Ok(Self {
            sensitivity: [
                sensitivity.branches("r")?,
                sensitivity.branches("g")?,
                sensitivity.branches("b")?,
            ],
            dyes,
            dmin: column("dmin"),
            midscale: column("midscale"),
            curves: {
                // Put curves drawn apart back where they belong
                let drawn = table("curves.csv")?.curves(["r", "g", "b"])?;
                let offset =
                    meta.curves.plotted_offset.unwrap_or_default().array();

                std::array::from_fn(|k| Curve {
                    x: drawn[k].x.iter().map(|x| x - offset[k]).collect(),
                    y: drawn[k].y.clone(),
                })
            },
            mtf: optional("mtf.csv")?
                .map(|t| rgb_or_all(&t))
                .transpose()?
                .map(|[r, g, b]| match model.mtf_swap_red_blue {
                    true => [b, g, r],
                    false => [r, g, b],
                }),
            granularity: optional("granularity.csv")?
                .map(|t| t.curves(["r", "g", "b"]))
                .transpose()?,
            granularity_density: optional("granularity_density.csv")?
                .map(|t| t.curves(["r", "g", "b"]))
                .transpose()?,
            meta,
            model,
        })
    }
}

/// Columns `r, g, b`, or one column `all` used for every record.
fn rgb_or_all(table: &Table) -> Result<[Curve; 3], Error> {
    if table.has("all") {
        let all = table.curve("all")?;
        return Ok([all.clone(), all.clone(), all]);
    }

    table.curves(["r", "g", "b"])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_embedded_stock_loads() {
        let library = Library::Embedded;
        let ids = library.stock_ids();
        assert!(ids.contains(&"kodak_portra_400".to_owned()));

        for id in ids {
            let stock = Stock::load(&library, &id)
                .unwrap_or_else(|e| panic!("{id}: {e}"));
            assert_eq!(stock.meta.id, id);
        }
    }
}
