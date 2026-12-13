//! A look: which film, how it is exposed, printed or scanned, viewed.
//!
//! Recipes are what presets (`data/presets/*.toml`) hold and what the
//! command line edits. Every field has a default that means "as the
//! data says": a recipe naming only a film and a print stock is a
//! complete look.

use serde::{Deserialize, Serialize};

use crate::{Error, Library};

/// A complete look.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    /// Display name.
    pub name: String,
    /// One line on what the look is.
    #[serde(default)]
    pub description: String,
    /// The camera film and its exposure.
    pub film: FilmSettings,
    /// How the negative is seen: by a print stock or by a scanner.
    #[serde(default)]
    pub transfer: TransferSettings,
    /// The positive: a print film, a paper, or none.
    #[serde(default)]
    pub print: PrintSettings,
    /// How the positive is looked at.
    #[serde(default)]
    pub view: ViewSettings,
}

/// The camera film and its exposure.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FilmSettings {
    /// Stock id, e.g. `kodak_portra_400`.
    pub stock: String,
    /// Frame format: sets how many µm a pixel covers, and with it
    /// grain size, sharpness and halation radius. See [`Format`].
    #[serde(default = "default_format")]
    pub format: String,
    /// Exposure compensation in stops. 0 puts an 18 % gray where a
    /// meter would.
    #[serde(default)]
    pub exposure: f64,
    /// Scene light: `"balanced"` (whatever the film is balanced for)
    /// or an illuminant, e.g. `"d55"`, `"3200k"`. Shooting tungsten
    /// film under `"d55"` gives the blue cast it gives in life.
    #[serde(default = "default_light")]
    pub light: String,
    /// Filters on the lens, `+`-separated: Kodak Wratten numbers
    /// (`"85"`, `"85b"`, `"80a"`, `"81ef"`, `"2b"`), colour
    /// compensating filters (`"cc20m"`), or `"none"`. Exposure is
    /// metered through them. Tungsten film in daylight: light
    /// `"d55"`, filter `"85"`.
    #[serde(default = "default_filter")]
    pub filter: String,
    /// Grain amount: 0 off, 1 as published.
    #[serde(default = "one")]
    pub grain: f64,
    /// Size of the dye clouds grain is made of: 1 as modelled, 0 for
    /// grain with no structure of its own. Wider clouds make softer,
    /// clumpier grain; a large area reads as published either way.
    #[serde(default = "one")]
    pub grain_size: f64,
    /// Seed of the grain pattern.
    #[serde(default)]
    pub seed: u32,
    /// Halation amount: 0 off, 1 as modelled for the stock's base.
    #[serde(default = "one")]
    pub halation: f64,
    /// Antihalation protection: `"stock"` (as the film is made),
    /// `"remjet"`, `"dye_layer"` or `"none"`. A rem-jet film with its
    /// backing removed before exposure (`"none"`) halates freely.
    #[serde(default = "default_antihalation")]
    pub antihalation: String,
    /// Light scatter in the emulsion: 0 off, 1 as fitted to the MTF.
    #[serde(default = "one")]
    pub scatter: f64,
    /// Development adjacency (edge effects): 0 off, 1 as fitted to
    /// the MTF.
    #[serde(default = "one")]
    pub adjacency: f64,
    /// Share of the development inhibition that lands in the other
    /// two layers and raises colour saturation, 0–1. At 2/3 the
    /// inhibitor spreads evenly over the three records.
    #[serde(default = "default_interimage")]
    pub interimage: f64,
}

/// How the negative is seen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransferSettings {
    /// `"optical"`: printer light through the negative onto the print
    /// stock. `"scan"`: a scanner measures the negative and the print
    /// (if any) is exposed digitally, channel by channel.
    #[serde(default = "default_transfer")]
    pub kind: String,
    /// Optical: the printer's light. `"printer"` is the Bell & Howell
    /// additive lamphouse of SMPTE ST 2065-2, `"enlarger"` a 3000 K
    /// halogen lamp; or any illuminant.
    #[serde(default = "default_printer")]
    pub light: String,
    /// Scan: the scanner. `"status_m"`, `"apd"`, `"arriscan"`,
    /// `"scanity"`, or `"camera:<camera>:<backlight>"`.
    #[serde(default = "default_scanner")]
    pub scanner: String,
    /// The lens between negative and positive, which softens picture
    /// and grain alike. `"auto"`: a film scanner's for a scan, an
    /// enlarging lens for a print on paper, none for print film,
    /// which is contact printed. `"none"`: a perfect lens. Or the
    /// frequency on the film it passes at half contrast (MTF50) in
    /// cycles/mm: 43 is the film scanner.
    #[serde(default = "default_auto")]
    pub lens: String,
    /// Scan without a print: how density becomes a positive.
    /// `"gamma"` divides density over the film base by the film's
    /// mid-scale gamma, as Cineon-style scanning does: the film's toe
    /// and shoulder stay in the picture. `"exact"` inverts the whole
    /// neutral curve and returns scene exposure.
    #[serde(default = "default_inversion")]
    pub inversion: String,
}

/// The positive.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrintSettings {
    /// Stock id of a print film or paper, or `"none"`: then a scan is
    /// inverted to scene-linear values instead.
    #[serde(default = "default_print")]
    pub stock: String,
    /// Print exposure in stops. Positive prints darker.
    #[serde(default)]
    pub exposure: f64,
    /// Colour balance in printer points (0.025 log E each) of red,
    /// green, blue light. More light of a colour means less of it in
    /// the print.
    #[serde(default)]
    pub balance: [f64; 3],
    /// Scene reflectance that prints to the aim density. Labs time on
    /// Kodak's LAD patch, a 16 % gray.
    #[serde(default = "default_reference")]
    pub reference: f64,
    /// Visual density the reference prints to. 0 picks the stock's
    /// convention: 1.0 for print film (LAD), 0.75 for paper.
    #[serde(default)]
    pub density: f64,
    /// Grain of the print stock itself: 0 off, 1 as published.
    #[serde(default = "one")]
    pub grain: f64,
    /// Light scatter in the print stock: 0 off, 1 as fitted to its
    /// MTF.
    #[serde(default = "one")]
    pub scatter: f64,
}

/// How the positive is looked at.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ViewSettings {
    /// Viewing light: `"auto"` (xenon projection for print film, D50
    /// for paper) or an illuminant.
    #[serde(default = "default_auto")]
    pub light: String,
    /// Stray light as a fraction of white. SMPTE 196M allows 0.16 %
    /// to 0.25 % on a cinema screen; it is what limits film black.
    #[serde(default = "default_flare")]
    pub flare: f64,
    /// What maps to display white: `"base"` (clear film or paper
    /// white) or `"light"` (the open gate, the bare illuminant).
    #[serde(default = "default_white")]
    pub white: String,
}

fn one() -> f64 {
    1.0
}

fn default_format() -> String {
    "135".into()
}

fn default_light() -> String {
    "balanced".into()
}

fn default_interimage() -> f64 {
    2.0 / 3.0
}

fn default_filter() -> String {
    "none".into()
}

fn default_antihalation() -> String {
    "stock".into()
}

fn default_transfer() -> String {
    "optical".into()
}

fn default_printer() -> String {
    "printer".into()
}

fn default_scanner() -> String {
    "status_m".into()
}

fn default_inversion() -> String {
    "gamma".into()
}

fn default_print() -> String {
    "kodak_vision_2383".into()
}

fn default_reference() -> f64 {
    0.16
}

fn default_auto() -> String {
    "auto".into()
}

fn default_flare() -> f64 {
    0.002
}

fn default_white() -> String {
    "base".into()
}

impl Default for TransferSettings {
    fn default() -> Self {
        Self {
            kind: default_transfer(),
            light: default_printer(),
            scanner: default_scanner(),
            lens: default_auto(),
            inversion: default_inversion(),
        }
    }
}

impl Default for PrintSettings {
    fn default() -> Self {
        Self {
            stock: default_print(),
            exposure: 0.0,
            balance: [0.0; 3],
            reference: default_reference(),
            density: 0.0,
            grain: 1.0,
            scatter: 1.0,
        }
    }
}

impl Default for ViewSettings {
    fn default() -> Self {
        Self {
            light: default_auto(),
            flare: default_flare(),
            white: default_white(),
        }
    }
}

impl Recipe {
    /// The plainest look of a film: defaults everywhere.
    pub fn new(film: &str, print: &str) -> Self {
        Self {
            name: format!("{film} → {print}"),
            description: String::new(),
            film: FilmSettings {
                stock: film.to_owned(),
                format: default_format(),
                exposure: 0.0,
                light: default_light(),
                filter: default_filter(),
                grain: 1.0,
                grain_size: 1.0,
                seed: 0,
                halation: 1.0,
                antihalation: default_antihalation(),
                scatter: 1.0,
                adjacency: 1.0,
                interimage: default_interimage(),
            },
            transfer: TransferSettings::default(),
            print: PrintSettings {
                stock: print.to_owned(),
                ..PrintSettings::default()
            },
            view: ViewSettings::default(),
        }
    }

    /// Parse a preset file's text.
    pub fn parse(origin: &str, text: &str) -> Result<Self, Error> {
        toml::from_str(text).map_err(|e| Error::data(origin, e.to_string()))
    }

    /// Load `presets/<name>.toml` from the library.
    pub fn preset(library: &Library, name: &str) -> Result<Self, Error> {
        let path = format!("presets/{name}.toml");
        if !library.exists(&path) {
            return Err(Error::Unknown {
                kind: "preset",
                name: name.to_owned(),
            });
        }

        Self::parse(&path, &library.read(&path)?)
    }

    /// Serialize as preset text.
    pub fn to_toml(&self) -> String {
        toml::to_string_pretty(self).expect("recipes serialize")
    }
}

// ---------------------------------------------------------------------
// Formats
// ---------------------------------------------------------------------

/// A frame format: the image area on the film.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Format {
    /// Preset spelling.
    pub name: &'static str,
    /// Width of the image area, mm (the longer side).
    pub width_mm: f64,
    /// Height of the image area, mm.
    pub height_mm: f64,
}

/// Camera apertures of the formats recipes can name.
pub const FORMATS: &[Format] = &[
    Format {
        name: "super8",
        width_mm: 5.79,
        height_mm: 4.01,
    },
    Format {
        name: "16mm",
        width_mm: 10.26,
        height_mm: 7.49,
    },
    Format {
        name: "super16",
        width_mm: 12.52,
        height_mm: 7.41,
    },
    Format {
        name: "35mm-academy",
        width_mm: 21.95,
        height_mm: 16.00,
    },
    Format {
        name: "super35",
        width_mm: 24.89,
        height_mm: 18.66,
    },
    Format {
        name: "half-frame",
        width_mm: 24.0,
        height_mm: 18.0,
    },
    Format {
        name: "135",
        width_mm: 36.0,
        height_mm: 24.0,
    },
    Format {
        name: "vistavision",
        width_mm: 37.72,
        height_mm: 24.92,
    },
    Format {
        name: "65mm",
        width_mm: 52.48,
        height_mm: 23.01,
    },
    Format {
        name: "645",
        width_mm: 56.0,
        height_mm: 41.5,
    },
    Format {
        name: "6x6",
        width_mm: 56.0,
        height_mm: 56.0,
    },
    Format {
        name: "6x7",
        width_mm: 70.0,
        height_mm: 56.0,
    },
    Format {
        name: "imax",
        width_mm: 70.41,
        height_mm: 52.63,
    },
    Format {
        name: "4x5",
        width_mm: 120.0,
        height_mm: 95.0,
    },
    Format {
        name: "8x10",
        width_mm: 240.0,
        height_mm: 190.0,
    },
];

impl Format {
    /// Look a format up by name, or read a bare number as a frame
    /// width in mm.
    pub fn parse(text: &str) -> Result<Self, Error> {
        if let Some(format) = FORMATS.iter().find(|f| f.name == text) {
            return Ok(*format);
        }

        match text.parse::<f64>() {
            Ok(width_mm) if width_mm > 0.0 => Ok(Self {
                name: "custom",
                width_mm,
                height_mm: width_mm,
            }),
            _ => Err(Error::Unknown {
                kind: "format",
                name: text.to_owned(),
            }),
        }
    }

    /// µm of film one pixel covers, for an image `width × height` px
    /// filling the frame along its longer side.
    pub fn pixel_um(&self, width: usize, height: usize) -> f64 {
        self.width_mm.max(self.height_mm) * 1000.0 / width.max(height) as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minimal_recipe_gets_defaults() {
        let recipe = Recipe::parse(
            "test",
            "name = \"t\"\n[film]\nstock = \"kodak_portra_400\"\n",
        )
        .unwrap();

        assert_eq!(recipe.film.grain, 1.0);
        assert_eq!(recipe.print.stock, "kodak_vision_2383");
        assert_eq!(recipe.transfer.kind, "optical");

        // And survives a round trip
        let again = Recipe::parse("test", &recipe.to_toml()).unwrap();
        assert_eq!(again, recipe);
    }

    #[test]
    fn typos_are_rejected() {
        let text = "name = \"t\"\n[film]\nstock = \"x\"\ngrian = 2.0\n";
        assert!(Recipe::parse("test", text).is_err());
    }

    #[test]
    fn pixel_pitch_follows_the_long_side() {
        let format = Format::parse("135").unwrap();

        assert_eq!(format.pixel_um(6000, 4000), 6.0);
        assert_eq!(format.pixel_um(4000, 6000), 6.0);
        assert_eq!(Format::parse("70").unwrap().width_mm, 70.0);
    }
}
