//! Observer, illuminants and RGB colour spaces.

use crate::math::{IDENTITY, Mat3, Vec3, inverse, mul_mat, mul_vec};
use crate::spectrum::{Edge, Spectrum};
use crate::{Error, Library};

// ---------------------------------------------------------------------
// Observer
// ---------------------------------------------------------------------

/// A standard observer: three colour-matching functions.
#[derive(Clone, Debug)]
pub struct Observer {
    /// x̄, ȳ, z̄ on the engine grid.
    pub cmf: [Spectrum; 3],
}

impl Observer {
    /// The CIE 1931 2° standard observer.
    pub fn cie_1931(library: &Library) -> Result<Self, Error> {
        let table = library.reference("cie_1931_2deg.csv")?;
        let cmf = table
            .curves(["x_bar", "y_bar", "z_bar"])?
            .map(|curve| curve.spectrum(Edge::Zero));

        Ok(Self { cmf })
    }

    /// Tristimulus of a light, in the units of its spectrum.
    pub fn xyz(&self, light: &Spectrum) -> Vec3 {
        self.cmf.each_ref().map(|cmf| cmf.dot(light))
    }

    /// Tristimulus of `light` scaled so that `white` has Y = 1.
    pub fn xyz_relative(&self, light: &Spectrum, white: &Spectrum) -> Vec3 {
        let scale = 1.0 / self.cmf[1].dot(white);
        self.xyz(light).map(|v| v * scale)
    }
}

/// CIE xy chromaticity of a tristimulus.
pub fn chromaticity(xyz: Vec3) -> [f64; 2] {
    let sum = xyz[0] + xyz[1] + xyz[2];
    [xyz[0] / sum, xyz[1] / sum]
}

/// Tristimulus with Y = 1 at chromaticity `xy`.
pub fn xyz_from_xy(xy: [f64; 2]) -> Vec3 {
    [xy[0] / xy[1], 1.0, (1.0 - xy[0] - xy[1]) / xy[1]]
}

// ---------------------------------------------------------------------
// Illuminants
// ---------------------------------------------------------------------

/// A light source, by name or temperature.
///
/// Parsed from the strings presets use: `"d55"`, `"d65"`, `"a"`, `"e"`,
/// `"3200k"` (black body), `"d:5600"` (CIE daylight of that correlated
/// colour temperature) or the file stem of a single-column reference
/// table, e.g. `"xenon"` for `reference/xenon.csv`.
#[derive(Clone, Debug, PartialEq)]
pub enum Illuminant {
    /// Equal energy.
    E,
    /// Black body radiator, kelvin.
    Planck(f64),
    /// CIE daylight phase, correlated colour temperature in kelvin.
    Daylight(f64),
    /// `reference/<file>.csv`, column `power`.
    Table(String),
}

impl Illuminant {
    /// Parse the preset spelling. See the type docs.
    pub fn parse(text: &str) -> Self {
        let lower = text.trim().to_ascii_lowercase();
        let number = |s: &str| s.parse::<f64>().ok();

        if lower == "e" {
            return Self::E;
        }
        if lower == "a" {
            // CIE A is a Planckian radiator at 2856 K (ITS-90: 2855.5)
            return Self::Planck(2855.5);
        }
        if let Some(kelvin) = lower.strip_suffix('k').and_then(number) {
            return Self::Planck(kelvin);
        }
        if let Some(kelvin) = lower.strip_prefix("d:").and_then(number) {
            return Self::Daylight(kelvin);
        }
        if let Some(hundreds) = lower.strip_prefix('d').and_then(number) {
            // D65 is 6500 K on the 1931 scale: c2 has changed since
            return Self::Daylight(hundreds * 100.0 * 1.4388 / 1.4380);
        }

        Self::Table(lower)
    }

    /// Spectral power distribution, arbitrary scale.
    pub fn spectrum(&self, library: &Library) -> Result<Spectrum, Error> {
        match self {
            Self::E => Ok(Spectrum::ONE),
            Self::Planck(kelvin) => Ok(Spectrum::planck(*kelvin)),
            Self::Daylight(kelvin) => daylight(library, *kelvin),
            Self::Table(name) => {
                let table = library.reference(&format!("{name}.csv"))?;
                Ok(table.curve("power")?.spectrum(Edge::Hold))
            }
        }
    }
}

/// CIE daylight phase from its three components (CIE 15:2018, 4.1.2).
fn daylight(library: &Library, kelvin: f64) -> Result<Spectrum, Error> {
    if !(4000.0..=25000.0).contains(&kelvin) {
        return Err(Error::Unsupported(format!(
            "CIE daylight is defined for 4000–25000 K, not {kelvin} K"
        )));
    }

    let t = kelvin;
    let x = if t <= 7000.0 {
        -4.6070e9 / t.powi(3) + 2.9678e6 / t.powi(2) + 0.09911e3 / t + 0.244063
    } else {
        -2.0064e9 / t.powi(3) + 1.9018e6 / t.powi(2) + 0.24748e3 / t + 0.237040
    };
    let y = -3.0 * x * x + 2.870 * x - 0.275;

    let m = 0.0241 + 0.2562 * x - 0.7341 * y;
    let m1 = (-1.3515 - 1.7703 * x + 5.9114 * y) / m;
    let m2 = (0.0300 - 31.4424 * x + 30.0717 * y) / m;

    let table = library.reference("cie_daylight_components.csv")?;
    let [s0, s1, s2] = table
        .curves(["s0", "s1", "s2"])?
        .map(|c| c.spectrum(Edge::Hold));

    Ok(s0 + s1 * m1 + s2 * m2)
}

// ---------------------------------------------------------------------
// Chromatic adaptation
// ---------------------------------------------------------------------

/// Bradford cone response matrix.
const BRADFORD: Mat3 = [
    [0.8951, 0.2664, -0.1614],
    [-0.7502, 1.7135, 0.0367],
    [0.0389, -0.0685, 1.0296],
];

/// Linear Bradford adaptation of XYZ from white `from` to white `to`.
pub fn adaptation(from: Vec3, to: Vec3) -> Mat3 {
    let cone_from = mul_vec(&BRADFORD, from);
    let cone_to = mul_vec(&BRADFORD, to);

    let mut scale = IDENTITY;
    for i in 0..3 {
        scale[i][i] = cone_to[i] / cone_from[i];
    }

    mul_mat(&inverse(&BRADFORD), &mul_mat(&scale, &BRADFORD))
}

// ---------------------------------------------------------------------
// RGB colour spaces
// ---------------------------------------------------------------------

/// How an RGB space encodes linear light into code values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Encoding {
    /// Code value = linear light.
    Linear,
    /// IEC 61966-2-1 piecewise sRGB curve.
    Srgb,
    /// Pure power law with this display gamma.
    Gamma(f64),
}

impl Encoding {
    /// Code value → linear light.
    pub fn decode(self, v: f64) -> f64 {
        match self {
            Self::Linear => v,
            Self::Srgb if v <= 0.04045 => v / 12.92,
            Self::Srgb => ((v + 0.055) / 1.055).powf(2.4),
            Self::Gamma(gamma) => v.max(0.0).powf(gamma),
        }
    }

    /// Linear light → code value.
    pub fn encode(self, v: f64) -> f64 {
        match self {
            Self::Linear => v,
            Self::Srgb if v <= 0.0031308 => v * 12.92,
            Self::Srgb => 1.055 * v.powf(1.0 / 2.4) - 0.055,
            Self::Gamma(gamma) => v.max(0.0).powf(1.0 / gamma),
        }
    }
}

/// An RGB colour space: primaries, white and encoding.
#[derive(Clone, Debug, PartialEq)]
pub struct RgbSpace {
    /// Preset spelling, e.g. `"srgb"`.
    pub name: &'static str,
    /// Linear RGB → XYZ, white at Y = 1.
    pub to_xyz: Mat3,
    /// XYZ → linear RGB.
    pub from_xyz: Mat3,
    /// Tristimulus of RGB = (1, 1, 1).
    pub white: Vec3,
    /// Encoding of the space's code values.
    pub encoding: Encoding,
}

/// xy chromaticities of the whites used below.
const D65: [f64; 2] = [0.3127, 0.3290];
const D50: [f64; 2] = [0.3457, 0.3585];
const ACES_WHITE: [f64; 2] = [0.32168, 0.33767];
const DCI_WHITE: [f64; 2] = [0.314, 0.351];

/// `(name, primaries, white, encoding)` of every space [`RgbSpace::parse`]
/// knows. A `linear-` prefix on a name selects the same primaries
/// without the encoding.
const SPACES: &[(&str, [[f64; 2]; 3], [f64; 2], Encoding)] = &[
    (
        "srgb",
        [[0.64, 0.33], [0.30, 0.60], [0.15, 0.06]],
        D65,
        Encoding::Srgb,
    ),
    (
        "rec709",
        [[0.64, 0.33], [0.30, 0.60], [0.15, 0.06]],
        D65,
        Encoding::Gamma(2.4),
    ),
    (
        "display-p3",
        [[0.680, 0.320], [0.265, 0.690], [0.150, 0.060]],
        D65,
        Encoding::Srgb,
    ),
    (
        "dci-p3",
        [[0.680, 0.320], [0.265, 0.690], [0.150, 0.060]],
        DCI_WHITE,
        Encoding::Gamma(2.6),
    ),
    (
        "rec2020",
        [[0.708, 0.292], [0.170, 0.797], [0.131, 0.046]],
        D65,
        Encoding::Gamma(2.4),
    ),
    (
        "adobe-rgb",
        [[0.64, 0.33], [0.21, 0.71], [0.15, 0.06]],
        D65,
        Encoding::Gamma(563.0 / 256.0),
    ),
    (
        "prophoto",
        [
            [0.734699, 0.265301],
            [0.159597, 0.840403],
            [0.036598, 0.000105],
        ],
        D50,
        Encoding::Gamma(1.8),
    ),
    (
        "acescg",
        [[0.713, 0.293], [0.165, 0.830], [0.128, 0.044]],
        ACES_WHITE,
        Encoding::Linear,
    ),
    (
        "aces2065-1",
        [[0.7347, 0.2653], [0.0, 1.0], [0.0001, -0.0770]],
        ACES_WHITE,
        Encoding::Linear,
    ),
];

impl RgbSpace {
    /// Preset spellings of the spaces [`RgbSpace::parse`] knows,
    /// without their `linear-` forms.
    pub fn names() -> impl Iterator<Item = &'static str> {
        SPACES.iter().map(|space| space.0)
    }

    /// Look a space up by its preset spelling.
    ///
    /// `"srgb"`, `"rec709"`, `"display-p3"`, `"dci-p3"`, `"rec2020"`,
    /// `"adobe-rgb"`, `"prophoto"`, `"acescg"`, `"aces2065-1"`, each
    /// also as `"linear-<name>"`.
    pub fn parse(text: &str) -> Result<Self, Error> {
        let lower = text.trim().to_ascii_lowercase();
        let (name, linear) = match lower.strip_prefix("linear-") {
            Some(rest) => (rest, true),
            None => (lower.as_str(), false),
        };

        let &(name, primaries, white, encoding) = SPACES
            .iter()
            .find(|space| space.0 == name)
            .ok_or_else(|| Error::Unknown {
                kind: "colour space",
                name: text.to_owned(),
            })?;

        let encoding = if linear { Encoding::Linear } else { encoding };
        Ok(Self::new(name, primaries, white, encoding))
    }

    /// Derive the matrices from primaries and white chromaticities.
    fn new(
        name: &'static str,
        primaries: [[f64; 2]; 3],
        white: [f64; 2],
        encoding: Encoding,
    ) -> Self {
        let white = xyz_from_xy(white);

        // Columns are the primaries' XYZ at unit luminance, scaled so
        // that they sum to the white
        let columns = primaries.map(xyz_from_xy);
        let unscaled: Mat3 =
            std::array::from_fn(|i| std::array::from_fn(|j| columns[j][i]));
        let scale = mul_vec(&inverse(&unscaled), white);

        let to_xyz: Mat3 = std::array::from_fn(|i| {
            std::array::from_fn(|j| unscaled[i][j] * scale[j])
        });

        Self {
            name,
            from_xyz: inverse(&to_xyz),
            to_xyz,
            white,
            encoding,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tolerance: f64) -> bool {
        (a - b).abs() < tolerance
    }

    #[test]
    fn d65_has_its_chromaticity() {
        let library = Library::Embedded;
        let observer = Observer::cie_1931(&library).unwrap();
        let d65 = Illuminant::parse("d65").spectrum(&library).unwrap();

        let [x, y] = chromaticity(observer.xyz(&d65));

        // 5 nm sums from 360 nm, against the 1 nm definition
        assert!(close(x, 0.3127, 3e-4), "x = {x}");
        assert!(close(y, 0.3290, 3e-4), "y = {y}");
    }

    #[test]
    fn computed_d50_matches_the_tabulated_one() {
        let library = Library::Embedded;
        let computed = Illuminant::parse("d50").spectrum(&library).unwrap();
        let tabulated = Illuminant::parse("cie_illuminant_d50")
            .spectrum(&library)
            .unwrap();

        // Both are normalized to 100 at 560 nm
        let scale = tabulated[40] / computed[40];
        for i in 0..crate::spectrum::BANDS {
            assert!(close(computed[i] * scale, tabulated[i], 0.05));
        }
    }

    #[test]
    fn srgb_matrix_is_the_standard_one() {
        let srgb = RgbSpace::parse("srgb").unwrap();

        assert!(close(srgb.to_xyz[0][0], 0.4124, 1e-4));
        assert!(close(srgb.to_xyz[1][1], 0.7152, 1e-4));
        assert!(close(srgb.to_xyz[2][2], 0.9505, 1e-4));
        assert_eq!(
            RgbSpace::parse("linear-srgb").unwrap().encoding,
            Encoding::Linear
        );
    }

    #[test]
    fn transfer_round_trips() {
        for encoding in [Encoding::Srgb, Encoding::Gamma(2.4), Encoding::Linear]
        {
            for v in [0.0, 0.001, 0.18, 0.5, 1.0] {
                assert!(close(encoding.decode(encoding.encode(v)), v, 1e-12));
            }
        }
    }

    #[test]
    fn adaptation_maps_white_to_white() {
        let from = xyz_from_xy(D65);
        let to = xyz_from_xy(D50);
        let adapted = mul_vec(&adaptation(from, to), from);

        for i in 0..3 {
            assert!(close(adapted[i], to[i], 1e-12));
        }
    }
}
