// Exposure → dye amounts through the film's curves.
//
// Mirrors both passes of `emulsion_core::render::develop`: the first
// reads the datasheet curves, the second the corrected ones at the
// log exposure the inhibitor left.

struct Params {
    /// Log exposure a record loses per unit of blurred dye amount of
    /// each record: `inhibition[receiver][donor]`.
    inhibition: Matrix,
    /// Non-zero: this is the second pass, `donors` is read.
    inhibited: u32,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> lut: Lut;
@group(0) @binding(2) var source: texture_2d<f32>;

/// First-pass dye amounts, blurred. Read only if `params.inhibited`.
@group(0) @binding(3) var donors: texture_2d<f32>;

@group(0) @binding(4) var output: texture_storage_2d<rgba32float, write>;

@compute @workgroup_size(WORKGROUP, WORKGROUP)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let pixel = pixel_of(id);
    if !inside(pixel, textureDimensions(output)) {
        return;
    }

    let exposure = max(at(source, pixel), vec3(EXPOSURE_FLOOR));

    var log_exposure = log10(exposure);
    if params.inhibited != 0u {
        log_exposure -= transform(params.inhibition, at(donors, pixel));
    }

    textureStore(output, pixel, vec4(sample_lut(log_exposure), 1.0));
}
