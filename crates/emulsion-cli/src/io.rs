//! Image files in and out.

use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use anyhow::{Result, bail};
use emulsion_core::Image;
use emulsion_core::colorimetry::RgbSpace;
use emulsion_core::file::Png16;
use emulsion_core::image::quantized;
use image::{ImageBuffer, Rgb};

/// Read an image as scene-linear RGB in `space`'s primaries.
///
/// Integer formats are decoded through the space's transfer curve;
/// float formats are taken as they are.
pub fn read(path: &Path, space: &RgbSpace) -> Result<Image> {
    let decoded = image::open(path)?.into_rgb32f();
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

/// Write encoded RGB. The extension picks the format: 16 bits for
/// PNG and TIFF, 8 for JPEG, float for OpenEXR.
pub fn write(path: &Path, image: &Image) -> Result<()> {
    let (width, height) = (image.width as u32, image.height as u32);
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();

    match extension.as_str() {
        // The page's writer: a render saved by either is the same file
        "png" => {
            let mut png = Png16::new(BufWriter::new(File::create(path)?));
            image.write_rows(&mut png)?;
            png.finish()?;
        }
        "tif" | "tiff" => {
            let data: Vec<u16> = quantized(&image.pixels, 65535.0)
                .map(|v| v as u16)
                .collect();
            ImageBuffer::<Rgb<u16>, _>::from_raw(width, height, data)
                .expect("buffer matches dimensions")
                .save(path)?;
        }
        "jpg" | "jpeg" => {
            let data: Vec<u8> =
                quantized(&image.pixels, 255.0).map(|v| v as u8).collect();
            ImageBuffer::<Rgb<u8>, _>::from_raw(width, height, data)
                .expect("buffer matches dimensions")
                .save(path)?;
        }
        "exr" => {
            let data: Vec<f32> =
                image.pixels.iter().flatten().copied().collect();
            ImageBuffer::<Rgb<f32>, _>::from_raw(width, height, data)
                .expect("buffer matches dimensions")
                .save(path)?;
        }
        other => bail!("cannot write .{other} files: use png, tif, jpg or exr"),
    }

    Ok(())
}
