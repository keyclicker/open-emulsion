//! Image files in, display pixels and PNG files out: what
//! `emulsion-cli` does with paths, done in memory.

use std::io::Cursor;

use emulsion_core::Image;
use emulsion_core::colorimetry::RgbSpace;
use image::{
    DynamicImage, ImageBuffer, ImageDecoder, ImageError, ImageFormat,
    ImageReader, Rgb,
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

/// Decode an image file (PNG, JPEG, TIFF or OpenEXR) as scene-linear
/// RGB in `space`'s primaries.
///
/// Code values go through the space's transfer curve, as the command
/// line does it. A camera's orientation tag is applied.
pub fn decode(bytes: &[u8], space: &RgbSpace) -> Result<Image, Error> {
    let mut decoder = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(ImageError::IoError)?
        .into_decoder()?;
    let orientation = decoder.orientation()?;

    let mut decoded = DynamicImage::from_decoder(decoder)?;
    decoded.apply_orientation(orientation);
    let decoded = decoded.into_rgb32f();

    let (width, height) = decoded.dimensions();
    let pixels = decoded
        .pixels()
        .map(|p| p.0.map(|v| space.encoding.decode(v as f64) as f32))
        .collect();

    Ok(Image {
        width: width as usize,
        height: height as usize,
        pixels,
    })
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
        let back = decode(&file, &linear).unwrap();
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
        let image = decode(&file, &srgb).unwrap();
        assert!((image.pixels[0][0] - 0.2140).abs() < 1e-3);
    }

    /// Canvas bytes are opaque RGBA, clipped to the 8-bit range.
    #[test]
    fn rgba_is_opaque_and_clipped() {
        let image = Image::new(1, 1, [-0.5, 0.5, 7.0]);

        assert_eq!(rgba8(&image), [0, 128, 255, 255]);
    }
}
