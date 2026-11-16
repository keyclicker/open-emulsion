// Dense 2-D convolution with a square kernel: the halation halo.
//
// Mirrors `Image::convolve`. Edges repeat.

struct Params {
    /// The kernel is `2·radius + 1` on a side.
    radius: i32,
}

@group(0) @binding(0) var<uniform> params: Params;

/// Row-major weights summing to 1.
@group(0) @binding(1) var<storage, read> kernel: array<f32>;

@group(0) @binding(2) var source: texture_2d<f32>;
@group(0) @binding(3) var output: texture_storage_2d<rgba32float, write>;

@compute @workgroup_size(WORKGROUP, WORKGROUP)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let pixel = pixel_of(id);
    if !inside(pixel, textureDimensions(output)) {
        return;
    }

    let side = 2 * params.radius + 1;

    var sum = vec3(0.0);
    for (var ky = 0; ky < side; ky++) {
        for (var kx = 0; kx < side; kx++) {
            let offset = vec2(kx, ky) - params.radius;
            sum += kernel[ky * side + kx] * at(source, pixel + offset);
        }
    }

    textureStore(output, pixel, vec4(sum, 1.0));
}
