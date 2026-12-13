// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use std::error::Error;

/// Excel-compatible `T.INV` that returns the inverse of the left-tailed Student's t-distribution.
/// - `probability`: the probability associated with the t-distribution (0 to 1, exclusive).
/// - `degrees_freedom`: degrees of freedom (must be > 0).
///
/// Returns the t-value such that T.DIST(t, df, TRUE) = probability,
/// or an error when inputs are outside the allowed range.
pub fn codcel_t_dot_inv(
    probability: f64,
    degrees_freedom: f64,
) -> Result<f64, Box<dyn Error + Send + Sync>> {
    // Excel truncates the degrees of freedom first: 0.5 is 0, #NUM!.
    let degrees_freedom = degrees_freedom.trunc();
    crate::maths::check_values::check_distribution_parameters("T.INV", &[degrees_freedom])?;
    if probability <= 0.0 || probability >= 1.0 {
        return Err("#NUM! T.INV: Probability must be between 0 and 1 (exclusive).".into());
    }
    if degrees_freedom <= 0.0 {
        return Err("#NUM! T.INV: Degrees of freedom must be greater than 0.".into());
    }

    // P(T < t) = p is P(T > -t) = p, solved to full precision (statrs' inverse is good to
    // about 1e-13).
    Ok(-crate::statistical::students_t::t_inv_upper(
        probability,
        degrees_freedom,
    )?)
}

pub fn codcel_t_dot_inv_vec(inputs: Vec<f64>) -> Result<f64, Box<dyn Error + Send + Sync>> {
    if inputs.len() != 2 {
        return Err("T.INV: Must have 2 parameters.".into());
    }

    codcel_t_dot_inv(inputs[0], inputs[1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_t_dot_inv_basic() {
        // =T.INV(0.9, 10) in US format
        // =T.INV(0,9; 10) in German format
        let result = codcel_t_dot_inv(0.9, 10.0).unwrap();
        assert!((result - 1.3722).abs() < 0.0001);
    }

    #[test]
    fn test_t_dot_inv_large_df() {
        // =T.INV(0.975, 1000) in US format
        // =T.INV(0,975; 1000) in German format
        let result = codcel_t_dot_inv(0.975, 1000.0).unwrap();
        assert!((result - 1.9623).abs() < 0.0001);
    }

    #[test]
    fn test_t_dot_inv_small_df() {
        // =T.INV(0.75, 1) in US format
        // =T.INV(0,75; 1) in German format
        let result = codcel_t_dot_inv(0.75, 1.0).unwrap();
        assert!((result - 1.0000).abs() < 0.0001);
    }

    #[test]
    fn test_t_dot_inv_half_probability() {
        // =T.INV(0.5, 5) in US format
        // =T.INV(0,5; 5) in German format
        let result = codcel_t_dot_inv(0.5, 5.0).unwrap();
        assert!((result - 0.0).abs() < 0.0001);
    }

    #[test]
    fn test_t_dot_inv_small_probability() {
        // =T.INV(0.05, 5) in US format
        // =T.INV(0,05; 5) in German format
        let result = codcel_t_dot_inv(0.05, 5.0).unwrap();
        assert!((result - (-2.0150)).abs() < 0.0001);
    }

    #[test]
    fn test_t_dot_inv_large_probability() {
        // =T.INV(0.95, 5) in US format
        // =T.INV(0,95; 5) in German format
        let result = codcel_t_dot_inv(0.95, 5.0).unwrap();
        assert!((result - 2.0150).abs() < 0.0001);
    }

    #[test]
    fn test_t_dot_inv_zero_probability() {
        // Zero probability should return an error
        let result = codcel_t_dot_inv(0.0, 10.0);
        assert!(result.is_err());
    }

    #[test]
    fn test_t_dot_inv_one_probability() {
        // Probability of 1 should return an error
        let result = codcel_t_dot_inv(1.0, 10.0);
        assert!(result.is_err());
    }

    #[test]
    fn test_t_dot_inv_negative_probability() {
        // Negative probability should return an error
        let result = codcel_t_dot_inv(-0.5, 10.0);
        assert!(result.is_err());
    }

    #[test]
    fn test_t_dot_inv_zero_df() {
        // Zero degrees of freedom should return an error
        let result = codcel_t_dot_inv(0.5, 0.0);
        assert!(result.is_err());
    }

    #[test]
    fn test_t_dot_inv_negative_df() {
        // Negative degrees of freedom should return an error
        let result = codcel_t_dot_inv(0.5, -5.0);
        assert!(result.is_err());
    }

    #[test]
    fn test_t_dot_inv_vec_basic() {
        // =T.INV(0.9, 10) in US format
        // =T.INV(0,9; 10) in German format
        let inputs = vec![0.9, 10.0];
        let result = codcel_t_dot_inv_vec(inputs).unwrap();
        assert!((result - 1.3722).abs() < 0.0001);
    }

    #[test]
    fn test_t_dot_inv_vec_wrong_length() {
        // Wrong number of parameters should return an error
        let inputs = vec![0.9, 10.0, 5.0];
        let result = codcel_t_dot_inv_vec(inputs);
        assert!(result.is_err());
    }

    #[test]
    fn test_t_dot_inv_error_kinds() {
        use crate::excel_error::ExcelError;
        // =T.INV(0,1)
        let err = codcel_t_dot_inv(0.0, 1.0).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
    }

    #[test]
    fn excel_truncates_df_and_the_inverse_is_exact() {
        // =T.INV(0.75, 0.5) is #NUM! in Excel
        let err = codcel_t_dot_inv(0.75, 0.5).unwrap_err();
        assert_eq!(
            crate::excel_error::ExcelError::from_err(err.as_ref()),
            crate::excel_error::ExcelError::Num,
            "{err}"
        );
        // =T.INV(0.025, 49) is -2.0095752371292397 (mpmath)
        assert!((codcel_t_dot_inv(0.025, 49.0).unwrap() + 2.009_575_237_129_239_7).abs() < 4e-15);
    }
}
