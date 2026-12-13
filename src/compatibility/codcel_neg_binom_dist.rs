// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::statistical::neg_binom_pmf::neg_binom_pmf;
use std::error::Error;

/// Excel-compatible `NEGBINOMDIST`/`NEGBINOM.DIST` function.
/// Returns the probability mass of observing failures before achieving successes.
/// - `failures`: number of failures (must be non-negative).
/// - `successes`: threshold number of successes (must be non-negative).
/// - `probability`: probability of success on each trial, in `[0, 1]`.
///
/// Returns an error on negative counts or probabilities outside `[0, 1]`.
pub fn codcel_neg_binom_dist(
    failures: i32,
    successes: i32,
    probability: f64,
) -> Result<f64, Box<dyn Error + Send + Sync>> {
    // Input validation
    if failures < 0 {
        return Err("#NUM! NEGBINOMDIST: Failures cannot be negative.".into());
    }

    if successes < 0 {
        return Err("#NUM! NEGBINOMDIST: Successes cannot be negative.".into());
    }

    // Excel excludes both ends: NEGBINOMDIST(10, 5, 0) and NEGBINOMDIST(10, 5, 1) are #NUM!.
    if !(probability > 0.0 && probability < 1.0) {
        return Err(
            "#NUM! NEGBINOMDIST: Probability must be greater than 0 and less than 1.".into(),
        );
    }

    // Delegate to the PMF calculation
    neg_binom_pmf(failures as u32, successes as u32, probability)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_neg_binom_dist_basic() {
        // =NEGBINOMDIST(10, 5, 0.25) in US format
        // =NEGBINOMDIST(10; 5; 0,25) in German format
        let result = codcel_neg_binom_dist(10, 5, 0.25).unwrap();
        println!("{result}");
        assert!((result - 0.0550486).abs() < 0.0001);
    }

    #[test]
    fn test_neg_binom_dist_zero_failures() {
        // =NEGBINOMDIST(0, 5, 0.25) in US format
        // =NEGBINOMDIST(0; 5; 0,25) in German format
        let result = codcel_neg_binom_dist(0, 5, 0.25).unwrap();
        println!("{result}");
        assert!((result - 0.0009765625).abs() < 0.0001);
    }

    #[test]
    fn test_neg_binom_dist_high_probability() {
        // =NEGBINOMDIST(10, 5, 0.75) in US format
        // =NEGBINOMDIST(10; 5; 0,75) in German format
        let result = codcel_neg_binom_dist(10, 5, 0.75).unwrap();
        println!("{result}");
        assert!((result - 0.00022653769701719284).abs() < 0.0001);
    }

    #[test]
    fn test_neg_binom_dist_probability_one() {
        // =NEGBINOMDIST(0, 5, 1) is #NUM! in Excel
        let err = codcel_neg_binom_dist(0, 5, 1.0).unwrap_err();
        assert_eq!(
            crate::excel_error::ExcelError::from_err(err.as_ref()),
            crate::excel_error::ExcelError::Num,
            "{err}"
        );
    }

    #[test]
    fn test_neg_binom_dist_negative_failures() {
        // =NEGBINOMDIST(-1, 5, 0.25) in US format
        // =NEGBINOMDIST(-1; 5; 0,25) in German format
        let result = codcel_neg_binom_dist(-1, 5, 0.25);
        assert!(result.is_err());
    }

    #[test]
    fn test_neg_binom_dist_negative_successes() {
        // =NEGBINOMDIST(10, -1, 0.25) in US format
        // =NEGBINOMDIST(10; -1; 0,25) in German format
        let result = codcel_neg_binom_dist(10, -1, 0.25);
        assert!(result.is_err());
    }

    #[test]
    fn test_neg_binom_dist_invalid_probability() {
        // =NEGBINOMDIST(10, 5, 1.5) in US format
        // =NEGBINOMDIST(10; 5; 1,5) in German format
        let result = codcel_neg_binom_dist(10, 5, 1.5);
        assert!(result.is_err());
    }

    #[test]
    fn failing_input_gives_the_excel_error_kind() {
        use crate::excel_error::ExcelError;
        let err = codcel_neg_binom_dist(-1, 1, 0.5).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
    }

    #[test]
    fn excel_excludes_probabilities_0_and_1() {
        // =NEGBINOMDIST(10, 5, 0) and =NEGBINOMDIST(10, 5, 1) are #NUM! in Excel
        let err = codcel_neg_binom_dist(10, 5, 0.0).unwrap_err();
        assert_eq!(
            crate::excel_error::ExcelError::from_err(err.as_ref()),
            crate::excel_error::ExcelError::Num,
            "{err}"
        );
        let err = codcel_neg_binom_dist(10, 5, 1.0).unwrap_err();
        assert_eq!(
            crate::excel_error::ExcelError::from_err(err.as_ref()),
            crate::excel_error::ExcelError::Num,
            "{err}"
        );
    }
}
