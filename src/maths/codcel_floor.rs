// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use super::significant::times;
use std::error::Error;

/// Excel-compatible `FLOOR` that rounds a number down to the nearest multiple of significance.
/// - `number`: the value to round.
/// - `significance`: the multiple to round down to.
///
/// Returns the rounded value or an error when significance is zero or signs conflict.
pub fn codcel_floor(number: f64, significance: f64) -> Result<f64, Box<dyn Error + Send + Sync>> {
    // Excel: FLOOR(0, 0) is 0; any other number with a significance of 0 is #DIV/0!.
    if significance == 0.0 && number == 0.0 {
        return Ok(0.0);
    }
    if significance == 0.0 {
        return Err("#DIV/0! FLOOR: Significance cannot be zero".into());
    }

    // Excel returns an error only when number is positive and significance is negative
    if number > 0.0 && significance < 0.0 {
        return Err("#NUM! FLOOR: Significance must be positive if number is positive".into());
    }

    Ok(times(number, significance).floor() * significance)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_floor_positive_number_positive_significance() {
        // =FLOOR(2.5, 1) in US format
        // =FLOOR(2,5; 1) in German format
        let result = codcel_floor(2.5, 1.0).unwrap();
        assert_eq!(result, 2.0);
    }

    #[test]
    fn test_floor_negative_number_negative_significance() {
        // =FLOOR(-2.5, -1) in US format
        // =FLOOR(-2,5; -1) in German format
        let result = codcel_floor(-2.5, -1.0).unwrap();
        assert_eq!(result, -2.0);
    }

    #[test]
    fn test_floor_positive_number_negative_significance() {
        // =FLOOR(2.5, -1) in US format
        // =FLOOR(2,5; -1) in German format
        let result = codcel_floor(2.5, -1.0);
        assert!(result.is_err());
    }

    #[test]
    fn test_floor_negative_number_positive_significance() {
        // =FLOOR(-2.5, 1) in US format
        // =FLOOR(-2,5; 1) in German format
        let result = codcel_floor(-2.5, 1.0).unwrap();
        assert_eq!(result, -3.0);
    }

    #[test]
    fn test_floor_exactly_divisible() {
        // =FLOOR(10, 5) in US format
        // =FLOOR(10; 5) in German format
        let result = codcel_floor(10.0, 5.0).unwrap();
        assert_eq!(result, 10.0);
    }

    #[test]
    fn test_floor_not_exactly_divisible() {
        // =FLOOR(12.34, 0.1) in US format
        // =FLOOR(12,34; 0,1) in German format
        let result = codcel_floor(12.34, 0.1).unwrap();
        let expected = 12.3;
        let epsilon = 1e-14;
        assert!((result - expected).abs() < epsilon);
    }

    #[test]
    fn test_floor_zero_number() {
        // =FLOOR(0, 1.5) in US format
        // =FLOOR(0; 1,5) in German format
        let result = codcel_floor(0.0, 1.5).unwrap();
        assert_eq!(result, 0.0);
    }

    #[test]
    #[should_panic(expected = "#DIV/0! FLOOR: Significance cannot be zero")]
    fn test_floor_zero_significance() {
        assert_eq!(codcel_floor(0.0, 0.0).unwrap(), 0.0);
        // =FLOOR(2.5, 0) in US format - should return an error
        // =FLOOR(2,5; 0) in German format - should return an error
        let _ = codcel_floor(2.5, 0.0).unwrap();
    }

    #[test]
    fn failing_input_gives_the_excel_error_kind() {
        use crate::excel_error::ExcelError;
        let err = codcel_floor(5.0, 0.0).unwrap_err();
        assert_eq!(
            ExcelError::from_err(err.as_ref()),
            ExcelError::Div0,
            "{err}"
        );
        let err = codcel_floor(5.0, -1.0).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
    }
}
