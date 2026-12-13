// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use std::error::Error;

/// Excel-compatible `T.INV.2T` that returns the inverse of the two-tailed Student's t-distribution.
/// - `probability`: the two-tailed probability associated with the t-distribution (0 to 1, exclusive).
/// - `degrees_freedom`: degrees of freedom (must be > 0).
///
/// Returns the positive t-value such that the two-tailed probability equals the input probability,
/// or an error when inputs are outside the allowed range.
pub fn codcel_t_inv_2t(
    probability: f64,
    degrees_freedom: f64,
) -> Result<f64, Box<dyn Error + Send + Sync>> {
    // Excel truncates the degrees of freedom first: 0.5 is 0, #NUM!.
    let degrees_freedom = degrees_freedom.trunc();
    crate::maths::check_values::check_distribution_parameters("T.INV.2T", &[degrees_freedom])?;
    // A two-tailed probability of 1 is the centre, 0: T.INV.2T(1, 10) is 0 in Excel.
    if probability <= 0.0 || probability > 1.0 {
        return Err("#NUM! T.INV.2T: Probability must be greater than 0 and at most 1.".into());
    }
    if degrees_freedom <= 0.0 {
        return Err("#NUM! T.INV.2T: Degrees of freedom must be greater than 0.".into());
    }

    // The t with P(T > t) = probability / 2, to full precision (statrs' inverse is good to
    // about 1e-13).
    crate::statistical::students_t::t_inv_upper(probability / 2.0, degrees_freedom)
}

pub fn codcel_t_inv_2t_vec(inputs: Vec<f64>) -> Result<f64, Box<dyn Error + Send + Sync>> {
    if inputs.len() != 2 {
        return Err("T.INV.2T: Must have 2 parameters.".into());
    }

    codcel_t_inv_2t(inputs[0], inputs[1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_t_inv_2t_basic() {
        // =T.INV.2T(0.05, 10) in US format
        // =T.INV.2T(0,05; 10) in German format
        let result = codcel_t_inv_2t(0.05, 10.0).unwrap();
        println!("{result}");
        assert!((result - 2.2281388519649).abs() < 0.0001);
    }

    #[test]
    fn test_t_inv_2t_different_probability() {
        // =T.INV.2T(0.1, 10) in US format
        // =T.INV.2T(0,1; 10) in German format
        let result = codcel_t_inv_2t(0.1, 10.0).unwrap();
        println!("{result}");
        assert!((result - 1.8124611228107).abs() < 0.0001);
    }

    #[test]
    fn test_t_inv_2t_different_degrees() {
        // =T.INV.2T(0.05, 20) in US format
        // =T.INV.2T(0,05; 20) in German format
        let result = codcel_t_inv_2t(0.05, 20.0).unwrap();
        println!("{result}");
        assert!((result - 2.0859634472658).abs() < 0.0001);
    }

    #[test]
    fn test_t_inv_2t_large_degrees() {
        // =T.INV.2T(0.05, 100) in US format
        // =T.INV.2T(0,05; 100) in German format
        let result = codcel_t_inv_2t(0.05, 100.0).unwrap();
        println!("{result}");
        assert!((result - 1.9839792323667).abs() < 0.0001);
    }

    #[test]
    fn test_t_inv_2t_small_probability() {
        // =T.INV.2T(0.01, 10) in US format
        // =T.INV.2T(0,01; 10) in German format
        let result = codcel_t_inv_2t(0.01, 10.0).unwrap();
        println!("{result}");
        assert!((result - 3.1692677795869).abs() < 0.0001);
    }

    #[test]
    fn test_t_inv_2t_invalid_probability_zero() {
        // Probability of 0 should return an error
        let result = codcel_t_inv_2t(0.0, 10.0);
        assert!(result.is_err());
    }

    #[test]
    fn test_t_inv_2t_invalid_probability_one() {
        // =T.INV.2T(1, 10) is 0 in Excel; a probability above 1 is #NUM!
        assert_eq!(codcel_t_inv_2t(1.0, 10.0).unwrap(), 0.0);
        assert!(codcel_t_inv_2t(1.1, 10.0).is_err());
    }

    #[test]
    fn test_t_inv_2t_invalid_degrees_zero() {
        // Degrees of freedom of 0 should return an error
        let result = codcel_t_inv_2t(0.05, 0.0);
        assert!(result.is_err());
    }

    #[test]
    fn test_t_inv_2t_invalid_degrees_negative() {
        // Negative degrees of freedom should return an error
        let result = codcel_t_inv_2t(0.05, -1.0);
        assert!(result.is_err());
    }

    #[test]
    fn test_t_inv_2t_error_kinds() {
        use crate::excel_error::ExcelError;
        // =T.INV.2T(0,1)
        let err = codcel_t_inv_2t(0.0, 1.0).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
    }

    #[test]
    fn excel_truncates_df_and_allows_a_probability_of_1() {
        // =T.INV.2T(0.5, 0.5) is #NUM! in Excel; =T.INV.2T(1, 10) is 0
        let err = codcel_t_inv_2t(0.5, 0.5).unwrap_err();
        assert_eq!(
            crate::excel_error::ExcelError::from_err(err.as_ref()),
            crate::excel_error::ExcelError::Num,
            "{err}"
        );
        assert_eq!(codcel_t_inv_2t(1.0, 10.0).unwrap(), 0.0);
        // =T.INV.2T(0.05, 49) is 2.0095752371292397 (mpmath)
        assert!((codcel_t_inv_2t(0.05, 49.0).unwrap() - 2.009_575_237_129_239_7).abs() < 4e-15);
    }
}
