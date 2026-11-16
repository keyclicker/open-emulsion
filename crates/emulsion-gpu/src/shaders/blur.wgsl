// One pass of the separable Gaussian blur, along x or along y.
//
// Mirrors `Image::convolve_axis`. The second pass of a scatter lobe
// also weighs its result and adds it to the lobes before it, which
// saves a full-size pass and a texture per lobe.

struct Params {
    /// What the blurred value is multiplied by, per channel.
    gain: vec4<f32>,
    /// Pixel offset between taps: `(1, 0)` or `(0, 1)`.
    direction: vec2<i32>,
    /// Taps reach this far on each side.
    radius: i32,
    /// Non-zero: add `base` to the result.
    accumulate: u32,
}

@group(0) @binding(0) var<uniform> params: Params;

/// `2·radius + 1` taps, a weight per channel: `image::blur_weights`.
@group(0) @binding(1) var<storage, read> weights: array<vec4<f32>>;

@group(0) @binding(2) var source: texture_2d<f32>;

/// What the result is added to. Read only if `params.accumulate`.
@group(0) @binding(3) var base: texture_2d<f32>;

@group(0) @binding(4) var output: texture_storage_2d<rgba32float, write>;

@compute @workgroup_size(WORKGROUP, WORKGROUP)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let pixel = pixel_of(id);
    if !inside(pixel, textureDimensions(output)) {
        return;
    }

    var sum = vec3(0.0);
    for (var tap = -params.radius; tap <= params.radius; tap++) {
        let weight = weights[tap + params.radius].xyz;
        sum += weight * at(source, pixel + tap * params.direction);
    }

    var value = params.gain.xyz * sum;
    if params.accumulate != 0u {
        value = at(base, pixel) + value;
    }

    textureStore(output, pixel, vec4(value, 1.0));
}
