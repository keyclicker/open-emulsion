//! Densitometry: integral densities through standard responsivities.
//!
//! A densitometer reports, per channel, `-log10` of the transmittance
//! averaged with that channel's spectral product (source × filter ×
//! detector). Datasheet curves are such readings: Status M for
//! negatives, Status A for prints.

use crate::math::Vec3;
use crate::spectrum::{BANDS, Edge, Spectrum};
use crate::{Error, Library};

/// Three spectral products, each normalized to unit sum.
#[derive(Clone, Debug)]
pub struct Densitometer {
    /// Red, green, blue channel weights. Each sums to 1 over the grid.
    pub products: [Spectrum; 3],
}

impl Densitometer {
    /// ISO 5-3 Status M: colour negatives.
    pub fn status_m(library: &Library) -> Result<Self, Error> {
        Self::iso_5_3(library, "iso_5_3_status_m.csv")
    }

    /// ISO 5-3 Status A: colour positives, transmission or reflection.
    pub fn status_a(library: &Library) -> Result<Self, Error> {
        Self::iso_5_3(library, "iso_5_3_status_a.csv")
    }

    /// By the name stock files use: `"status_m"` or `"status_a"`.
    pub fn parse(library: &Library, name: &str) -> Result<Self, Error> {
        match name {
            "status_m" => Self::status_m(library),
            "status_a" => Self::status_a(library),
            _ => Err(Error::Unknown {
                kind: "densitometry",
                name: name.to_owned(),
            }),
        }
    }

    /// Academy Printing Density (SMPTE ST 2065-2): what a reference
    /// print film sees of a negative.
    pub fn apd(library: &Library) -> Result<Self, Error> {
        let influx = library
            .reference("smpte_2065_2_influx.csv")?
            .curve("power")?
            .spectrum(Edge::Zero);
        let responsivities = library
            .reference("smpte_2065_2_apd.csv")?
            .curves(["r", "g", "b"])?
            .map(|curve| curve.spectrum(Edge::Zero) * influx);

        Ok(Self::new(responsivities))
    }

    /// An ISO 5-3 table: log10 spectral products, influx included.
    fn iso_5_3(library: &Library, file: &str) -> Result<Self, Error> {
        let products = library.reference(file)?.curves(["r", "g", "b"])?.map(
            |log_product| {
                // Interpolate the logs, as the standard prescribes
                let (lo, hi) = (log_product.lo(), log_product.hi());
                Spectrum::from_fn(|nm| {
                    if (lo..=hi).contains(&nm) {
                        10f64.powf(log_product.eval(nm, Edge::Hold))
                    } else {
                        0.0
                    }
                })
            },
        );

        Ok(Self::new(products))
    }

    /// From arbitrary channel weights (source × sensor), any scale.
    pub fn new(products: [Spectrum; 3]) -> Self {
        Self {
            products: products.map(|p| p * (1.0 / p.0.iter().sum::<f64>())),
        }
    }

    /// Channel transmittances of a spectral transmittance.
    pub fn transmittance(&self, transmittance: &Spectrum) -> Vec3 {
        self.products.each_ref().map(|product| {
            product
                .0
                .iter()
                .zip(&transmittance.0)
                .map(|(p, t)| p * t)
                .sum()
        })
    }

    /// Channel densities of a spectral density.
    pub fn density(&self, spectral_density: &Spectrum) -> Vec3 {
        self.transmittance(&spectral_density.transmittance())
            .map(|t| -t.log10())
    }

    /// Channel densities and their derivatives with respect to the
    /// amounts of three dyes added to `base`:
    /// `D = density(base + Σ amounts[j] · dyes[j])`, `J[k][j] = ∂D_k/∂a_j`.
    pub fn density_and_jacobian(
        &self,
        base: &Spectrum,
        dyes: &[Spectrum; 3],
        amounts: Vec3,
    ) -> (Vec3, [Vec3; 3]) {
        let transmittance = Spectrum(std::array::from_fn(|i| {
            let density = base[i]
                + amounts[0] * dyes[0][i]
                + amounts[1] * dyes[1][i]
                + amounts[2] * dyes[2][i];
            10f64.powf(-density)
        }));

        let mut density = [0.0; 3];
        let mut jacobian = [[0.0; 3]; 3];

        for (k, product) in self.products.iter().enumerate() {
            // ∂D_k/∂a_j is dye j averaged with weights product·T
            let mut total = 0.0;
            let mut weighted = [0.0; 3];
            for i in 0..BANDS {
                let weight = product[i] * transmittance[i];
                total += weight;
                for j in 0..3 {
                    weighted[j] += weight * dyes[j][i];
                }
            }

            density[k] = -total.log10();
            jacobian[k] = weighted.map(|w| w / total);
        }

        (density, jacobian)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_density_reads_as_itself() {
        let library = Library::Embedded;
        let gray = Spectrum::ONE * 0.75;

        for densitometer in [
            Densitometer::status_m(&library).unwrap(),
            Densitometer::status_a(&library).unwrap(),
            Densitometer::apd(&library).unwrap(),
        ] {
            for d in densitometer.density(&gray) {
                assert!((d - 0.75).abs() < 1e-12);
            }
        }
    }

    #[test]
    fn status_m_peaks_where_iso_puts_them() {
        let status_m = Densitometer::status_m(&Library::Embedded).unwrap();
        let peak = |s: &Spectrum| {
            let i = (0..BANDS).max_by(|&a, &b| s[a].total_cmp(&s[b])).unwrap();
            crate::spectrum::wavelength(i)
        };

        assert_eq!(
            status_m.products.each_ref().map(peak),
            [640.0, 540.0, 450.0]
        );
    }

    #[test]
    fn jacobian_matches_finite_differences() {
        let status_m = Densitometer::status_m(&Library::Embedded).unwrap();
        let base = Spectrum::ONE * 0.3;
        let dyes = [
            Spectrum::gaussian(650.0, 100.0),
            Spectrum::gaussian(540.0, 90.0),
            Spectrum::gaussian(440.0, 80.0),
        ];
        let amounts = [0.8, 1.1, 0.6];

        let (density, jacobian) =
            status_m.density_and_jacobian(&base, &dyes, amounts);

        for j in 0..3 {
            let mut shifted = amounts;
            shifted[j] += 1e-6;
            let (moved, _) =
                status_m.density_and_jacobian(&base, &dyes, shifted);

            for k in 0..3 {
                let numeric = (moved[k] - density[k]) / 1e-6;
                assert!((numeric - jacobian[k][j]).abs() < 1e-5);
            }
        }
    }
}
