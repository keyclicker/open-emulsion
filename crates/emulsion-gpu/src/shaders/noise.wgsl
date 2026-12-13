// The grain's noise field: a standard normal variate per pixel and
// channel, for one population of dye clouds.
//
// Mirrors `emulsion_core::noise`. The integer arithmetic is the same
// (`u32` wraps here as `wrapping_*` does there), so both sides draw
// the same grain up to the rounding of `log` and `cos`.

/// `2π`.
const TAU: f32 = 6.283185307179586;

/// `2⁻²⁴`: what turns 24 hashed bits into a uniform variate.
const UNIT: f32 = 0x1p-24;

struct Params {
    /// Seed of the pattern.
    seed: u32,
    /// The noise channel of the first output channel: every
    /// population draws three of its own.
    first: u32,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var output: texture_storage_2d<rgba32float, write>;

/// PCG output permutation of a 32-bit state (Jarzynski & Olano 2020).
fn hash(v: u32) -> u32 {
    let state = v * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;

    return (word >> 22u) ^ word;
}

/// A standard normal variate for pixel `(x, y)` of `channel`:
/// Box–Muller on two hashed uniforms.
fn gaussian(x: u32, y: u32, channel: u32, seed: u32) -> f32 {
    let key = hash(x ^ hash(y ^ hash(channel ^ hash(seed))));

    // 24 bits each: exactly representable, never 0 for the radius
    let u1 = (f32(hash(key) >> 8u) + 1.0) * UNIT;
    let u2 = f32(hash(key ^ 0x9e3779b9u) >> 8u) * UNIT;

    // log(1) may come out a hair above 0 here; it is 0 in the reference
    let radius = sqrt(max(-2.0 * log(u1), 0.0));

    return radius * cos(TAU * u2);
}

@compute @workgroup_size(WORKGROUP, WORKGROUP)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let pixel = pixel_of(id);
    if !inside(pixel, textureDimensions(output)) {
        return;
    }

    let position = vec2<u32>(pixel);
    let noise = vec3(
        gaussian(position.x, position.y, params.first, params.seed),
        gaussian(position.x, position.y, params.first + 1u, params.seed),
        gaussian(position.x, position.y, params.first + 2u, params.seed),
    );

    textureStore(output, pixel, vec4(noise, 1.0));
}
