//! Three-channel float images and the few spatial operators the film
//! model needs.
//!
//! Every operator here has a twin in `emulsion-gpu`. Both follow the
//! same recipe (tap counts, edge handling, rounding), so their outputs
//! agree to float precision.

use std::convert::Infallible;

use rayon::prelude::*;

/// One pixel: three records or three display primaries.
pub type Pixel = [f32; 3];

/// Every channel of `pixels` as an integer code value of `levels`
/// steps: clamped to 0..1, scaled and rounded. What an 8-bit
/// (`255.0`) or 16-bit (`65535.0`) file holds of encoded pixels: a
/// whole image's, or a row's as it is written.
pub fn quantized(
    pixels: &[Pixel],
    levels: f32,
) -> impl Iterator<Item = f32> + '_ {
    pixels
        .iter()
        .flatten()
        .map(move |&v| (v.clamp(0.0, 1.0) * levels).round())
}

/// Where an image goes a row at a time: a file being written, a
/// canvas being filled.
///
/// [`Rows::start`] comes first, from whatever makes the image and so
/// knows its size; then [`Rows::row`] once per row, top to bottom.
pub trait Rows {
    /// What can stop the rows going in.
    type Error;

    /// Get ready for a `width × height` image.
    fn start(&mut self, width: usize, height: usize)
    -> Result<(), Self::Error>;

    /// Take the next row: `width` pixels.
    fn row(&mut self, pixels: &[Pixel]) -> Result<(), Self::Error>;
}

/// A row-major image of [`Pixel`]s.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<Pixel>,
}

impl Image {
    /// An image filled with `pixel`.
    pub fn new(width: usize, height: usize, pixel: Pixel) -> Self {
        Self {
            width,
            height,
            pixels: vec![pixel; width * height],
        }
    }

    /// An image computed per pixel from `(x, y)`.
    pub fn from_fn(
        width: usize,
        height: usize,
        f: impl Fn(usize, usize) -> Pixel + Sync,
    ) -> Self {
        let pixels = (0..width * height)
            .into_par_iter()
            .map(|i| f(i % width, i / width))
            .collect();

        Self {
            width,
            height,
            pixels,
        }
    }

    /// Pixel at `(x, y)`, coordinates clamped to the image.
    pub fn at(&self, x: isize, y: isize) -> Pixel {
        let x = x.clamp(0, self.width as isize - 1) as usize;
        let y = y.clamp(0, self.height as isize - 1) as usize;

        self.pixels[y * self.width + x]
    }

    /// Apply `f` to every pixel.
    pub fn map(&self, f: impl Fn(Pixel) -> Pixel + Sync) -> Self {
        Self {
            width: self.width,
            height: self.height,
            pixels: self.pixels.par_iter().map(|&p| f(p)).collect(),
        }
    }

    /// Replace every pixel by `f(x, y, pixel)`, in place.
    pub fn update(&mut self, f: impl Fn(usize, usize, Pixel) -> Pixel + Sync) {
        let width = self.width;

        self.pixels
            .par_iter_mut()
            .enumerate()
            .for_each(|(i, pixel)| *pixel = f(i % width, i / width, *pixel));
    }

    /// Hand the image to `rows`, a row at a time.
    pub fn write_rows<R: Rows>(&self, rows: &mut R) -> Result<(), R::Error> {
        rows.start(self.width, self.height)?;

        for row in self.pixels.chunks(self.width) {
            rows.row(row)?;
        }

        Ok(())
    }

    /// Combine with another image of the same size, pixel by pixel.
    pub fn zip(
        &self,
        other: &Self,
        f: impl Fn(Pixel, Pixel) -> Pixel + Sync,
    ) -> Self {
        assert_eq!((self.width, self.height), (other.width, other.height));

        Self {
            width: self.width,
            height: self.height,
            pixels: self
                .pixels
                .par_iter()
                .zip(&other.pixels)
                .map(|(&a, &b)| f(a, b))
                .collect(),
        }
    }

    // -----------------------------------------------------------------
    // Gaussian blur
    // -----------------------------------------------------------------

    /// Separable Gaussian blur with one standard deviation per
    /// channel, in pixels. A channel with `sigma <= 0` is untouched.
    ///
    /// Taps reach `ceil(3·max sigma)` pixels; edges repeat.
    pub fn blur(&self, sigma: [f32; 3]) -> Self {
        let radius = blur_radius(sigma);
        if radius == 0 {
            return self.clone();
        }

        let weights = blur_weights(sigma, radius);
        self.convolve_axis(&weights, radius, true)
            .convolve_axis(&weights, radius, false)
    }

    /// Separable filter with the same `taps` along x and along y, on
    /// every channel: an odd number of them, the middle one on the
    /// pixel. Edges repeat. The image is let go as soon as it is read.
    pub fn filter(self, taps: &[f32]) -> Self {
        assert!(taps.len() % 2 == 1, "a middle tap");
        let radius = taps.len() / 2;
        if radius == 0 && taps[0] == 1.0 {
            return self;
        }
        let weights: Vec<Pixel> = taps.iter().map(|&tap| [tap; 3]).collect();

        let rows = self.convolve_axis(&weights, radius, true);
        drop(self);

        rows.convolve_axis(&weights, radius, false)
    }

    /// One pass of a separable filter along x or y.
    fn convolve_axis(
        &self,
        weights: &[Pixel],
        radius: usize,
        horizontal: bool,
    ) -> Self {
        Self::from_fn(self.width, self.height, |x, y| {
            let mut sum = [0.0f32; 3];

            for (tap, weight) in weights.iter().enumerate() {
                let offset = tap as isize - radius as isize;
                let pixel = match horizontal {
                    true => self.at(x as isize + offset, y as isize),
                    false => self.at(x as isize, y as isize + offset),
                };
                for c in 0..3 {
                    sum[c] += weight[c] * pixel[c];
                }
            }

            sum
        })
    }

    // -----------------------------------------------------------------
    // Resampling
    // -----------------------------------------------------------------

    /// Average `factor × factor` blocks. Partial blocks at the right
    /// and bottom edges average what they cover.
    pub fn downsample(&self, factor: usize) -> Self {
        if factor <= 1 {
            return self.clone();
        }

        let width = self.width.div_ceil(factor);
        let height = self.height.div_ceil(factor);

        Self::from_fn(width, height, |x, y| {
            let x_end = ((x + 1) * factor).min(self.width);
            let y_end = ((y + 1) * factor).min(self.height);

            let mut sum = [0.0f32; 3];
            for sy in y * factor..y_end {
                for sx in x * factor..x_end {
                    let pixel = self.pixels[sy * self.width + sx];
                    for c in 0..3 {
                        sum[c] += pixel[c];
                    }
                }
            }

            let count = ((x_end - x * factor) * (y_end - y * factor)) as f32;
            sum.map(|v| v / count)
        })
    }

    /// Bilinear sample at the centre of pixel `(x, y)` of an image
    /// `factor` times larger: undoes [`Image::downsample`].
    pub fn sample_upscaled(&self, x: usize, y: usize, factor: usize) -> Pixel {
        // Position of the big pixel's centre in small-pixel units
        let fx = (x as f32 + 0.5) / factor as f32 - 0.5;
        let fy = (y as f32 + 0.5) / factor as f32 - 0.5;

        let (x0, y0) = (fx.floor(), fy.floor());
        let (tx, ty) = (fx - x0, fy - y0);
        let (x0, y0) = (x0 as isize, y0 as isize);

        let (a, b) = (self.at(x0, y0), self.at(x0 + 1, y0));
        let (c, d) = (self.at(x0, y0 + 1), self.at(x0 + 1, y0 + 1));

        std::array::from_fn(|k| {
            let top = a[k] + tx * (b[k] - a[k]);
            let bottom = c[k] + tx * (d[k] - c[k]);
            top + ty * (bottom - top)
        })
    }

    // -----------------------------------------------------------------
    // Dense 2-D convolution
    // -----------------------------------------------------------------

    /// Convolve every channel with a square kernel of side
    /// `2·radius + 1` (row-major). Edges repeat.
    pub fn convolve(&self, kernel: &[f32], radius: usize) -> Self {
        let side = 2 * radius + 1;
        assert_eq!(kernel.len(), side * side);

        Self::from_fn(self.width, self.height, |x, y| {
            let mut sum = [0.0f32; 3];

            for ky in 0..side {
                for kx in 0..side {
                    let weight = kernel[ky * side + kx];
                    let pixel = self.at(
                        x as isize + kx as isize - radius as isize,
                        y as isize + ky as isize - radius as isize,
                    );
                    for c in 0..3 {
                        sum[c] += weight * pixel[c];
                    }
                }
            }

            sum
        })
    }
}

/// Tap radius of [`Image::blur`] for these sigmas.
pub fn blur_radius(sigma: [f32; 3]) -> usize {
    let largest = sigma.iter().copied().fold(0.0, f32::max);
    (3.0 * largest).ceil() as usize
}

/// Per-channel tap weights of [`Image::blur`], `2·radius + 1` taps,
/// each channel summing to 1.
pub fn blur_weights(sigma: [f32; 3], radius: usize) -> Vec<Pixel> {
    let mut weights = vec![[0.0f32; 3]; 2 * radius + 1];

    for c in 0..3 {
        if sigma[c] <= 0.0 {
            weights[radius][c] = 1.0;
            continue;
        }

        let mut total = 0.0;
        for (tap, weight) in weights.iter_mut().enumerate() {
            let distance = tap as f32 - radius as f32;
            weight[c] = (-0.5 * (distance / sigma[c]).powi(2)).exp();
            total += weight[c];
        }
        for weight in &mut weights {
            weight[c] /= total;
        }
    }

    weights
}

/// An image gathered from its rows.
impl Rows for Image {
    type Error = Infallible;

    fn start(&mut self, width: usize, height: usize) -> Result<(), Infallible> {
        self.width = width;
        self.height = height;

        self.pixels.clear();
        self.pixels.reserve_exact(width * height);
        Ok(())
    }

    fn row(&mut self, pixels: &[Pixel]) -> Result<(), Infallible> {
        self.pixels.extend_from_slice(pixels);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blur_keeps_flat_fields_and_energy() {
        let flat = Image::new(16, 12, [0.5, 0.25, 1.0]);
        let blurred = flat.blur([2.0, 0.0, 4.5]);
        for (a, b) in flat.pixels.iter().zip(&blurred.pixels) {
            for c in 0..3 {
                assert!((a[c] - b[c]).abs() < 1e-5);
            }
        }

        // A point spreads but keeps its sum (away from the edges)
        let mut point = Image::new(41, 41, [0.0; 3]);
        point.pixels[20 * 41 + 20] = [1.0; 3];
        let spread = point.blur([2.0, 0.0, 3.0]);

        let sum = spread.pixels.iter().fold([0.0f32; 3], |mut s, p| {
            for c in 0..3 {
                s[c] += p[c];
            }
            s
        });
        for c in 0..3 {
            assert!((sum[c] - 1.0).abs() < 1e-4);
        }

        // The untouched channel stays a point
        assert_eq!(spread.pixels[20 * 41 + 20][1], 1.0);
        assert!(spread.pixels[20 * 41 + 20][0] < 0.1);
    }

    #[test]
    fn downsample_then_upsample_keeps_a_ramp() {
        let ramp = Image::from_fn(32, 8, |x, _| [x as f32; 3]);
        let small = ramp.downsample(4);
        assert_eq!((small.width, small.height), (8, 2));
        assert_eq!(small.pixels[0][0], 1.5);

        // Linear ramps survive bilinear reconstruction in the interior
        for x in 4..28 {
            let value = small.sample_upscaled(x, 3, 4)[0];
            assert!((value - x as f32).abs() < 1e-4, "{x}: {value}");
        }
    }

    #[test]
    fn convolve_with_identity_kernel_is_identity() {
        let image = Image::from_fn(9, 7, |x, y| [x as f32, y as f32, 1.0]);
        let mut kernel = vec![0.0; 25];
        kernel[12] = 1.0;

        assert_eq!(image.convolve(&kernel, 2), image);
    }
}
