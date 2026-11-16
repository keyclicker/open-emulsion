// Dye amounts + grain.
//
// Mirrors the grain half of `emulsion_core::render::develop`: the
// noise field scaled by the rms the stock has at each dye amount.

/// rms of one pixel's dye amount against that amount, per record.
@group(0) @binding(0) var<storage, read> lut: Lut;

@group(0) @binding(1) var source: texture_2d<f32>;
@group(0) @binding(2) var noise: texture_2d<f32>;
@group(0) @binding(3) var output: texture_storage_2d<rgba32float, write>;

@compute @workgroup_size(WORKGROUP, WORKGROUP)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let pixel = pixel_of(id);
    if !inside(pixel, textureDimensions(output)) {
        return;
    }

    let amount = at(source, pixel);
    let sigma = sample_lut(amount);

    // Keep the mean transmittance, which is what a densitometer reads
    let shift = 0.5 * LN_10 * sigma * sigma;
    let grainy = max(amount + sigma * at(noise, pixel) + shift, vec3(0.0));

    textureStore(output, pixel, vec4(grainy, 1.0));
}
