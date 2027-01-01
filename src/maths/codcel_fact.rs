// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use std::error::Error;

/// Excel-compatible `FACT` that returns the factorial of a number.
/// - `value`: a number that is not negative. What is after its decimal point is left out.
///
/// Returns value! or `#NUM!` for a negative number or one over 170.
pub fn codcel_fact(value: f64) -> Result<f64, Box<dyn Error + Send + Sync>> {
    if value < 0.0 {
        return Err(format!("#NUM! FACT: {value} is negative").into());
    }
    if value.trunc() > 170.0 {
        return Err(format!("#NUM! FACT: the factorial of {value} is too large").into());
    }
    Ok((2..=value as u32).map(f64::from).product())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Excel's `FACT` of each.
    #[test]
    fn factorials_up_to_170() {
        for (value, result) in [
            (0.0, 1.0),
            (1.0, 1.0),
            (5.0, 120.0),
            (10.0, 3_628_800.0),
            // Past the whole numbers of 32 bits
            (13.0, 6_227_020_800.0),
            (20.9, 2_432_902_008_176_640_000.0),
        ] {
            assert_eq!(codcel_fact(value).unwrap(), result);
        }
        let largest = codcel_fact(170.0).unwrap();
        assert!((largest / 7.257415615307994e306 - 1.0).abs() < 1e-14);
    }

    #[test]
    fn others_are_errors() {
        for value in [-1.0, -0.5, 171.0] {
            assert!(codcel_fact(value)
                .unwrap_err()
                .to_string()
                .starts_with("#NUM!"));
        }
    }
}
