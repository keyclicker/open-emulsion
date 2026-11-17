// Dye amounts of the negative → encoded output RGB.
//
// Mirrors `emulsion_core::render::print`: the negative seen by a
// printer or a scanner, wavelength by wavelength, then the print seen
// by an observer, or the scan taken straight to RGB.
//
// The reference does this in three steps (`see`, `respond`, `view`)
// with the print stock's scatter and grain in between. One pass does
// all three when there is nothing in between; otherwise it runs once
// per step, and once more per step for the grain, if there is one.

/// `see`, `respond` and `view` in one pass.
const STAGE_ALL: u32 = 0u;

/// Dye amounts of the negative → what the channels see of it.
const STAGE_SEE: u32 = 1u;

/// What the channels saw → print dye amounts or scene exposures.
const STAGE_RESPOND: u32 = 2u;

/// Print dye amounts or scene exposures → encoded output RGB.
const STAGE_VIEW: u32 = 3u;

/// Smallest channel sum the response table is asked about.
const DARKEST: f32 = 1e-12;

/// The dye stack of the negative.
const NEGATIVE: u32 = 0u;

/// The dye stack of the print.
const POSITIVE: u32 = 1u;

/// One wavelength of a dye stack and of what looks at it.
struct Band {
    /// Density per unit of cyan, magenta, yellow; `w` is the density
    /// with no dye formed.
    dyes: vec4<f32>,
    /// Weight of this wavelength in each of the three channel sums.
    weights: vec4<f32>,
}

struct Params {
    /// Channel values or XYZ → output linear RGB.
    to_rgb: Matrix,
    /// Stray light, added in output linear RGB.
    flare: f32,
    /// Non-zero: no print, the response gives scene exposures.
    direct: u32,
    /// One of the `ENCODING_*` constants.
    encoding: u32,
    /// Exponent of the encoding's power law.
    exponent: f32,
    /// One of the `STAGE_*` constants.
    stage: u32,
    /// Non-zero: `grain` holds the grain on `source`.
    grained: u32,
    /// Non-zero: write what the step makes of the grain, not of the
    /// mean. `STAGE_SEE` and `STAGE_RESPOND` only.
    writes_grain: u32,
    /// `NEGATIVE` under the printer or scanner, `POSITIVE` under the
    /// viewing light.
    stacks: array<array<Band, BANDS>, 2>,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> lut: Lut;
@group(0) @binding(2) var source: texture_2d<f32>;

/// The grain on `source`. Read only if `params.grained`.
@group(0) @binding(3) var grain: texture_2d<f32>;

@group(0) @binding(4) var output: texture_storage_2d<rgba32float, write>;

/// What the three channels looking at dye stack `stack` see when it
/// holds `amounts`: its spectral transmittance under their weights.
fn seen(stack: u32, amounts: vec3<f32>) -> vec3<f32> {
    var sum = vec3(0.0);

    for (var i = 0u; i < BANDS; i++) {
        let band = params.stacks[stack][i];
        let density = band.dyes.w
            + amounts.x * band.dyes.x
            + amounts.y * band.dyes.y
            + amounts.z * band.dyes.z;

        sum += band.weights.xyz * exp(-LN_10 * density);
    }

    return sum;
}

/// The change in `seen(stack, amounts)` that a small change of the
/// amounts makes: `render::transmittance_change` under the weights.
fn seen_change(
    stack: u32,
    amounts: vec3<f32>,
    change: vec3<f32>,
) -> vec3<f32> {
    var sum = vec3(0.0);

    for (var i = 0u; i < BANDS; i++) {
        let band = params.stacks[stack][i];
        let density = band.dyes.w
            + amounts.x * band.dyes.x
            + amounts.y * band.dyes.y
            + amounts.z * band.dyes.z;
        let more = change.x * band.dyes.x
            + change.y * band.dyes.y
            + change.z * band.dyes.z;

        let transmittance = exp(-LN_10 * density);
        sum += band.weights.xyz * (transmittance * (-LN_10 * more));
    }

    return sum;
}

/// The log10 light a channel saw, as the response table reads it.
fn log_light(light: vec3<f32>) -> vec3<f32> {
    return log10(max(light, vec3(DARKEST)));
}

/// The change in the response to `light` that a small change of it
/// makes: `d log10 v = dv / (v · ln 10)`, nothing below `DARKEST`.
fn respond_change(light: vec3<f32>, change: vec3<f32>) -> vec3<f32> {
    let slope = slope_lut(log_light(light));

    return select(
        vec3(0.0),
        slope * change / (light * LN_10),
        light > vec3(DARKEST),
    );
}

/// Linear RGB → code values: `Encoding::encode`.
fn encode(linear: vec3<f32>) -> vec3<f32> {
    var code = linear;

    switch params.encoding {
        case ENCODING_SRGB {
            let curve = 1.055 * pow(linear, vec3(params.exponent)) - 0.055;
            code = select(curve, linear * 12.92, linear <= vec3(0.0031308));
        }
        case ENCODING_GAMMA {
            code = pow(linear, vec3(params.exponent));
        }
        default {}
    }

    return code;
}

@compute @workgroup_size(WORKGROUP, WORKGROUP)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let pixel = pixel_of(id);
    if !inside(pixel, textureDimensions(output)) {
        return;
    }

    let stage = params.stage;
    let grained = params.grained != 0u;
    let writes_grain = params.writes_grain != 0u;

    var value = at(source, pixel);
    var change = vec3(0.0);
    if grained {
        change = at(grain, pixel);
    }

    // What each printer or scanner channel sees of the negative
    if stage == STAGE_ALL || stage == STAGE_SEE {
        if grained {
            change = seen_change(NEGATIVE, value, change);
        }
        if !writes_grain {
            value = seen(NEGATIVE, value);
        }
    }
    if stage == STAGE_SEE {
        textureStore(output, pixel, vec4(select(value, change, writes_grain), 1.0));
        return;
    }

    // What the positive makes of that light
    if stage != STAGE_VIEW {
        if grained {
            change = respond_change(value, change);
        }
        value = sample_lut(log_light(value));
    }
    if stage == STAGE_RESPOND {
        textureStore(output, pixel, vec4(select(value, change, writes_grain), 1.0));
        return;
    }

    // Grain rides on the channel values, before the matrix
    var linear: vec3<f32>;
    if params.direct != 0u {
        linear = transform(params.to_rgb, value + change);
    } else {
        var xyz = seen(POSITIVE, value);
        if grained {
            xyz += seen_change(POSITIVE, value, change);
        }
        linear = transform(params.to_rgb, xyz) + params.flare;
    }

    // Negative light does not exist
    let code = encode(max(linear, vec3(0.0)));

    textureStore(output, pixel, vec4(code, 1.0));
}
