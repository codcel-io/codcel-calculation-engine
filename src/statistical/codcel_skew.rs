// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::compensated_sum::CompensatedSumExt;
use std::error::Error;

/// Excel-compatible `SKEW` that returns the skewness of a distribution (sample-based).
/// - `values`: an array of numeric values (must have at least 3 values).
///
/// Returns the skewness, which characterizes the degree of asymmetry of a distribution.
/// A positive skew indicates a tail extending toward more positive values;
/// a negative skew indicates a tail extending toward more negative values.
pub fn codcel_skew(values: Vec<f64>) -> Result<f64, Box<dyn Error + Send + Sync>> {
    // Check for minimum number of values
    if values.len() < 3 {
        return Err("#DIV/0! SKEW: At least 3 values are required to calculate skewness".into());
    }

    // Calculate mean
    let n = values.len() as f64;
    let mean = values.iter().compensated_sum() / n;

    // Calculate standard deviation
    let variance = values.iter().map(|x| (x - mean).powi(2)).compensated_sum() / (n - 1.0);
    let std_dev = crate::portable_math::sqrt(variance);

    if std_dev == 0.0 {
        return Err("#DIV/0! SKEW: The standard deviation is zero.".into());
    }

    // Calculate skewness (Excel's method)
    let skewness = values
        .iter()
        .map(|x| ((x - mean) / std_dev).powi(3))
        .compensated_sum()
        * (n / ((n - 1.0) * (n - 2.0)));

    Ok(skewness)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_skew_symmetric_distribution() {
        // =SKEW({1,2,3,4,5,6,7,8,9}) in US format
        // =SKEW({1;2;3;4;5;6;7;8;9}) in German format
        let values = vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0];
        let result = codcel_skew(values).unwrap();
        assert!((result - 0.0).abs() < 0.0001);
    }

    #[test]
    fn test_skew_positive_skew() {
        // =SKEW({1,2,3,4,5,6,7,8,100}) in US format
        // =SKEW({1;2;3;4;5;6;7;8;100}) in German format
        let values = vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 100.0];
        let result = codcel_skew(values).unwrap();
        println!("{result}");
        assert!(result > 0.0);
        assert!((result - 2.970226993676901).abs() < 0.0001);
    }

    #[test]
    fn test_skew_negative_skew() {
        // =SKEW({100,2,3,4,5,6,7,8,9}) in US format
        // =SKEW({100;2;3;4;5;6;7;8;9}) in German format
        let values = vec![100.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0];
        let result = codcel_skew(values).unwrap();
        println!("{result}");
        assert!((result - 2.9695978941759025).abs() < 0.0001);
    }

    #[test]
    fn test_skew_small_dataset() {
        // =SKEW({3,4,5,2,3,4,5,6,4,7}) in US format
        // =SKEW({3;4;5;2;3;4;5;6;4;7}) in German format
        let values = vec![3.0, 4.0, 5.0, 2.0, 3.0, 4.0, 5.0, 6.0, 4.0, 7.0];
        let result = codcel_skew(values).unwrap();
        assert!((result - 0.3595).abs() < 0.0001);
    }

    #[test]
    fn test_skew_too_few_values() {
        // Too few values should return an error
        let values = vec![1.0, 2.0];
        let result = codcel_skew(values);
        assert!(result.is_err());
    }

    #[test]
    fn test_skew_identical_values() {
        // Identical values should result in a division by zero error
        let values = vec![5.0, 5.0, 5.0, 5.0, 5.0];
        let result = codcel_skew(values);
        assert!(result.unwrap_err().to_string().starts_with("#DIV/0!"));
    }

    #[test]
    fn test_skew_error_kinds() {
        use crate::excel_error::ExcelError;
        // =SKEW(1,2)
        let err = codcel_skew(vec![1.0, 2.0]).unwrap_err();
        assert_eq!(
            ExcelError::from_err(err.as_ref()),
            ExcelError::Div0,
            "{err}"
        );
    }
}
