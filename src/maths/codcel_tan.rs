// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::maths::check_values::check_angle;
use std::error::Error;

/// Excel-compatible `TAN` that returns the tangent of an angle.
/// - `x`: the angle in radians.
///
/// Returns the tangent or an error when the angle is too large.
pub fn codcel_tan(x: f64) -> Result<f64, Box<dyn Error + Send + Sync>> {
    check_angle("TAN", x)?;

    // No number is exactly π/2, so there is always a result: `TAN(PI()/2)` is 1.6E+16 in Excel.
    Ok(crate::portable_math::tan(x))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    #[test]
    fn test_tan_zero() {
        // =TAN(0) in US format
        // =TAN(0) in German format
        let result = codcel_tan(0.0).unwrap();
        assert_eq!(result, 0.0);
    }

    #[test]
    fn test_tan_pi() {
        // =TAN(PI()) in US format
        // =TAN(PI()) in German format
        let result = codcel_tan(PI).unwrap();
        let expected = 0.0;
        let epsilon = 1e-14;
        assert!((result - expected).abs() < epsilon);
    }

    #[test]
    fn test_tan_quarter_pi() {
        // =TAN(PI()/4) in US format
        // =TAN(PI()/4) in German format
        let result = codcel_tan(PI / 4.0).unwrap();
        let expected = 1.0;
        let epsilon = 1e-14;
        assert!((result - expected).abs() < epsilon);
    }

    #[test]
    fn test_tan_third_pi() {
        // =TAN(PI()/3) in US format
        // =TAN(PI()/3) in German format
        let result = codcel_tan(PI / 3.0).unwrap();
        let expected = 1.7320508075688772;
        let epsilon = 1e-14;
        assert!((result - expected).abs() < epsilon);
    }

    #[test]
    fn test_tan_negative_value() {
        // =TAN(-PI()/4) in US format
        // =TAN(-PI()/4) in German format
        let result = codcel_tan(-PI / 4.0).unwrap();
        let expected = -1.0;
        let epsilon = 1e-14;
        assert!((result - expected).abs() < epsilon);
    }

    #[test]
    fn test_tan_arbitrary_value() {
        // =TAN(1) in US format
        // =TAN(1) in German format
        let result = codcel_tan(1.0).unwrap();
        let expected = 1.5574077246549023;
        let epsilon = 1e-14;
        assert!((result - expected).abs() < epsilon);
    }

    #[test]
    fn test_tan_half_pi() {
        // =TAN(PI()/2) in US format - a large number, not an error
        // =TAN(PI()/2) in German format - a large number, not an error
        let result = codcel_tan(PI / 2.0);
        assert!(result.unwrap().abs() > 1e15);
    }

    #[test]
    fn test_tan_three_half_pi() {
        // =TAN(3*PI()/2) in US format - a large number, not an error
        // =TAN(3*PI()/2) in German format - a large number, not an error
        let result = codcel_tan(3.0 * PI / 2.0);
        assert!(result.unwrap().abs() > 1e15);
    }

    #[test]
    fn test_tan_periodicity() {
        // =TAN(PI()/4) in US format
        // =TAN(PI()/4) in German format
        let result1 = codcel_tan(PI / 4.0).unwrap();

        // =TAN(PI()/4 + PI()) in US format
        // =TAN(PI()/4 + PI()) in German format
        let result2 = codcel_tan(PI / 4.0 + PI).unwrap();

        // TAN has a period of π, so TAN(x) = TAN(x + π)
        let epsilon = 1e-14;
        assert!((result1 - result2).abs() < epsilon);
    }

    #[test]
    fn failing_input_gives_the_excel_error_kind() {
        use crate::excel_error::ExcelError;
        let err = codcel_tan(134_217_728.0).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
    }
}
