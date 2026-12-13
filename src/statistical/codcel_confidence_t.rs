// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use std::error::Error;

/// Excel-compatible `CONFIDENCE.T` that returns the confidence interval for a population mean using Student's t-distribution.
/// - `alpha`: the significance level (0 to 1, exclusive).
/// - `standard_deviation`: the sample standard deviation (must be > 0).
/// - `size`: the sample size (must be > 1).
///
/// Returns the margin of error for a confidence interval at the (1 - alpha) confidence level,
/// or an error when inputs are outside the allowed range.
pub fn codcel_confidence_t(
    alpha: f64,
    standard_deviation: f64,
    size: i32,
) -> Result<f64, Box<dyn Error + Send + Sync>> {
    // Input validation
    // CONFIDENCE.T(0, 2, 50) is #NUM! in Excel, not an infinite interval.
    if !(alpha > 0.0 && alpha < 1.0) {
        return Err("#NUM! CONFIDENCE.T: Alpha must be in the range (0, 1).".into());
    }
    if standard_deviation <= 0.0 {
        return Err("#NUM! CONFIDENCE.T: Standard deviation must be greater than 0.".into());
    }
    if size <= 1 {
        // Excel: size = 1 gives #DIV/0!, size < 1 gives #NUM!.
        let kind = if size == 1 { "#DIV/0!" } else { "#NUM!" };
        return Err(format!("{kind} CONFIDENCE.T: Sample size must be greater than 1.").into());
    }

    // Degrees of freedom
    let degrees_of_freedom = (size - 1) as f64;

    // Calculate the t-score for the given alpha and degrees of freedom
    let t = crate::statistical::students_t::t_inv_upper(alpha / 2.0, degrees_of_freedom)
        .map_err(|_| "#NUM! CONFIDENCE.T: Error creating Student's T distribution.")?;

    // Calculate the confidence interval width
    let confidence = t * (standard_deviation / crate::portable_math::sqrt(size as f64));

    Ok(confidence)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_confidence_t_basic() {
        // =CONFIDENCE.T(0.05, 2.5, 50) in US format
        // =CONFIDENCE.T(0,05; 2,5; 50) in German format
        let result = codcel_confidence_t(0.05, 2.5, 50).unwrap();
        assert!((result - 0.7104921387391621).abs() < 0.0000001);
    }

    #[test]
    fn test_confidence_t_high_confidence() {
        // =CONFIDENCE.T(0.01, 2.5, 50) in US format
        // =CONFIDENCE.T(0,01; 2,5; 50) in German format
        let result = codcel_confidence_t(0.01, 2.5, 50).unwrap();
        println!("{result:?}");
        assert!((result - 0.9475061069045437).abs() < 0.0000001);
    }

    #[test]
    fn test_confidence_t_small_sample() {
        // =CONFIDENCE.T(0.05, 2.5, 10) in US format
        // =CONFIDENCE.T(0,05; 2,5; 10) in German format
        let result = codcel_confidence_t(0.05, 2.5, 10).unwrap();
        println!("{result:?}");
        assert!((result - 1.7883922649266606).abs() < 0.0000001);
    }

    #[test]
    fn test_confidence_t_medium_sample() {
        // =CONFIDENCE.T(0.05, 2.5, 30) in US format
        // =CONFIDENCE.T(0,05; 2,5; 30) in German format
        let result = codcel_confidence_t(0.05, 2.5, 30).unwrap();
        assert!((result - 0.9335153418951071).abs() < 0.0000001);
    }

    #[test]
    fn test_confidence_t_small_std_dev() {
        // =CONFIDENCE.T(0.05, 0.1, 50) in US format
        // =CONFIDENCE.T(0,05; 0,1; 50) in German format
        let result = codcel_confidence_t(0.05, 0.1, 50).unwrap();
        assert!((result - 0.028419685549566486).abs() < 0.0000001);
    }

    #[test]
    fn test_confidence_t_invalid_alpha() {
        // Alpha outside (0,1) range
        let result = codcel_confidence_t(1.5, 2.5, 50);
        assert!(result.is_err());
    }

    #[test]
    fn test_confidence_t_invalid_std_dev() {
        // Negative standard deviation
        let result = codcel_confidence_t(0.05, -2.5, 50);
        assert!(result.is_err());
    }

    #[test]
    fn test_confidence_t_invalid_size() {
        // Sample size <= 1
        let result = codcel_confidence_t(0.05, 2.5, 1);
        assert!(result.is_err());
    }

    #[test]
    fn test_confidence_t_error_kinds() {
        use crate::excel_error::ExcelError;
        // =CONFIDENCE.T(0.05,1,1)
        let err = codcel_confidence_t(0.05, 1.0, 1).unwrap_err();
        assert_eq!(
            ExcelError::from_err(err.as_ref()),
            ExcelError::Div0,
            "{err}"
        );
        // =CONFIDENCE.T(0.05,1,0)
        let err = codcel_confidence_t(0.05, 1.0, 0).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
    }

    #[test]
    fn excel_values_and_alpha_0() {
        // =CONFIDENCE.T(0.05, 2, 50) is 0.5683937109914596 in Excel, (0.5, 2, 50)
        // 0.19220000807300436; =CONFIDENCE.T(0, 2, 50) is #NUM!
        let result = codcel_confidence_t(0.05, 2.0, 50).unwrap();
        assert!(
            (result - 0.568_393_710_991_459_6).abs() < 1e-14 * result,
            "{result}"
        );
        let result = codcel_confidence_t(0.5, 2.0, 50).unwrap();
        assert!(
            (result - 0.192_200_008_073_004_36).abs() < 1e-14 * result,
            "{result}"
        );
        let err = codcel_confidence_t(0.0, 2.0, 50).unwrap_err();
        assert_eq!(
            crate::excel_error::ExcelError::from_err(err.as_ref()),
            crate::excel_error::ExcelError::Num,
            "{err}"
        );
    }
}
