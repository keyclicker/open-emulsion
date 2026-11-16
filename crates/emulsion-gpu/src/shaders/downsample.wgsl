// Average `factor × factor` blocks.
//
// Mirrors `Image::downsample`: blocks cut by the right and bottom
// edges average what they cover.

struct Params {
    /// Block side, in source pixels.
    factor: u32,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var source: texture_2d<f32>;
@group(0) @binding(2) var output: texture_storage_2d<rgba32float, write>;

@compute @workgroup_size(WORKGROUP, WORKGROUP)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let pixel = pixel_of(id);
    if !inside(pixel, textureDimensions(output)) {
        return;
    }

    let factor = i32(params.factor);
    let first = pixel * factor;
    let end = min(first + factor, vec2<i32>(textureDimensions(source)));

    var sum = vec3(0.0);
    for (var y = first.y; y < end.y; y++) {
        for (var x = first.x; x < end.x; x++) {
            sum += at(source, vec2(x, y));
        }
    }

    let count = f32((end.x - first.x) * (end.y - first.y));

    textureStore(output, pixel, vec4(sum / count, 1.0));
}
