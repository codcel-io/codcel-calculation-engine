// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use std::error::Error;

/// Excel-compatible `FACTDOUBLE` that returns the double factorial of a number.
/// - `n`: a number from -1. What is after its decimal point is left out.
///
/// Returns n!! (n × (n-2) × (n-4) × ... × 2 or 1) or `#NUM!` for a number under -1 or over 300.
pub fn codcel_fact_double(n: f64) -> Result<f64, Box<dyn Error + Send + Sync>> {
    if n < -1.0 {
        return Err(format!("#NUM! FACTDOUBLE: {n} is negative").into());
    }
    if n.trunc() > 300.0 {
        return Err(format!("#NUM! FACTDOUBLE: the double factorial of {n} is too large").into());
    }
    let n = n as i32;
    Ok((1..=n).rev().step_by(2).map(f64::from).product())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Excel's `FACTDOUBLE` of each.
    #[test]
    fn double_factorials_up_to_300() {
        for (value, result) in [
            (-1.0, 1.0),
            (-0.5, 1.0),
            (0.0, 1.0),
            (1.0, 1.0),
            (6.0, 48.0),
            (7.9, 105.0),
            (20.0, 3_715_891_200.0),
        ] {
            assert_eq!(codcel_fact_double(value).unwrap(), result);
        }
        assert!(codcel_fact_double(300.0).unwrap() > 8.1e307);
    }

    #[test]
    fn others_are_errors() {
        for value in [-2.0, -1.5, 301.0] {
            assert!(codcel_fact_double(value)
                .unwrap_err()
                .to_string()
                .starts_with("#NUM!"));
        }
    }
}
