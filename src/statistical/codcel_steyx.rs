// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::compensated_sum::{CompensatedSum, CompensatedSumExt};
use std::error::Error;

/// Excel-compatible `STEYX` that returns the standard error of the predicted y-value for each x in a regression.
/// - `known_ys`: the dependent array of known y-values.
/// - `known_xs`: the independent array of known x-values (must have the same length as `known_ys`).
///
/// Returns the standard error of the y estimate for a linear regression,
/// or an error when arrays have different lengths or fewer than 2 data points.
pub fn codcel_steyx(
    known_ys: Vec<f64>,
    known_xs: Vec<f64>,
) -> Result<f64, Box<dyn Error + Send + Sync>> {
    if known_ys.len() != known_xs.len() {
        return Err("#N/A STEYX: The length of known_ys and known_xs must be the same.".into());
    }

    // Excel: fewer than three data points is #DIV/0! (the error divides by n - 2).
    if known_ys.len() < 3 {
        return Err("#DIV/0! STEYX: At least three data points are required.".into());
    }

    let n = known_ys.len() as f64;

    // Compute means
    let mean_y = known_ys.iter().compensated_sum() / n;
    let mean_x = known_xs.iter().compensated_sum() / n;

    // Compute sums for covariance and variance
    let mut sum_covariance = CompensatedSum::new();
    let mut sum_variance_x = CompensatedSum::new();

    for (&y, &x) in known_ys.iter().zip(&known_xs) {
        let dev_y = y - mean_y;
        let dev_x = x - mean_x;

        sum_covariance.add(dev_x * dev_y);
        sum_variance_x.add(dev_x * dev_x);
    }

    if sum_variance_x.total() == 0.0 {
        return Err(
            "#DIV/0! STEYX: Variance of x is zero, standard error cannot be computed.".into(),
        );
    }

    // Calculate slope
    let slope = sum_covariance.total() / sum_variance_x.total();

    // Calculate intercept
    let intercept = mean_y - slope * mean_x;

    // Compute the sum of squared errors
    let sum_squared_errors = known_ys
        .iter()
        .zip(&known_xs)
        .map(|(&y, &x)| {
            let predicted_y = slope * x + intercept;
            (y - predicted_y).powi(2)
        })
        .compensated_sum();

    // Standard error of the estimate
    let steyx = crate::portable_math::sqrt(sum_squared_errors / (n - 2.0));

    Ok(steyx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_steyx_basic() {
        // =STEYX({2,3,4,5,6}, {1,2,3,4,5}) in US format
        // =STEYX({2;3;4;5;6}; {1;2;3;4;5}) in German format
        let known_ys = vec![2.0, 3.0, 4.0, 5.0, 6.0];
        let known_xs = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        let result = codcel_steyx(known_ys, known_xs).unwrap();
        assert!((result - 0.0).abs() < 0.0001);
    }

    #[test]
    fn test_steyx_with_error() {
        // =STEYX({2,3,9,5,6}, {1,2,3,4,5}) in US format
        // =STEYX({2;3;9;5;6}; {1;2;3;4;5}) in German format
        let known_ys = vec![2.0, 3.0, 9.0, 5.0, 6.0];
        let known_xs = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        let result = codcel_steyx(known_ys, known_xs).unwrap();
        println!("{result}");
        assert!((result - 2.581988897471611).abs() < 0.0001);
    }

    #[test]
    fn test_steyx_scattered_data() {
        // =STEYX({2,3,9,1,8}, {7,5,4,5,2}) in US format
        // =STEYX({2;3;9;1;8}; {7;5;4;5;2}) in German format
        let known_ys = vec![2.0, 3.0, 9.0, 1.0, 8.0];
        let known_xs = vec![7.0, 5.0, 4.0, 5.0, 2.0];
        let result = codcel_steyx(known_ys, known_xs).unwrap();
        println!("{result}");
        assert!((result - 2.7988092706244445).abs() < 0.0001);
    }

    #[test]
    fn test_steyx_different_length_arrays() {
        // Different length arrays should return an error
        let known_ys = vec![2.0, 3.0, 4.0, 5.0, 6.0];
        let known_xs = vec![1.0, 2.0, 3.0, 4.0];
        let result = codcel_steyx(known_ys, known_xs);
        println!("{result:?}");
        assert!(result.is_err());
    }

    #[test]
    fn test_steyx_too_few_data_points() {
        // Too few data points should return an error
        let known_ys = vec![2.0];
        let known_xs = vec![1.0];
        let result = codcel_steyx(known_ys, known_xs);
        assert!(result.is_err());
    }

    #[test]
    fn test_steyx_zero_variance_x() {
        // Zero variance in x should return an error
        let known_ys = vec![2.0, 3.0, 4.0, 5.0, 6.0];
        let known_xs = vec![5.0, 5.0, 5.0, 5.0, 5.0];
        let result = codcel_steyx(known_ys, known_xs);
        assert!(result.is_err());
    }

    #[test]
    fn test_steyx_error_kinds() {
        use crate::excel_error::ExcelError;
        // =STEYX({1;2},{1})
        let err = codcel_steyx(vec![1.0, 2.0], vec![1.0]).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Na, "{err}");
        // =STEYX(1,1)
        let err = codcel_steyx(vec![1.0], vec![1.0]).unwrap_err();
        assert_eq!(
            ExcelError::from_err(err.as_ref()),
            ExcelError::Div0,
            "{err}"
        );
    }
}
