// Shared by every pass.
//
// The constants above this file (`WORKGROUP`, `GRID`, `BANDS`, ...) are
// written by `passes.rs` from the ones `emulsion-core` defines, so the
// two sides cannot drift apart.

/// `ln 10`: densities are base-10 logs.
const LN_10: f32 = 2.302585092994046;

/// `log10 2`.
const LOG10_2: f32 = 0.3010299956639812;

// ---------------------------------------------------------------------
// Strips
// ---------------------------------------------------------------------

/// Long passes run a strip of rows per submission: the rows of one
/// dispatch start here.
struct Strip {
    first_row: u32,
}

@group(1) @binding(0) var<uniform> strip: Strip;

/// The pixel an invocation computes. It may lie outside of the image:
/// dispatches cover whole workgroups.
fn pixel_of(id: vec3<u32>) -> vec2<i32> {
    return vec2<i32>(vec2(id.x, id.y + strip.first_row));
}

/// Whether `pixel` belongs to an image of `size`.
fn inside(pixel: vec2<i32>, size: vec2<u32>) -> bool {
    return all(vec2<u32>(pixel) < size);
}

// ---------------------------------------------------------------------
// Images
// ---------------------------------------------------------------------

/// Pixel at `position`, coordinates clamped to the image: `Image::at`.
fn at(image: texture_2d<f32>, position: vec2<i32>) -> vec3<f32> {
    let last = vec2<i32>(textureDimensions(image)) - 1;

    return textureLoad(image, clamp(position, vec2(0), last), 0).xyz;
}

// ---------------------------------------------------------------------
// Arithmetic
// ---------------------------------------------------------------------

/// A 3×3 matrix by rows; `w` pads.
struct Matrix {
    x: vec4<f32>,
    y: vec4<f32>,
    z: vec4<f32>,
}

/// One row of `m · v`, summed left to right as the reference does.
fn row(r: vec4<f32>, v: vec3<f32>) -> f32 {
    return r.x * v.x + r.y * v.y + r.z * v.z;
}

/// `m · v`.
fn transform(m: Matrix, v: vec3<f32>) -> vec3<f32> {
    return vec3(row(m.x, v), row(m.y, v), row(m.z, v));
}

/// Base-10 logarithm.
fn log10(v: vec3<f32>) -> vec3<f32> {
    return log2(v) * LOG10_2;
}
