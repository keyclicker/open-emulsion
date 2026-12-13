//! Deterministic per-pixel noise, identical on CPU and GPU.

/// PCG output permutation of a 32-bit state (Jarzynski & Olano 2020).
pub fn hash(v: u32) -> u32 {
    let state = v.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    let word =
        ((state >> ((state >> 28) + 4)) ^ state).wrapping_mul(277_803_737);

    (word >> 22) ^ word
}

/// A standard normal variate for pixel `(x, y)` of `channel`: any
/// number, each an independent field.
///
/// Box–Muller on two hashed uniforms. The same integer arithmetic
/// runs in the shader, so both sides draw the same grain.
pub fn gaussian(x: u32, y: u32, channel: u32, seed: u32) -> f32 {
    let key = hash(x ^ hash(y ^ hash(channel ^ hash(seed))));

    // 24 bits each: exactly representable in f32, never 0 for `radius`
    let u1 = ((hash(key) >> 8) as f32 + 1.0) / 16_777_216.0;
    let u2 = (hash(key ^ 0x9e37_79b9) >> 8) as f32 / 16_777_216.0;

    (-2.0 * u1.ln()).sqrt() * (std::f32::consts::TAU * u2).cos()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gaussian_has_unit_variance_and_no_mean() {
        let n = 200_000u32;
        let (mut sum, mut squares) = (0.0f64, 0.0f64);

        for i in 0..n {
            let v = gaussian(i % 500, i / 500, 1, 42) as f64;
            sum += v;
            squares += v * v;
        }

        let mean = sum / n as f64;
        let variance = squares / n as f64 - mean * mean;

        assert!(mean.abs() < 0.01, "mean {mean}");
        assert!((variance - 1.0).abs() < 0.02, "variance {variance}");
    }

    #[test]
    fn channels_and_seeds_decorrelate() {
        let correlation = |a: (u32, u32), b: (u32, u32)| {
            let n = 50_000u32;
            (0..n)
                .map(|i| {
                    let (x, y) = (i % 250, i / 250);
                    (gaussian(x, y, a.0, a.1) * gaussian(x, y, b.0, b.1)) as f64
                })
                .sum::<f64>()
                / n as f64
        };

        assert!(correlation((0, 1), (1, 1)).abs() < 0.02);
        assert!(correlation((0, 1), (0, 2)).abs() < 0.02);
    }
}
