// Dye amounts of the negative → encoded output RGB.
//
// Mirrors `emulsion_core::render::print`: the negative seen by a
// printer or a scanner, wavelength by wavelength, then the print seen
// by an observer, or the scan taken straight to RGB.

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
    /// `NEGATIVE` under the printer or scanner, `POSITIVE` under the
    /// viewing light.
    stacks: array<array<Band, BANDS>, 2>,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> lut: Lut;
@group(0) @binding(2) var source: texture_2d<f32>;
@group(0) @binding(3) var output: texture_storage_2d<rgba32float, write>;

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

    // What each printer or scanner channel sees, and makes of it
    let transmitted = max(seen(NEGATIVE, at(source, pixel)), vec3(DARKEST));
    let value = sample_lut(log10(transmitted));

    var linear: vec3<f32>;
    if params.direct != 0u {
        linear = transform(params.to_rgb, value);
    } else {
        let xyz = seen(POSITIVE, value);
        linear = transform(params.to_rgb, xyz) + params.flare;
    }

    // Negative light does not exist
    let code = encode(max(linear, vec3(0.0)));

    textureStore(output, pixel, vec4(code, 1.0));
}
