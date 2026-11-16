//! Small dense numerics: 3-vectors, 3×3 matrices, least squares.

/// Three numbers: one per colour record, or a tristimulus.
pub type Vec3 = [f64; 3];

/// Row-major 3×3 matrix.
pub type Mat3 = [[f64; 3]; 3];

/// The identity matrix.
pub const IDENTITY: Mat3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// `m · v`.
pub fn mul_vec(m: &Mat3, v: Vec3) -> Vec3 {
    std::array::from_fn(|i| m[i][0] * v[0] + m[i][1] * v[1] + m[i][2] * v[2])
}

/// `a · b`.
pub fn mul_mat(a: &Mat3, b: &Mat3) -> Mat3 {
    std::array::from_fn(|i| {
        std::array::from_fn(|j| (0..3).map(|k| a[i][k] * b[k][j]).sum())
    })
}

/// Inverse by cofactors.
///
/// # Panics
///
/// If the matrix is singular.
pub fn inverse(m: &Mat3) -> Mat3 {
    let cofactor = |i: usize, j: usize| {
        let (a, b) = ((i + 1) % 3, (i + 2) % 3);
        let (c, d) = ((j + 1) % 3, (j + 2) % 3);
        m[a][c] * m[b][d] - m[a][d] * m[b][c]
    };

    let det: f64 = (0..3).map(|j| m[0][j] * cofactor(0, j)).sum();
    assert!(det.abs() > 1e-300, "singular matrix");

    // Adjugate: transpose of the cofactor matrix
    std::array::from_fn(|i| std::array::from_fn(|j| cofactor(j, i) / det))
}

/// Solve the square system `a · x = b` by Gaussian elimination with
/// partial pivoting. `None` if singular.
pub fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();

    for col in 0..n {
        let pivot = (col..n)
            .max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs()))?;
        if a[pivot][col].abs() < 1e-300 {
            return None;
        }
        a.swap(col, pivot);
        b.swap(col, pivot);

        for row in col + 1..n {
            let factor = a[row][col] / a[col][col];
            for k in col..n {
                a[row][k] -= factor * a[col][k];
            }
            b[row] -= factor * b[col];
        }
    }

    let mut x = vec![0.0; n];
    for row in (0..n).rev() {
        let tail: f64 = (row + 1..n).map(|k| a[row][k] * x[k]).sum();
        x[row] = (b[row] - tail) / a[row][row];
    }

    Some(x)
}

/// Linear least squares: minimise `|a · x − b|²` (normal equations).
///
/// `a` is a list of rows. `None` if the columns are dependent.
pub fn least_squares(a: &[Vec<f64>], b: &[f64]) -> Option<Vec<f64>> {
    let n = a[0].len();

    let normal: Vec<Vec<f64>> = (0..n)
        .map(|i| {
            (0..n)
                .map(|j| a.iter().map(|row| row[i] * row[j]).sum())
                .collect()
        })
        .collect();
    let rhs: Vec<f64> = (0..n)
        .map(|i| a.iter().zip(b).map(|(row, b)| row[i] * b).sum())
        .collect();

    solve(normal, rhs)
}

/// Result of [`levenberg_marquardt`].
#[derive(Clone, Debug)]
pub struct Fit {
    /// Parameters at the minimum found.
    pub params: Vec<f64>,
    /// Root mean square of the residuals there.
    pub rms: f64,
}

/// Minimise `Σ residuals(p)²` from the start point `p0`.
///
/// Dense Levenberg–Marquardt with a forward-difference Jacobian: for
/// the handful-of-parameters fits in this crate (MTF models, printer
/// balance). Constrain parameters by transforming them inside
/// `residuals` (e.g. fit `ln σ`).
pub fn levenberg_marquardt(
    p0: &[f64],
    residuals: impl Fn(&[f64]) -> Vec<f64>,
) -> Fit {
    let cost = |r: &[f64]| r.iter().map(|v| v * v).sum::<f64>();

    let n = p0.len();
    let mut p = p0.to_vec();
    let mut r = residuals(&p);
    let mut damping = 1e-3;

    for _ in 0..200 {
        // Jacobian, one column per parameter
        let jacobian: Vec<Vec<f64>> = (0..n)
            .map(|j| {
                let step = 1e-6 * p[j].abs().max(1e-3);
                let mut shifted = p.clone();
                shifted[j] += step;

                let moved = residuals(&shifted);
                moved.iter().zip(&r).map(|(a, b)| (a - b) / step).collect()
            })
            .collect();

        let gradient: Vec<f64> = jacobian
            .iter()
            .map(|col| col.iter().zip(&r).map(|(j, r)| j * r).sum())
            .collect();
        let hessian = |i: usize, j: usize| -> f64 {
            jacobian[i]
                .iter()
                .zip(&jacobian[j])
                .map(|(a, b)| a * b)
                .sum()
        };

        // Raise the damping until a step lowers the cost
        let mut improved = false;
        for _ in 0..30 {
            let normal: Vec<Vec<f64>> = (0..n)
                .map(|i| {
                    (0..n)
                        .map(|j| {
                            let h = hessian(i, j);
                            if i == j {
                                h * (1.0 + damping) + 1e-12
                            } else {
                                h
                            }
                        })
                        .collect()
                })
                .collect();
            let rhs: Vec<f64> = gradient.iter().map(|g| -g).collect();

            let Some(step) = solve(normal, rhs) else {
                damping *= 10.0;
                continue;
            };

            let trial: Vec<f64> =
                p.iter().zip(&step).map(|(p, s)| p + s).collect();
            let trial_r = residuals(&trial);

            if cost(&trial_r).is_finite() && cost(&trial_r) < cost(&r) {
                let gain = cost(&r) - cost(&trial_r);
                let converged = gain < 1e-14 * cost(&r).max(1e-300);

                p = trial;
                r = trial_r;
                damping = (damping * 0.3).max(1e-12);
                improved = !converged;
                break;
            }
            damping *= 10.0;
        }

        if !improved {
            break;
        }
    }

    let rms = (cost(&r) / r.len() as f64).sqrt();
    Fit { params: p, rms }
}

/// Root of a continuous `f` on `[lo, hi]` by bisection.
///
/// `f(lo)` and `f(hi)` must differ in sign; otherwise the end with the
/// smaller `|f|` is returned.
pub fn bisect(mut lo: f64, mut hi: f64, f: impl Fn(f64) -> f64) -> f64 {
    let (f_lo, f_hi) = (f(lo), f(hi));
    if f_lo * f_hi > 0.0 {
        return if f_lo.abs() < f_hi.abs() { lo } else { hi };
    }

    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if (f(mid) > 0.0) == (f_lo > 0.0) {
            lo = mid;
        } else {
            hi = mid;
        }
    }

    0.5 * (lo + hi)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inverse_round_trips() {
        let m = [[2.0, 1.0, 0.0], [0.5, 3.0, 1.0], [0.0, 1.0, 4.0]];
        let product = mul_mat(&m, &inverse(&m));

        for i in 0..3 {
            for j in 0..3 {
                let expected = if i == j { 1.0 } else { 0.0 };
                assert!((product[i][j] - expected).abs() < 1e-12);
            }
        }
    }

    #[test]
    fn lm_fits_an_exponential() {
        // y = 3·exp(−0.7·x)
        let xs: Vec<f64> = (0..20).map(|i| i as f64 * 0.25).collect();
        let ys: Vec<f64> = xs.iter().map(|x| 3.0 * (-0.7 * x).exp()).collect();

        let fit = levenberg_marquardt(&[1.0, -0.1], |p| {
            xs.iter()
                .zip(&ys)
                .map(|(x, y)| p[0] * (p[1] * x).exp() - y)
                .collect()
        });

        assert!((fit.params[0] - 3.0).abs() < 1e-6);
        assert!((fit.params[1] + 0.7).abs() < 1e-6);
        assert!(fit.rms < 1e-8);
    }

    #[test]
    fn bisect_finds_sqrt2() {
        let root = bisect(0.0, 2.0, |x| x * x - 2.0);
        assert!((root - 2f64.sqrt()).abs() < 1e-12);
    }
}
