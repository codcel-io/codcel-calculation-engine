// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::maths::check_values::check_angle;
use std::error::Error;

/// Excel-compatible `SEC` that returns the secant of an angle.
/// - `x`: the angle in radians.
///
/// Returns the secant (1/cos) or an error when cos(x) is zero.
pub fn codcel_sec(x: f64) -> Result<f64, Box<dyn Error + Send + Sync>> {
    check_angle("SEC", x)?;
    // No number is exactly π/2, so the cosine is never 0.
    Ok(1.0 / crate::portable_math::cos(x))
}

#[cfg(test)]
mod tests {
    // Literals such as 3.14159 and 1.41421 are Excel-visible values under test,
    // not stand-ins for std::f64::consts.
    #![allow(clippy::approx_constant)]
    use super::*;
    use std::f64::consts::PI;

    #[test]
    fn test_sec_zero() {
        // =SEC(0) in US format
        // =SEC(0) in German format
        let result = codcel_sec(0.0).unwrap();
        assert_eq!(result, 1.0);
    }

    #[test]
    fn test_sec_pi() {
        // =SEC(PI()) in US format
        // =SEC(PI()) in German format
        let result = codcel_sec(PI).unwrap();
        let expected = -1.0;
        let epsilon = 1e-14;
        assert!((result - expected).abs() < epsilon);
    }

    #[test]
    fn test_sec_half_pi() {
        // =SEC(PI()/2) in US format - a large number, not an error
        // =SEC(PI()/2) in German format - a large number, not an error
        let result = codcel_sec(PI / 2.0);
        assert!(result.unwrap().abs() > 1e15);
    }

    #[test]
    fn test_sec_quarter_pi() {
        // =SEC(PI()/4) in US format
        // =SEC(PI()/4) in German format
        let result = codcel_sec(PI / 4.0).unwrap();
        let expected = 1.4142135623730951;
        let epsilon = 1e-14;
        assert!((result - expected).abs() < epsilon);
    }

    #[test]
    fn test_sec_negative_pi() {
        // =SEC(-PI()) in US format
        // =SEC(-PI()) in German format
        let result = codcel_sec(-PI).unwrap();
        let expected = -1.0;
        let epsilon = 1e-14;
        assert!((result - expected).abs() < epsilon);
    }

    #[test]
    fn test_sec_two_pi() {
        // =SEC(2*PI()) in US format
        // =SEC(2*PI()) in German format
        let result = codcel_sec(2.0 * PI).unwrap();
        let expected = 1.0;
        let epsilon = 1e-14;
        assert!((result - expected).abs() < epsilon);
    }

    #[test]
    fn test_sec_arbitrary_value() {
        // =SEC(1) in US format
        // =SEC(1) in German format
        let result = codcel_sec(1.0).unwrap();
        let expected = 1.8508157176809255;
        let epsilon = 1e-14;
        assert!((result - expected).abs() < epsilon);
    }

    #[test]
    fn test_sec_three_half_pi() {
        // =SEC(3*PI()/2) in US format - a large number, not an error
        // =SEC(3*PI()/2) in German format - a large number, not an error
        let result = codcel_sec(3.0 * PI / 2.0);
        assert!(result.unwrap().abs() > 1e15);
    }

    #[test]
    fn failing_input_gives_the_excel_error_kind() {
        use crate::excel_error::ExcelError;
        let err = codcel_sec(134_217_728.0).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
    }
}
