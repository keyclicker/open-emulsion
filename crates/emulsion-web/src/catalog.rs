//! What a page can choose from: looks, stocks, formats, colour spaces.

use emulsion_core::colorimetry::{Encoding, RgbSpace};
use emulsion_core::recipe::{FORMATS, Format};
use emulsion_core::stock::{Kind, Stock};
use emulsion_core::{Library, Recipe};
use serde::Serialize;

use crate::Error;

/// The least a recipe may say: every other field takes its default.
const MINIMAL: &str = "name = \"\"\n[film]\nstock = \"\"\n";

/// Everything the library offers, as the page lists it.
#[derive(Serialize)]
pub struct Catalog {
    /// The looks of `presets/`.
    pub presets: Vec<Preset>,
    /// Every stock the model can use.
    pub stocks: Vec<StockEntry>,
    /// The frame formats recipes can name.
    pub formats: Vec<FormatEntry>,
    /// Colour spaces an input file may be in.
    pub spaces: Vec<SpaceEntry>,
    /// A recipe naming no film, every field at its default: what "as
    /// the data says" is, field by field.
    pub defaults: Recipe,
}

/// One look.
#[derive(Serialize)]
pub struct Preset {
    /// File stem: what `--preset` takes.
    pub id: String,
    pub name: String,
    pub description: String,
}

/// One stock.
#[derive(Serialize)]
pub struct StockEntry {
    pub id: String,
    pub name: String,
    /// `"negative"`, `"print_film"`, `"paper"` or `"intermediate"`.
    pub kind: &'static str,
}

/// One spelling of a colour space.
#[derive(Serialize)]
pub struct SpaceEntry {
    /// What `--input-space` takes, e.g. `linear-rec2020`.
    pub name: String,
    /// Whether code values are linear light: scene-referred input.
    pub linear: bool,
}

/// One frame format.
#[derive(Serialize)]
pub struct FormatEntry {
    pub name: &'static str,
    pub width_mm: f64,
    pub height_mm: f64,
}

impl Catalog {
    /// List `library`.
    pub fn new(library: &Library) -> Result<Self, Error> {
        let presets = library
            .list("presets")
            .into_iter()
            .map(|id| {
                let recipe = Recipe::preset(library, &id)?;

                Ok(Preset {
                    id,
                    name: recipe.name,
                    description: recipe.description,
                })
            })
            .collect::<Result<_, Error>>()?;

        let stocks = library
            .stock_ids()
            .into_iter()
            .map(|id| stock(library, id))
            .collect::<Result<_, Error>>()?;

        Ok(Self {
            presets,
            stocks,
            formats: FORMATS.iter().map(format).collect(),
            spaces: spaces()?,
            defaults: Recipe::parse("defaults", MINIMAL)?,
        })
    }
}

/// A stock's entry.
fn stock(library: &Library, id: String) -> Result<StockEntry, Error> {
    let meta = Stock::load(library, &id)?.meta;

    Ok(StockEntry {
        id,
        name: meta.name,
        kind: match meta.kind {
            Kind::Negative => "negative",
            Kind::PrintFilm => "print_film",
            Kind::Paper => "paper",
            Kind::Intermediate => "intermediate",
        },
    })
}

/// Every spelling of every colour space: each as it encodes, and as
/// `linear-<name>` if that is not already linear.
fn spaces() -> Result<Vec<SpaceEntry>, Error> {
    let mut entries = Vec::new();

    for name in RgbSpace::names() {
        let linear = RgbSpace::parse(name)?.encoding == Encoding::Linear;
        entries.push(SpaceEntry {
            name: name.to_owned(),
            linear,
        });

        if !linear {
            entries.push(SpaceEntry {
                name: format!("linear-{name}"),
                linear: true,
            });
        }
    }

    Ok(entries)
}

/// A format's entry.
fn format(format: &Format) -> FormatEntry {
    FormatEntry {
        name: format.name,
        width_mm: format.width_mm,
        height_mm: format.height_mm,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every preset and stock of the library is listed, and the
    /// defaults are the recipe format's own.
    #[test]
    fn lists_the_library() {
        let library = Library::Embedded;
        let catalog = Catalog::new(&library).unwrap();

        assert_eq!(catalog.presets.len(), library.list("presets").len());
        assert_eq!(catalog.stocks.len(), library.stock_ids().len());

        let linear = |name: &str| {
            let named = |space: &&SpaceEntry| space.name == name;
            catalog.spaces.iter().find(named).map(|space| space.linear)
        };
        assert_eq!(linear("srgb"), Some(false));
        assert_eq!(linear("linear-srgb"), Some(true));
        assert_eq!(linear("acescg"), Some(true));
        assert_eq!(linear("linear-acescg"), None);

        let plain = Recipe::new("", "");
        assert_eq!(catalog.defaults.film, plain.film);
        assert_eq!(catalog.defaults.view, plain.view);
        assert_eq!(catalog.defaults.print.stock, "kodak_vision_2383");
    }

    /// A recipe survives the trip through JSON the page sends it on.
    #[test]
    fn recipes_survive_json() {
        let library = Library::Embedded;

        for id in library.list("presets") {
            let recipe = Recipe::preset(&library, &id).unwrap();
            let json = serde_json::to_string(&recipe).unwrap();

            assert_eq!(serde_json::from_str::<Recipe>(&json).unwrap(), recipe);
        }
    }
}
