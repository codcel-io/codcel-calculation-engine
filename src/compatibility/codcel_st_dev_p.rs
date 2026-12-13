// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::compensated_sum::CompensatedSumExt;
/// Excel-compatible `STDEVP`/`STDEV.P` function.
/// Returns the population standard deviation (uses `n` in the denominator).
/// - `array`: array of numeric values (must not be empty).
///
/// Returns an error when the array is empty.
pub fn codcel_st_dev_p(array: Vec<f64>) -> Result<f64, Box<dyn std::error::Error + Send + Sync>> {
    if array.is_empty() {
        return Err("#DIV/0! STDEVP: Array cannot be empty".into());
    }

    let mean = array.iter().compensated_sum() / array.len() as f64;
    let variance = array.iter().map(|&x| (x - mean).powi(2)).compensated_sum() / array.len() as f64;

    Ok(crate::portable_math::sqrt(variance))
}

#[cfg(test)]
mod tests {
    // Literals such as 3.14159 and 1.41421 are Excel-visible values under test,
    // not stand-ins for std::f64::consts.
    #![allow(clippy::approx_constant)]
    use super::*;

    #[test]
    fn test_st_dev_p_basic() {
        // =STDEVP({1,2,3,4,5}) in US format
        // =STDEVP({1;2;3;4;5}) in German format
        let result = codcel_st_dev_p(vec![1.0, 2.0, 3.0, 4.0, 5.0]).unwrap();
        println!("{result}");
        assert!((result - 1.4142135).abs() < 0.0001);
    }

    #[test]
    fn test_st_dev_p_larger_array() {
        // =STDEVP({10,20,30,40,50,60,70,80,90,100}) in US format
        // =STDEVP({10;20;30;40;50;60;70;80;90;100}) in German format
        let result = codcel_st_dev_p(vec![
            10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0, 90.0, 100.0,
        ])
        .unwrap();
        println!("{result}");
        assert!((result - 28.7228).abs() < 0.0001);
    }

    #[test]
    fn test_st_dev_p_decimal_values() {
        // =STDEVP({1.5,2.5,3.5,4.5,5.5}) in US format
        // =STDEVP({1,5;2,5;3,5;4,5;5,5}) in German format
        let result = codcel_st_dev_p(vec![1.5, 2.5, 3.5, 4.5, 5.5]).unwrap();
        println!("{result}");
        assert!((result - 1.4142135).abs() < 0.0001);
    }

    #[test]
    fn test_st_dev_p_negative_values() {
        // =STDEVP({-5,-4,-3,-2,-1}) in US format
        // =STDEVP({-5;-4;-3;-2;-1}) in German format
        let result = codcel_st_dev_p(vec![-5.0, -4.0, -3.0, -2.0, -1.0]).unwrap();
        println!("{result}");
        assert!((result - 1.4142135).abs() < 0.0001);
    }

    #[test]
    fn test_st_dev_p_mixed_values() {
        // =STDEVP({-2,-1,0,1,2}) in US format
        // =STDEVP({-2;-1;0;1;2}) in German format
        let result = codcel_st_dev_p(vec![-2.0, -1.0, 0.0, 1.0, 2.0]).unwrap();
        println!("{result}");
        assert!((result - 1.4142135).abs() < 0.0001);
    }

    #[test]
    fn test_st_dev_p_single_element() {
        // =STDEVP({1}) in US format
        // =STDEVP({1}) in German format
        let result = codcel_st_dev_p(vec![1.0]).unwrap();
        println!("{result}");
        assert_eq!(result, 0.0);
    }

    #[test]
    fn test_st_dev_p_empty_array() {
        // =STDEVP({}) in US format
        // =STDEVP({}) in German format
        let result = codcel_st_dev_p(vec![]);
        assert!(result.is_err());
    }

    #[test]
    fn failing_input_gives_the_excel_error_kind() {
        use crate::excel_error::ExcelError;
        let err = codcel_st_dev_p(vec![]).unwrap_err();
        assert_eq!(
            ExcelError::from_err(err.as_ref()),
            ExcelError::Div0,
            "{err}"
        );
    }
}
