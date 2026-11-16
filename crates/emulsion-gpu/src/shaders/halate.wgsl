// Add the halo to the exposure it came from.
//
// Mirrors the halation half of `emulsion_core::render::scatter`.

struct Params {
    /// Share of each record's exposure that comes back as halo.
    strength: vec4<f32>,
    /// The halo is this many times smaller than the image.
    factor: u32,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var source: texture_2d<f32>;
@group(0) @binding(2) var halo: texture_2d<f32>;
@group(0) @binding(3) var output: texture_storage_2d<rgba32float, write>;

/// The halo at the centre of image pixel `pixel`, bilinear between
/// the halo's own pixels: `Image::sample_upscaled`.
fn sample_upscaled(pixel: vec2<i32>) -> vec3<f32> {
    // Position of the big pixel's centre in small-pixel units
    let position = (vec2<f32>(pixel) + 0.5) / f32(params.factor) - 0.5;

    let corner = floor(position);
    let t = position - corner;
    let first = vec2<i32>(corner);

    let a = at(halo, first);
    let b = at(halo, first + vec2(1, 0));
    let c = at(halo, first + vec2(0, 1));
    let d = at(halo, first + vec2(1, 1));

    let top = a + t.x * (b - a);
    let bottom = c + t.x * (d - c);

    return top + t.y * (bottom - top);
}

@compute @workgroup_size(WORKGROUP, WORKGROUP)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let pixel = pixel_of(id);
    if !inside(pixel, textureDimensions(output)) {
        return;
    }

    let direct = at(source, pixel);
    let back = sample_upscaled(pixel);

    // A uniform field keeps its exposure: the film's speed was
    // measured with its halation in it
    let strength = params.strength.xyz;
    let exposure = (direct + strength * back) / (1.0 + strength);

    textureStore(output, pixel, vec4(exposure, 1.0));
}
