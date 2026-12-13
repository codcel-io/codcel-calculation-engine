// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use std::error::Error;

/// Excel-compatible `TINV`/`T.INV.2T` function.
/// Returns the two-tailed inverse of the Student's t distribution.
/// - `probability`: two-tailed probability value in `(0, 1)`.
/// - `degrees_freedom`: degrees of freedom (must be greater than 0).
///
/// Returns an error when the probability is outside `(0, 1)` or degrees of freedom are non-positive.
pub fn codcel_t_inv(
    probability: f64,
    degrees_freedom: f64,
) -> Result<f64, Box<dyn Error + Send + Sync>> {
    // Excel truncates the degrees of freedom first: 0.5 is 0, #NUM!.
    let degrees_freedom = degrees_freedom.trunc();
    crate::maths::check_values::check_distribution_parameters("TINV", &[degrees_freedom])?;
    // A two-tailed probability of 1 is the centre, 0: TINV(1, 10) is 0 in Excel.
    if probability <= 0.0 || probability > 1.0 {
        return Err("#NUM! TINV: Probability must be greater than 0 and at most 1.".into());
    }
    if degrees_freedom <= 0.0 {
        return Err("#NUM! TINV: Degrees of freedom must be greater than 0.".into());
    }

    // The t with P(T > t) = probability / 2, to full precision (statrs' inverse is good to
    // about 1e-13).
    crate::statistical::students_t::t_inv_upper(probability / 2.0, degrees_freedom)
}

/// Convenience wrapper for `TINV` that accepts `[probability, degrees_freedom]`.
/// Errors if the vector does not contain exactly two values.
pub fn codcel_t_inv_vec(inputs: Vec<f64>) -> Result<f64, Box<dyn Error + Send + Sync>> {
    if inputs.len() != 2 {
        return Err("TINV: Must have 2 parameters.".into());
    }

    codcel_t_inv(inputs[0], inputs[1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_t_inv_basic() {
        // =TINV(0.05, 10) in US format
        // =TINV(0,05; 10) in German format
        let result = codcel_t_inv(0.05, 10.0).unwrap();
        println!("{result}");
        assert!((result - 2.2281).abs() < 0.001);
    }

    #[test]
    fn test_t_inv_different_df() {
        // =TINV(0.05, 20) in US format
        // =TINV(0,05; 20) in German format
        let result = codcel_t_inv(0.05, 20.0).unwrap();
        println!("{result}");
        assert!((result - 2.0860).abs() < 0.001);
    }

    #[test]
    fn test_t_inv_different_probability() {
        // =TINV(0.01, 10) in US format
        // =TINV(0,01; 10) in German format
        let result = codcel_t_inv(0.01, 10.0).unwrap();
        println!("{result}");
        assert!((result - 3.1693).abs() < 0.001);
    }

    #[test]
    fn test_t_inv_median() {
        // =TINV(0.5, 10) in US format
        // =TINV(0,5; 10) in German format
        let result = codcel_t_inv(0.5, 10.0).unwrap();
        println!("{result}");
        assert!((result - 0.6998120613124311).abs() < 0.001);
    }

    #[test]
    fn test_t_inv_large_df() {
        // =TINV(0.05, 100) in US format
        // =TINV(0,05; 100) in German format
        let result = codcel_t_inv(0.05, 100.0).unwrap();
        println!("{result}");
        assert!((result - 1.9840).abs() < 0.001);
    }

    #[test]
    fn test_t_inv_zero_probability() {
        // =TINV(0, 10) in US format
        // =TINV(0; 10) in German format
        let result = codcel_t_inv(0.0, 10.0);
        assert!(result.is_err());
    }

    #[test]
    fn test_t_inv_one_probability() {
        // =TINV(1, 10) is 0 in Excel
        assert_eq!(codcel_t_inv(1.0, 10.0).unwrap(), 0.0);
    }

    #[test]
    fn test_t_inv_zero_df() {
        // =TINV(0.05, 0) in US format
        // =TINV(0,05; 0) in German format
        let result = codcel_t_inv(0.05, 0.0);
        assert!(result.is_err());
    }

    #[test]
    fn test_t_inv_vec_valid() {
        // Test the vector version with valid input
        let inputs = vec![0.05, 10.0];
        let result = codcel_t_inv_vec(inputs).unwrap();
        println!("{result}");
        assert!((result - 2.2281).abs() < 0.001);
    }

    #[test]
    fn test_t_inv_vec_invalid() {
        // Test the vector version with invalid input (too many parameters)
        let inputs = vec![0.05, 10.0, 2.0];
        let result = codcel_t_inv_vec(inputs);
        assert!(result.is_err());
    }

    #[test]
    fn failing_input_gives_the_excel_error_kind() {
        use crate::excel_error::ExcelError;
        let err = codcel_t_inv(0.0, 0.0).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
    }

    #[test]
    fn excel_truncates_df_and_allows_a_probability_of_1() {
        // =TINV(0.05, 0.5) is #NUM! in Excel; =TINV(1, 10) is 0
        let err = codcel_t_inv(0.05, 0.5).unwrap_err();
        assert_eq!(
            crate::excel_error::ExcelError::from_err(err.as_ref()),
            crate::excel_error::ExcelError::Num,
            "{err}"
        );
        assert_eq!(codcel_t_inv(1.0, 10.0).unwrap(), 0.0);
    }
}
