// Scene-linear RGB → exposure of the three records.
//
// Mirrors `emulsion_core::render::expose`.

struct Params {
    /// Input linear RGB → XYZ adapted to the upsampler's white.
    input_to_xyz: Matrix,
}

@group(0) @binding(0) var<uniform> params: Params;

/// Exposure per unit `X + Y + Z`, `GRID × GRID`, `x` along a row.
@group(0) @binding(1) var<storage, read> exposure: array<vec4<f32>>;

@group(0) @binding(2) var source: texture_2d<f32>;
@group(0) @binding(3) var output: texture_storage_2d<rgba32float, write>;

/// Bilinear lookup of chromaticity `xy` in the exposure table, cell by
/// cell: `chromaticity_lookup`.
fn chromaticity_lookup(xy: vec2<f32>) -> vec3<f32> {
    let last = f32(GRID - 1u);
    let position =
        clamp(xy / vec2(X_MAX, Y_MAX) * last, vec2(0.0), vec2(last));

    let index = min(vec2<u32>(position), vec2(GRID - 2u));
    let t = position - vec2<f32>(index);

    let cell = index.y * GRID + index.x;
    let a = exposure[cell].xyz;
    let b = exposure[cell + 1u].xyz;
    let c = exposure[cell + GRID].xyz;
    let d = exposure[cell + GRID + 1u].xyz;

    let low = a + t.x * (b - a);
    let high = c + t.x * (d - c);

    return low + t.y * (high - low);
}

@compute @workgroup_size(WORKGROUP, WORKGROUP)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let pixel = pixel_of(id);
    if !inside(pixel, textureDimensions(output)) {
        return;
    }

    let xyz = transform(params.input_to_xyz, at(source, pixel));
    let sum = xyz.x + xyz.y + xyz.z;

    // No light, or a colour that is none
    var records = vec3(0.0);
    if sum > 0.0 {
        let per_unit = chromaticity_lookup(xyz.xy / sum);
        records = max(per_unit * sum, vec3(0.0));
    }

    textureStore(output, pixel, vec4(records, 1.0));
}
