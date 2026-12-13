// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

//! The inverse of Student's t distribution, shared by T.INV, T.INV.2T, TINV and CONFIDENCE.T.

use statrs::distribution::{Continuous, ContinuousCDF, StudentsT};

/// `Γ(a + 1/2) / Γ(a)`, to a few ulps: from the gamma function while it is in range, then from
/// its asymptotic series (the error of the terms kept is below 1e-17 from a = 100).
fn gamma_half_ratio(a: f64) -> f64 {
    if a < 100.0 {
        return libm::tgamma(a + 0.5) / libm::tgamma(a);
    }
    const C: [f64; 7] = [
        1.0,
        -1.0 / 8.0,
        1.0 / 128.0,
        5.0 / 1024.0,
        -21.0 / 32768.0,
        -399.0 / 262_144.0,
        869.0 / 4_194_304.0,
    ];
    let inverse = 1.0 / a;
    let series = C.iter().rev().fold(0.0, |sum, c| sum * inverse + c);
    a.sqrt() * series
}

/// The continued fraction of the regularized incomplete beta function `I_x(a, b)` (modified
/// Lentz), as in Numerical Recipes' `betacf`.
fn beta_continued_fraction(a: f64, b: f64, x: f64) -> f64 {
    const TINY: f64 = 1e-300;
    let (qab, qap, qam) = (a + b, a + 1.0, a - 1.0);
    let mut c = 1.0;
    let mut d = 1.0 - qab * x / qap;
    if d.abs() < TINY {
        d = TINY;
    }
    d = 1.0 / d;
    let mut h = d;
    for m in 1..10_000 {
        let m = f64::from(m);
        let m2 = 2.0 * m;
        let aa = m * (b - m) * x / ((qam + m2) * (a + m2));
        d = 1.0 + aa * d;
        if d.abs() < TINY {
            d = TINY;
        }
        c = 1.0 + aa / c;
        if c.abs() < TINY {
            c = TINY;
        }
        d = 1.0 / d;
        h *= d * c;
        let aa = -(a + m) * (qab + m) * x / ((a + m2) * (qap + m2));
        d = 1.0 + aa * d;
        if d.abs() < TINY {
            d = TINY;
        }
        c = 1.0 + aa / c;
        if c.abs() < TINY {
            c = TINY;
        }
        d = 1.0 / d;
        let delta = d * c;
        h *= delta;
        if (delta - 1.0).abs() <= f64::EPSILON / 2.0 {
            break;
        }
    }
    h
}

/// `P(T > t)` for `df` degrees of freedom, `0.5 · I_x(df/2, 1/2)` with `x = df / (df + t²)`.
///
/// statrs' incomplete beta takes its prefactor from `exp(lnΓ(a+b) - lnΓ(a) - lnΓ(b) + ..)`, a
/// sum of terms near 50 for 49 degrees of freedom whose rounding leaves 1e-13: here the gamma
/// ratio is computed directly and the powers from `ln(1 + t²/df)`, so the tail is good to a
/// few ulps.
fn upper_tail(t: f64, df: f64) -> f64 {
    if t < 0.0 {
        return 1.0 - upper_tail(-t, df);
    }
    let (a, b) = (df / 2.0, 0.5);
    let t2 = t * t;
    // x = df / (df + t²) and y = 1 - x = t² / (df + t²), each without a subtraction.
    let x = df / (df + t2);
    let y = t2 / (df + t2);
    let ln_x = -libm::log1p(t2 / df);
    // x^a · y^b / B(a, b), with B(a, 1/2) = Γ(a) · √π / Γ(a + 1/2).
    let front = crate::portable_math::exp(a * ln_x) * y.sqrt() * gamma_half_ratio(a)
        / std::f64::consts::PI.sqrt();
    let i_x = if x < (a + 1.0) / (a + b + 2.0) {
        front * beta_continued_fraction(a, b, x) / a
    } else {
        1.0 - front * beta_continued_fraction(b, a, y) / b
    };
    0.5 * i_x
}

/// The `t` with `P(T > t) = q` for `df` degrees of freedom, `q` in `(0, 1)`, `df > 0`.
///
/// statrs' `inverse_cdf` inverts the incomplete beta function to about 1e-13
/// (`CONFIDENCE.T(0.05, 2, 50)` was 2.3e-13 off, where Excel is exact): a few Newton steps on
/// the upper tail take it to full precision.
pub(crate) fn t_inv_upper(
    q: f64,
    df: f64,
) -> Result<f64, Box<dyn std::error::Error + Send + Sync>> {
    if q > 0.5 {
        // 1 - q is exact for q in [0.5, 1] (Sterbenz), and the distribution is symmetric.
        return Ok(-t_inv_upper(1.0 - q, df)?);
    }
    let distribution = StudentsT::new(0.0, 1.0, df)?;
    let mut t = distribution.inverse_cdf(1.0 - q);
    for _ in 0..4 {
        let density = distribution.pdf(t);
        let step = (upper_tail(t, df) - q) / density;
        if !step.is_finite() {
            break;
        }
        t += step;
        if step.abs() <= t.abs() * 1e-16 {
            break;
        }
    }
    Ok(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() <= b.abs() * 2e-15
    }

    #[test]
    fn the_upper_quantile_is_exact() {
        // Reference values from mpmath at 40 digits.
        // T.INV.2T(0.05, 49) = 2.0095752371292396...
        assert!(close(t_inv_upper(0.025, 49.0).unwrap(), 2.0095752371292397));
        assert!(close(t_inv_upper(0.25, 49.0).unwrap(), 0.6795296452626508));
        assert!(close(
            t_inv_upper(0.975, 49.0).unwrap(),
            -2.0095752371292397
        ));
        assert!(close(t_inv_upper(0.25, 10.0).unwrap(), 0.6998120613124317));
        assert!(close(t_inv_upper(0.025, 10.0).unwrap(), 2.228138851986275));
        assert!(close(t_inv_upper(1e-10, 3.0).unwrap(), 2225.7692846830932));
        assert!(close(t_inv_upper(0.4, 1.0).unwrap(), 0.32491969623290623));
        assert!(close(t_inv_upper(0.001, 2.0).unwrap(), 22.327124770119877));
        assert!(close(t_inv_upper(0.3, 1e6).unwrap(), 0.5244006798602089));
    }
}
