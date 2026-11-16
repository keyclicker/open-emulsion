// `emulsion_core::lut::Lut` on the GPU.
//
// A pass that includes this file binds its table as `lut`.

/// Three curves sampled on one uniform grid of `LUT_SIZE` entries.
struct Lut {
    /// Abscissa of the first entry.
    lo: f32,
    /// Entries per unit of abscissa, computed where the reference does.
    scale: f32,
    /// One entry per grid point, a value per channel.
    values: array<vec4<f32>>,
}

/// Channel `k` of the result is curve `k` at `x[k]`, clamped to the
/// table's range: `Lut::sample`.
fn sample_lut(x: vec3<f32>) -> vec3<f32> {
    let last = f32(LUT_SIZE - 1u);
    let position = clamp((x - lut.lo) * lut.scale, vec3(0.0), vec3(last));

    let index = min(vec3<u32>(position), vec3(LUT_SIZE - 2u));
    let t = position - vec3<f32>(index);

    let a = vec3(
        lut.values[index.x].x,
        lut.values[index.y].y,
        lut.values[index.z].z,
    );
    let b = vec3(
        lut.values[index.x + 1u].x,
        lut.values[index.y + 1u].y,
        lut.values[index.z + 1u].z,
    );

    return a + t * (b - a);
}
