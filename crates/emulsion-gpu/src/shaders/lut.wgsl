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

/// Slope of the curves at `x`: central differences at the entries,
/// interpolated between them, 0 beyond the table's range.
/// `Lut::slope`.
fn slope_lut(x: vec3<f32>) -> vec3<f32> {
    let last = f32(LUT_SIZE - 1u);
    let position = (x - lut.lo) * lut.scale;
    let inside = position >= vec3(0.0) & position <= vec3(last);

    let clamped = clamp(position, vec3(0.0), vec3(last));
    let index = min(vec3<u32>(clamped), vec3(LUT_SIZE - 2u));
    let t = clamped - vec3<f32>(index);

    let a = lut_step(index);
    let b = lut_step(index + 1u);

    return select(vec3(0.0), (a + t * (b - a)) * lut.scale, inside);
}

/// Rise of each curve per entry at entry `i`: central, one-sided at
/// the ends. `Lut::step`.
fn lut_step(i: vec3<u32>) -> vec3<f32> {
    let before = max(i, vec3(1u)) - 1u;
    let after = min(i + 1u, vec3(LUT_SIZE - 1u));

    let a = vec3(
        lut.values[before.x].x,
        lut.values[before.y].y,
        lut.values[before.z].z,
    );
    let b = vec3(
        lut.values[after.x].x,
        lut.values[after.y].y,
        lut.values[after.z].z,
    );

    return (b - a) / vec3<f32>(after - before);
}
