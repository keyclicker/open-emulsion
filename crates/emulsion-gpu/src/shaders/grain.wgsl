// Grain: the noise field at the rms each pixel's mean has.
//
// Mirrors `emulsion_core::render::noise_at`, and `add_grain` when
// there is a grain already to add it to.

struct Params {
    /// Non-zero: add to `base`, the grain of the stages before.
    accumulate: u32,
}

@group(0) @binding(0) var<uniform> params: Params;

/// rms of one pixel's value against that value, per channel.
@group(0) @binding(1) var<storage, read> lut: Lut;

@group(0) @binding(2) var mean: texture_2d<f32>;
@group(0) @binding(3) var noise: texture_2d<f32>;

/// Read only if `params.accumulate`.
@group(0) @binding(4) var base: texture_2d<f32>;

@group(0) @binding(5) var output: texture_storage_2d<rgba32float, write>;

@compute @workgroup_size(WORKGROUP, WORKGROUP)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let pixel = pixel_of(id);
    if !inside(pixel, textureDimensions(output)) {
        return;
    }

    var grain = sample_lut(at(mean, pixel)) * at(noise, pixel);
    if params.accumulate != 0u {
        grain = at(base, pixel) + grain;
    }

    textureStore(output, pixel, vec4(grain, 1.0));
}
