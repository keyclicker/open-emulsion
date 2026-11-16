//! A synthetic scene-linear test chart.
//!
//! One image that exercises every stage: measured surface colours for
//! colour rendition, a 16-stop gray scale for the tone curve, pure
//! hues for gamut handling, point lights for halation and a zone plate
//! for sharpness and grain.

use crate::colorimetry::{Illuminant, Observer, RgbSpace};
use crate::image::{Image, Pixel};
use crate::math::mul_vec;
use crate::spectrum::Edge;
use crate::{Error, Library};

/// Scene reflectance of the chart's background: a mid gray.
const BACKGROUND: f32 = 0.18;

/// Stops covered by the gray scale, darkest and brightest.
const GRAY_STOPS: (i32, i32) = (-8, 8);

/// The ColorChecker's 24 patches as linear RGB in `space`, lit by the
/// space's own white (D65 for sRGB): measured reflectances, not the
/// chart's nominal RGB values.
pub fn colorchecker(
    library: &Library,
    space: &RgbSpace,
) -> Result<Vec<Pixel>, Error> {
    let observer = Observer::cie_1931(library)?;
    let light = Illuminant::parse("d65").spectrum(library)?;
    let chart = library.reference("target_colorchecker_classic.csv")?;

    chart
        .names()
        .iter()
        .skip(1)
        .filter(|name| chart.has(name))
        .map(|name| {
            let reflectance = chart.curve(name)?.spectrum(Edge::Hold);
            let xyz = observer.xyz_relative(&(reflectance * light), &light);

            Ok(mul_vec(&space.from_xyz, xyz).map(|v| v as f32))
        })
        .collect()
}

/// Render the chart, `width` pixels wide, 3:2, in linear `space`.
pub fn chart(
    library: &Library,
    space: &RgbSpace,
    width: usize,
) -> Result<Image, Error> {
    let patches = colorchecker(library, space)?;
    let height = width * 2 / 3;

    Ok(Image::from_fn(width, height, |px, py| {
        // Chart coordinates: x in 0..3, y in 0..2
        let x = 3.0 * (px as f32 + 0.5) / width as f32;
        let y = 2.0 * (py as f32 + 0.5) / height as f32;

        if y < 1.2 && x < 1.8 {
            return checker(&patches, x / 1.8, y / 1.2);
        }
        if y < 1.2 {
            return lights((x - 1.8) / 1.2, y / 1.2);
        }
        if y < 1.5 {
            return gray_scale(x / 3.0, (y - 1.2) / 0.3);
        }
        if x < 2.0 {
            return hues(x / 2.0, (y - 1.5) / 0.5);
        }

        zone_plate((x - 2.0) * 2.0 - 1.0, (y - 1.5) * 4.0 - 1.0)
    }))
}

/// The 6 × 4 patch grid with gray gutters. `u`, `v` in 0..1.
fn checker(patches: &[Pixel], u: f32, v: f32) -> Pixel {
    let (column, row) = (u * 6.0, v * 4.0);
    let inside = |t: f32| (0.08..0.92).contains(&t.fract());

    match patches.get(row as usize * 6 + column as usize) {
        Some(&patch) if inside(column) && inside(row) => patch,
        _ => [BACKGROUND * 0.25; 3],
    }
}

/// Point lights of rising intensity on black, for halation: discs
/// from 4 to 13 stops over mid gray.
fn lights(u: f32, v: f32) -> Pixel {
    const LIGHTS: usize = 4;

    let index = ((v * LIGHTS as f32) as usize).min(LIGHTS - 1);
    let centre = (0.5, (index as f32 + 0.5) / LIGHTS as f32);

    // Discs shrink as they brighten, like a receding row of lamps
    let radius = 0.05 / (1.0 + index as f32 * 0.6);
    let distance =
        ((u - centre.0).powi(2) * 1.44 + (v - centre.1).powi(2)).sqrt();

    match distance < radius {
        true => [BACKGROUND * 2f32.powi(4 + 3 * index as i32); 3],
        false => [0.002; 3],
    }
}

/// A gray step scale, one step per stop, with a continuous ramp
/// under it. `u`, `v` in 0..1.
fn gray_scale(u: f32, v: f32) -> Pixel {
    let span = (GRAY_STOPS.1 - GRAY_STOPS.0) as f32;
    let stops = GRAY_STOPS.0 as f32 + u * (span + 1.0) - 0.5;

    let stops = if v < 0.65 { stops.round() } else { stops };
    [BACKGROUND * 2f32.powf(stops); 3]
}

/// All hues at full saturation, fading to gray downwards and
/// brightening to the right within each hue band.
fn hues(u: f32, v: f32) -> Pixel {
    let hue = u * 6.0;
    let saturation = 1.0 - v;

    // Piecewise-linear hue wheel
    let primary = |offset: f32| {
        let t = (hue + offset).rem_euclid(6.0);
        (2.0 - (t - 2.0).abs()).clamp(0.0, 1.0)
    };
    let pure = [primary(2.0), primary(0.0), primary(4.0)];

    pure.map(|c| BACKGROUND * 2.0 * (1.0 - saturation + saturation * c))
}

/// A circular zone plate: spatial frequency rises with radius up to
/// the pixel grid's limit at the corners. `x`, `y` in −1..1.
fn zone_plate(x: f32, y: f32) -> Pixel {
    let r2 = x * x + y * y;
    let phase = std::f32::consts::PI * 60.0 * r2;

    [BACKGROUND * (1.0 + 0.6 * phase.cos()); 3]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colorchecker_grays_are_gray() {
        let srgb = RgbSpace::parse("linear-srgb").unwrap();
        let patches = colorchecker(&Library::Embedded, &srgb).unwrap();
        assert_eq!(patches.len(), 24);

        // Patch 22 is "neutral 5", about 19 % reflectance
        let [r, g, b] = patches[21];
        assert!((g - 0.19).abs() < 0.02, "{g}");
        assert!((r / g - 1.0).abs() < 0.03 && (b / g - 1.0).abs() < 0.03);

        // Patch 15 is red: far more red than blue
        assert!(patches[14][0] > 4.0 * patches[14][2]);
    }
}
