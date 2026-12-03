// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::compensated_sum::{CompensatedSum, CompensatedSumExt};
use std::error::Error;

/// Excel-compatible `CORREL` that returns the correlation coefficient between two data sets.
/// - `x`: the first array of values.
/// - `y`: the second array of values (must have the same length as `x`).
///
/// Returns the Pearson correlation coefficient (between -1 and 1),
/// or an error when arrays are empty, have different lengths, or have zero variance.
pub fn codcel_correl(x: Vec<f64>, y: Vec<f64>) -> Result<f64, Box<dyn Error + Send + Sync>> {
    // Input validation
    if x.is_empty() || y.is_empty() {
        return Err("#DIV/0! CORREL: Input arrays must not be empty.".into());
    }
    if x.len() != y.len() {
        return Err("#N/A CORREL: Input arrays must have the same length.".into());
    }

    // Calculate means
    let x_mean = x.iter().compensated_sum() / x.len() as f64;
    let y_mean = y.iter().compensated_sum() / y.len() as f64;

    // Calculate the correlation components
    let mut numerator = CompensatedSum::new();
    let mut x_denominator = CompensatedSum::new();
    let mut y_denominator = CompensatedSum::new();

    for (&x_val, &y_val) in x.iter().zip(y.iter()) {
        let x_diff = x_val - x_mean;
        let y_diff = y_val - y_mean;
        numerator.add(x_diff * y_diff);
        x_denominator.add(x_diff.powi(2));
        y_denominator.add(y_diff.powi(2));
    }

    if x_denominator.total() == 0.0 || y_denominator.total() == 0.0 {
        return Err("#DIV/0! CORREL: Division by zero.".into());
    }

    // Calculate and return the correlation coefficient
    Ok(numerator.total()
        / (crate::portable_math::sqrt(x_denominator.total())
            * crate::portable_math::sqrt(y_denominator.total())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_correl_positive_correlation() {
        // =CORREL({3,4,5,6,7},{8,9,10,11,12}) in US format
        // =CORREL({3;4;5;6;7};{8;9;10;11;12}) in German format
        let x = vec![3.0, 4.0, 5.0, 6.0, 7.0];
        let y = vec![8.0, 9.0, 10.0, 11.0, 12.0];
        let result = codcel_correl(x, y).unwrap();
        assert!((result - 1.0).abs() < 0.0000001);
    }

    #[test]
    fn test_correl_negative_correlation() {
        // =CORREL({3,4,5,6,7},{12,11,10,9,8}) in US format
        // =CORREL({3;4;5;6;7};{12;11;10;9;8}) in German format
        let x = vec![3.0, 4.0, 5.0, 6.0, 7.0];
        let y = vec![12.0, 11.0, 10.0, 9.0, 8.0];
        let result = codcel_correl(x, y).unwrap();
        assert!((result - (-1.0)).abs() < 0.0000001);
    }

    #[test]
    fn test_correl_no_correlation() {
        // =CORREL({3,4,5,6,7},{10,8,12,9,11}) in US format
        // =CORREL({3;4;5;6;7};{10;8;12;9;11}) in German format
        let x = vec![3.0, 4.0, 5.0, 6.0, 7.0];
        let y = vec![10.0, 8.0, 12.0, 9.0, 11.0];
        let result = codcel_correl(x, y).unwrap();
        println!("{result}");
        assert!((result - 0.3).abs() < 0.0001);
    }

    #[test]
    fn test_correl_partial_correlation() {
        // =CORREL({3,4,5,6,7},{8,7,9,10,12}) in US format
        // =CORREL({3;4;5;6;7};{8;7;9;10;12}) in German format
        let x = vec![3.0, 4.0, 5.0, 6.0, 7.0];
        let y = vec![8.0, 7.0, 9.0, 10.0, 12.0];
        let result = codcel_correl(x, y).unwrap();
        println!("{result}");
        assert!((result - 0.904194).abs() < 0.0001);
    }

    #[test]
    fn test_correl_single_pair() {
        // =CORREL({5},{10}) in US format
        // =CORREL({5};{10}) in German format
        let x = vec![5.0];
        let y = vec![10.0];
        // With a single pair, correlation is undefined (division by zero)
        let result = codcel_correl(x, y);
        assert!(result.is_err());
    }

    #[test]
    fn test_correl_empty_arrays() {
        // Empty arrays should return an error
        let x: Vec<f64> = vec![];
        let y: Vec<f64> = vec![];
        let result = codcel_correl(x, y);
        assert!(result.is_err());
    }

    #[test]
    fn test_correl_different_lengths() {
        // Arrays of different lengths should return an error
        let x = vec![3.0, 4.0, 5.0];
        let y = vec![8.0, 9.0, 10.0, 11.0];
        let result = codcel_correl(x, y);
        assert!(result.is_err());
    }

    #[test]
    fn test_correl_constant_array() {
        // When one array is constant, correlation is undefined (division by zero)
        let x = vec![5.0, 5.0, 5.0, 5.0];
        let y = vec![8.0, 9.0, 10.0, 11.0];
        let result = codcel_correl(x, y);
        assert!(result.is_err());
    }

    #[test]
    fn test_correl_error_kinds() {
        use crate::excel_error::ExcelError;
        // =CORREL of two empty ranges
        let err = codcel_correl(vec![], vec![]).unwrap_err();
        assert_eq!(
            ExcelError::from_err(err.as_ref()),
            ExcelError::Div0,
            "{err}"
        );
        // =CORREL({1;2},{1})
        let err = codcel_correl(vec![1.0, 2.0], vec![1.0]).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Na, "{err}");
    }
}
