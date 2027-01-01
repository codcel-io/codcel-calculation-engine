// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::statistical::codcel_trend::codcel_trend_of_several;
use std::error::Error;

/// Excel-compatible `GROWTH` that calculates predicted exponential growth using existing data.
/// - `known_y`: the set of known y-values (must be positive).
/// - `known_x`: optional set of known x-values (defaults to 1, 2, 3, ...).
/// - `new_x`: optional set of new x-values for which to predict y-values (defaults to known_x).
/// - `const_b`: if `true` or omitted, the constant b is calculated normally;
///   if `false`, b is set to 1 and the equation becomes y = m^x.
///
/// Returns an array of predicted y-values based on exponential regression (y = b * m^x).
pub fn codcel_growth(
    known_y: Vec<f64>,
    known_x: Option<Vec<f64>>,
    new_x: Option<Vec<f64>>,
    const_b: Option<bool>,
) -> Result<Vec<f64>, Box<dyn Error + Send + Sync>> {
    // Validate input data
    if known_y.is_empty() {
        return Err("known_y array cannot be empty".into());
    }

    // Special case: if there's only one known y value, return it for all new_x points
    if known_y.len() == 1 {
        let new_x_len = match new_x {
            Some(x) => {
                if x.is_empty() {
                    return Err("new_x array cannot be empty".into());
                }
                x.len()
            }
            None => 1,
        };
        return Ok(vec![known_y[0]; new_x_len]);
    }

    // Generate sequential x values if known_x is None
    let x_values = match known_x {
        Some(x) => {
            if x.len() != known_y.len() {
                return Err("#REF! GROWTH: known_x and known_y must have the same length".into());
            }
            x.to_vec()
        }
        None => (1..=known_y.len()).map(|i| i as f64).collect(),
    };

    // Use sequential values if new_x is None
    let new_x_values = match new_x {
        Some(x) => {
            if x.is_empty() {
                return Err("new_x array cannot be empty".into());
            }
            x.to_vec()
        }
        None => x_values.clone(),
    };

    let one_each = |values: Vec<f64>| values.into_iter().map(|x| vec![x]).collect::<Vec<_>>();
    codcel_growth_of_several(
        known_y,
        one_each(x_values),
        one_each(new_x_values),
        const_b.unwrap_or(true),
    )
}

/// [`codcel_growth`] with any number of variables: each row of `known_x` and `new_x` is one
/// observation, with a value for each variable. As Excel defines it, this is TREND of ln(y),
/// exponentiated.
pub fn codcel_growth_of_several(
    known_y: Vec<f64>,
    known_x: Vec<Vec<f64>>,
    new_x: Vec<Vec<f64>>,
    const_b: bool,
) -> Result<Vec<f64>, Box<dyn Error + Send + Sync>> {
    if known_y.iter().any(|&y| y <= 0.0) {
        return Err(
            "#NUM! GROWTH: All y values must be positive for logarithmic regression".into(),
        );
    }
    let ln_y = known_y.into_iter().map(crate::portable_math::ln).collect();
    let line = codcel_trend_of_several(ln_y, known_x, new_x, const_b)
        .map_err(|e| e.to_string().replacen("TREND", "GROWTH", 1))?;
    Ok(line.into_iter().map(crate::portable_math::exp).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_growth_basic() {
        // =GROWTH({2,4,8,16}, {1,2,3,4}, {5,6}) in US format
        // =GROWTH({2;4;8;16}; {1;2;3;4}; {5;6}) in German format
        let known_y = vec![2.0, 4.0, 8.0, 16.0];
        let known_x = Some(vec![1.0, 2.0, 3.0, 4.0]);
        let new_x = Some(vec![5.0, 6.0]);
        let result = codcel_growth(known_y, known_x, new_x, None).unwrap();

        assert!((result[0] - 32.0).abs() < 1e-10);
        assert!((result[1] - 64.0).abs() < 1e-10);
    }

    #[test]
    fn test_growth_without_known_x() {
        // =GROWTH({2,4,8,16},, {5,6}) in US format
        // =GROWTH({2;4;8;16};; {5;6}) in German format
        let known_y = vec![2.0, 4.0, 8.0, 16.0];
        let new_x = Some(vec![5.0, 6.0]);
        let result = codcel_growth(known_y, None, new_x, None).unwrap();

        assert!((result[0] - 32.0).abs() < 1e-10);
        assert!((result[1] - 64.0).abs() < 1e-10);
    }

    #[test]
    fn test_growth_without_new_x() {
        // =GROWTH({2,4,8,16}, {1,2,3,4}) in US format
        // =GROWTH({2;4;8;16}; {1;2;3;4}) in German format
        let known_y = vec![2.0, 4.0, 8.0, 16.0];
        let known_x = Some(vec![1.0, 2.0, 3.0, 4.0]);
        let result = codcel_growth(known_y, known_x, None, None).unwrap();

        assert!(result.len() == 4);
        assert!((result[0] - 2.0).abs() < 1e-10);
        assert!((result[1] - 4.0).abs() < 1e-10);
        assert!((result[2] - 8.0).abs() < 1e-10);
        assert!((result[3] - 16.0).abs() < 1e-10);
    }

    #[test]
    fn test_growth_const_b_false() {
        // =GROWTH({2,4,8,16}, {1,2,3,4}, {5,6}, FALSE) in US format
        // =GROWTH({2;4;8;16}; {1;2;3;4}; {5;6}; FALSE) in German format
        let known_y = vec![2.0, 4.0, 8.0, 16.0];
        let known_x = Some(vec![1.0, 2.0, 3.0, 4.0]);
        let new_x = Some(vec![5.0, 6.0]);
        let result = codcel_growth(known_y, known_x, new_x, Some(false)).unwrap();

        // The results will be different when const_b is false
        assert!(result.len() == 2);
    }

    #[test]
    fn test_growth_single_y_value() {
        // =GROWTH({5}, {1}, {2,3,4}) in US format
        // =GROWTH({5}; {1}; {2;3;4}) in German format
        let known_y = vec![5.0];
        let known_x = Some(vec![1.0]);
        let new_x = Some(vec![2.0, 3.0, 4.0]);
        let result = codcel_growth(known_y, known_x, new_x, None).unwrap();

        assert!(result.len() == 3);
        assert!((result[0] - 5.0).abs() < 1e-10);
        assert!((result[1] - 5.0).abs() < 1e-10);
        assert!((result[2] - 5.0).abs() < 1e-10);
    }

    #[test]
    fn test_growth_negative_y_value() {
        // =GROWTH({2,4,-8,16}, {1,2,3,4}, {5,6}) in US format
        // =GROWTH({2;4;-8;16}; {1;2;3;4}; {5;6}) in German format
        let known_y = vec![2.0, 4.0, -8.0, 16.0];
        let known_x = Some(vec![1.0, 2.0, 3.0, 4.0]);
        let new_x = Some(vec![5.0, 6.0]);
        let result = codcel_growth(known_y, known_x, new_x, None);

        assert!(result.is_err());
    }

    #[test]
    fn test_growth_empty_known_y() {
        // =GROWTH({}, {}, {1,2}) in US format
        // =GROWTH({}; {}; {1;2}) in German format
        let known_y: Vec<f64> = vec![];
        let known_x = Some(vec![]);
        let new_x = Some(vec![1.0, 2.0]);
        let result = codcel_growth(known_y, known_x, new_x, None);

        assert!(result.is_err());
    }

    #[test]
    fn test_growth_error_kinds() {
        use crate::excel_error::ExcelError;
        // =GROWTH({1;-1;2})
        let err = codcel_growth(vec![1.0, -1.0, 2.0], None, None, None).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
        // =GROWTH({1;2;3},{1;2})
        let err = codcel_growth(vec![1.0, 2.0, 3.0], Some(vec![1.0, 2.0]), None, None).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Ref, "{err}");
    }
}
