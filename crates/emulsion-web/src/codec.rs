//! Image files in, display pixels and PNG files out: what
//! `emulsion-cli` does with paths, done in memory.

use std::io::Cursor;

use emulsion_core::Image;
use emulsion_core::colorimetry::RgbSpace;
use image::{
    DynamicImage, ImageBuffer, ImageDecoder, ImageError, ImageFormat,
    ImageReader, Rgb, RgbaImage,
};

use crate::Error;

/// Spelling of the colour space a file is taken to be in when nobody
/// says: the command line's rule, sRGB, or linear sRGB for OpenEXR.
pub fn default_space(bytes: &[u8]) -> &'static str {
    match image::guess_format(bytes) {
        Ok(ImageFormat::OpenExr) => "linear-srgb",
        _ => "srgb",
    }
}

/// Rows turned to float at a time while a picture is read: a strip,
/// not the whole picture, is held in two forms at once.
const STRIP_ROWS: usize = 256;

/// A picture read for the engine.
pub struct Decoded {
    /// Scene-linear, within the pixel budget it was read under.
    pub image: Image,
    /// Width and height it has in the file, pixels.
    pub full: (usize, usize),
}

/// Decode an image file (PNG, JPEG, TIFF or OpenEXR) as scene-linear
/// RGB in `space`'s primaries.
///
/// Code values go through the space's transfer curve, as the command
/// line does it. A camera's orientation tag is applied. See
/// [`reduction`] on `budget`.
pub fn decode(
    bytes: &[u8],
    space: &RgbSpace,
    budget: usize,
) -> Result<Decoded, Error> {
    let mut decoder = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(ImageError::IoError)?
        .into_decoder()?;
    let orientation = decoder.orientation()?;

    let mut decoded = DynamicImage::from_decoder(decoder)?;
    decoded.apply_orientation(orientation);

    Ok(linear(&decoded, space, budget))
}

/// Take 8-bit RGBA pixels, as a browser decodes the formats this
/// crate does not (HEIC, WebP, AVIF), as scene-linear RGB in
/// `space`'s primaries. Alpha is dropped. See [`reduction`] on
/// `budget`.
pub fn from_rgba(
    width: u32,
    height: u32,
    rgba: Vec<u8>,
    space: &RgbSpace,
    budget: usize,
) -> Result<Decoded, Error> {
    let pixels =
        RgbaImage::from_raw(width, height, rgba).ok_or(Error::Pixels)?;

    Ok(linear(&DynamicImage::ImageRgba8(pixels), space, budget))
}

/// Side of the blocks a `width × height` picture is averaged in to
/// hold at most `budget` pixels: 1 leaves it whole, and so does a
/// budget of 0.
///
/// A device with little memory develops a large picture as the same
/// frame of film sampled coarser, rather than not at all.
pub fn reduction(width: usize, height: usize, budget: usize) -> usize {
    let fits = |factor: &usize| {
        budget == 0
            || width.div_ceil(*factor) * height.div_ceil(*factor) <= budget
    };

    (1..).find(fits).expect("one pixel fits any budget")
}

/// A decoded picture as scene-linear RGB, reduced to `budget` pixels.
///
/// Strip by strip: the picture as decoded (three bytes a pixel for a
/// JPEG) and its float form (twelve) never both exist whole.
fn linear(decoded: &DynamicImage, space: &RgbSpace, budget: usize) -> Decoded {
    let (width, height) = (decoded.width() as usize, decoded.height() as usize);
    let factor = reduction(width, height, budget);

    // Whole blocks per strip: strips reduce as the picture would
    let strip_rows = factor * (STRIP_ROWS / factor).max(1);
    let reduced = (width.div_ceil(factor), height.div_ceil(factor));

    let mut pixels = Vec::with_capacity(reduced.0 * reduced.1);
    for top in (0..height).step_by(strip_rows) {
        let rows = strip_rows.min(height - top);
        let strip = decoded
            .crop_imm(0, top as u32, width as u32, rows as u32)
            .into_rgb32f();

        let strip = Image {
            width,
            height: rows,
            pixels: strip
                .pixels()
                .map(|p| p.0.map(|v| space.encoding.decode(v as f64) as f32))
                .collect(),
        };
        pixels.extend(strip.downsample(factor).pixels);
    }

    Decoded {
        image: Image {
            width: reduced.0,
            height: reduced.1,
            pixels,
        },
        full: (width, height),
    }
}

/// Encoded RGB as the 8-bit RGBA a canvas takes, opaque.
pub fn rgba8(image: &Image) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(4 * image.pixels.len());

    let mut values = image.quantized(255.0).map(|v| v as u8);
    while let (Some(r), Some(g), Some(b)) =
        (values.next(), values.next(), values.next())
    {
        bytes.extend([r, g, b, u8::MAX]);
    }

    bytes
}

/// Encoded RGB as a 16-bit PNG file, as the command line writes it.
pub fn png16(image: &Image) -> Result<Vec<u8>, Error> {
    let (width, height) = (image.width as u32, image.height as u32);
    let data: Vec<u16> = image.quantized(65535.0).map(|v| v as u16).collect();

    let mut file = Cursor::new(Vec::new());
    ImageBuffer::<Rgb<u16>, _>::from_raw(width, height, data)
        .expect("buffer matches dimensions")
        .write_to(&mut file, ImageFormat::Png)?;

    Ok(file.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ramp of code values with a few out of range.
    fn ramp() -> Image {
        Image::from_fn(64, 3, |x, y| {
            let v = (x as f32 - 4.0) / 50.0;
            [v, v * 0.5, y as f32 * 0.5]
        })
    }

    /// What `png16` writes, `decode` reads back to 16 bits.
    #[test]
    fn png_round_trip_keeps_sixteen_bits() {
        let image = ramp();
        let file = png16(&image).unwrap();

        let linear = RgbSpace::parse("linear-srgb").unwrap();
        let back = decode(&file, &linear, 0).unwrap().image;
        assert_eq!((back.width, back.height), (64, 3));

        let pairs = back.pixels.iter().flatten().zip(image.quantized(65535.0));
        for (read, written) in pairs {
            assert!((read * 65535.0 - written).abs() < 1e-2);
        }
    }

    /// With no space named, a PNG is sRGB: decoded through its curve.
    #[test]
    fn integer_files_default_to_srgb() {
        let file = png16(&Image::new(2, 2, [0.5; 3])).unwrap();
        assert_eq!(default_space(&file), "srgb");

        let srgb = RgbSpace::parse(default_space(&file)).unwrap();
        let image = decode(&file, &srgb, 0).unwrap().image;
        assert!((image.pixels[0][0] - 0.2140).abs() < 1e-3);
    }

    /// A budget reduces by the smallest whole factor that fits.
    #[test]
    fn budgets_pick_the_smallest_reduction() {
        assert_eq!(reduction(6000, 4000, 0), 1);
        assert_eq!(reduction(4000, 3000, 12_000_000), 1);
        assert_eq!(reduction(6000, 4000, 12_000_000), 2);
        assert_eq!(reduction(8064, 6048, 12_000_000), 3);
    }

    /// A picture read under a budget is the whole picture averaged
    /// in blocks, strips or no strips, and remembers its full size.
    #[test]
    fn reading_under_a_budget_averages_blocks() {
        let tall = Image::from_fn(7, 2 * STRIP_ROWS + 5, |x, y| {
            [x as f32 / 7.0, (y % 97) as f32 / 97.0, 0.25]
        });
        let file = png16(&tall).unwrap();
        let linear = RgbSpace::parse("linear-srgb").unwrap();

        // 7 × 517 pixels: only blocks of three fit 560
        let whole = decode(&file, &linear, 0).unwrap();
        let reduced = decode(&file, &linear, 560).unwrap();

        assert_eq!(whole.full, (7, 2 * STRIP_ROWS + 5));
        assert_eq!(reduced.full, whole.full);
        assert!(reduced.image == whole.image.downsample(3));
    }

    /// Browser pixels go through the same curve as a file's.
    #[test]
    fn browser_pixels_are_decoded_like_files() {
        let srgb = RgbSpace::parse("srgb").unwrap();
        let rgba = vec![128, 128, 128, 255, 255, 0, 0, 7];

        let image = from_rgba(2, 1, rgba, &srgb, 0).unwrap().image;
        assert!((image.pixels[0][1] - 0.2158).abs() < 1e-3);
        assert_eq!(image.pixels[1], [1.0, 0.0, 0.0]);

        assert!(from_rgba(2, 2, vec![0; 3], &srgb, 0).is_err());
    }

    /// Canvas bytes are opaque RGBA, clipped to the 8-bit range.
    #[test]
    fn rgba_is_opaque_and_clipped() {
        let image = Image::new(1, 1, [-0.5, 0.5, 7.0]);

        assert_eq!(rgba8(&image), [0, 128, 255, 255]);
    }
}
