// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::statistical::regression::Regression;
use std::error::Error;

/// Excel-compatible `TREND` that returns values along a linear trend.
/// - `known_y`: the set of known y-values.
/// - `known_x`: optional set of known x-values (defaults to 1, 2, 3, ...).
/// - `new_x`: optional set of new x-values for which to calculate y-values (defaults to known_x).
/// - `const_flag`: if `true` or omitted, the constant b is calculated normally;
///   if `false`, the y-intercept is forced to 0.
///
/// Returns an array of y-values along the linear regression line (y = mx + b).
pub fn codcel_trend(
    known_y: Vec<f64>,
    known_x: Option<Vec<f64>>,
    new_x: Option<Vec<f64>>,
    const_flag: Option<bool>,
) -> Result<Vec<f64>, Box<dyn Error + Send + Sync>> {
    if known_y.is_empty() {
        return Err("TREND: known_y cannot be empty.".into());
    }

    let const_flag = const_flag.unwrap_or(true);

    let known_x = match known_x {
        Some(x) => {
            if x.len() != known_y.len() {
                return Err("#REF! TREND: known_x and known_y must have the same length.".into());
            }
            x
        }
        None => (1..=known_y.len()).map(|i| i as f64).collect(), // Default to 1, 2, 3, ...
    };

    let new_x = new_x.unwrap_or_else(|| known_x.clone());

    if new_x.is_empty() {
        return Err("TREND: new_x cannot be empty.".into());
    }

    let one_each = |values: Vec<f64>| values.into_iter().map(|x| vec![x]).collect::<Vec<_>>();
    codcel_trend_of_several(known_y, one_each(known_x), one_each(new_x), const_flag)
}

/// [`codcel_trend`] with any number of variables: each row of `known_x` and `new_x` is one
/// observation, with a value for each variable.
pub fn codcel_trend_of_several(
    known_y: Vec<f64>,
    known_x: Vec<Vec<f64>>,
    new_x: Vec<Vec<f64>>,
    const_flag: bool,
) -> Result<Vec<f64>, Box<dyn Error + Send + Sync>> {
    let count = known_x.first().map_or(0, Vec::len);
    if known_y.is_empty() || known_x.len() != known_y.len() {
        return Err("#REF! TREND: known_x and known_y must have the same length.".into());
    }
    if known_x.iter().chain(&new_x).any(|row| row.len() != count) {
        return Err("#REF! TREND: new_x must have a value for each variable of known_x.".into());
    }
    let variables: Vec<Vec<f64>> = (0..count)
        .map(|j| known_x.iter().map(|row| row[j]).collect())
        .collect();
    let line = Regression::fit(&known_y, &variables, const_flag);
    Ok(new_x.iter().map(|x| line.at(x)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_trend_basic() {
        // =TREND({1,2,3},{1,2,3},{4}) in US format
        // =TREND({1;2;3};{1;2;3};{4}) in German format
        let known_y = vec![1.0, 2.0, 3.0];
        let known_x = Some(vec![1.0, 2.0, 3.0]);
        let new_x = Some(vec![4.0]);
        let result = codcel_trend(known_y, known_x, new_x, None).unwrap();
        println!("{result:?}");
        assert!((result[0] - 4.0).abs() < 0.0001);
    }

    #[test]
    fn test_trend_multiple_new_x() {
        // =TREND({1,2,3},{1,2,3},{4,5,6}) in US format
        // =TREND({1;2;3};{1;2;3};{4;5;6}) in German format
        let known_y = vec![1.0, 2.0, 3.0];
        let known_x = Some(vec![1.0, 2.0, 3.0]);
        let new_x = Some(vec![4.0, 5.0, 6.0]);
        let result = codcel_trend(known_y, known_x, new_x, None).unwrap();
        println!("{result:?}");
        assert!((result[0] - 4.0).abs() < 0.0001);
        assert!((result[1] - 5.0).abs() < 0.0001);
        assert!((result[2] - 6.0).abs() < 0.0001);
    }

    #[test]
    fn test_trend_default_known_x() {
        // =TREND({1,2,3},,,TRUE) in US format
        // =TREND({1;2;3};;;TRUE) in German format
        let known_y = vec![1.0, 2.0, 3.0];
        let result = codcel_trend(known_y, None, None, Some(true)).unwrap();
        println!("{result:?}");
        assert!(result.len() == 3);
        assert!((result[0] - 1.0).abs() < 0.0001);
        assert!((result[1] - 2.0).abs() < 0.0001);
        assert!((result[2] - 3.0).abs() < 0.0001);
    }

    #[test]
    fn test_trend_default_new_x() {
        // =TREND({1,2,3},{1,2,3}) in US format
        // =TREND({1;2;3};{1;2;3}) in German format
        let known_y = vec![1.0, 2.0, 3.0];
        let known_x = Some(vec![1.0, 2.0, 3.0]);
        let result = codcel_trend(known_y, known_x, None, None).unwrap();
        println!("{result:?}");
        assert!(result.len() == 3);
        assert!((result[0] - 1.0).abs() < 0.0001);
        assert!((result[1] - 2.0).abs() < 0.0001);
        assert!((result[2] - 3.0).abs() < 0.0001);
    }

    #[test]
    fn test_trend_const_flag_false() {
        // =TREND({1,2,3},{1,2,3},{4},FALSE) in US format
        // =TREND({1;2;3};{1;2;3};{4};FALSE) in German format
        let known_y = vec![1.0, 2.0, 3.0];
        let known_x = Some(vec![1.0, 2.0, 3.0]);
        let new_x = Some(vec![4.0]);
        let result = codcel_trend(known_y, known_x, new_x, Some(false)).unwrap();
        println!("{result:?}");
        assert!((result[0] - 4.0).abs() < 0.0001);
    }

    #[test]
    fn test_trend_non_linear_data() {
        // =TREND({1,4,9},{1,2,3},{4}) in US format
        // =TREND({1;4;9};{1;2;3};{4}) in German format
        let known_y = vec![1.0, 4.0, 9.0];
        let known_x = Some(vec![1.0, 2.0, 3.0]);
        let new_x = Some(vec![4.0]);
        let result = codcel_trend(known_y, known_x, new_x, None).unwrap();
        println!("{result:?}");
        assert!((result[0] - 12.666666666666668).abs() < 0.0001);
    }

    #[test]
    fn test_trend_empty_known_y() {
        // Empty known_y should return an error
        let known_y: Vec<f64> = vec![];
        let known_x = Some(vec![1.0, 2.0, 3.0]);
        let result = codcel_trend(known_y, known_x, None, None);
        assert!(result.is_err());
    }

    #[test]
    fn test_trend_mismatched_lengths() {
        // Mismatched lengths should return an error
        let known_y = vec![1.0, 2.0, 3.0];
        let known_x = Some(vec![1.0, 2.0]);
        let result = codcel_trend(known_y, known_x, None, None);
        assert!(result.is_err());
    }

    #[test]
    fn test_trend_zero_variance() {
        // Excel leaves the variable out: every value is the mean
        let known_y = vec![1.0, 2.0, 3.0];
        let known_x = Some(vec![2.0, 2.0, 2.0]);
        let result = codcel_trend(known_y, known_x, None, None).unwrap();
        assert_eq!(result, vec![2.0, 2.0, 2.0]);
    }

    /// Excel's results for =TREND({1;3;9;20},{1,1;2,4;3,9;4,20},{5,5;6,7}), with and without a
    /// constant.
    #[test]
    fn several_variables() {
        let known_y = vec![1.0, 3.0, 9.0, 20.0];
        let known_x = vec![
            vec![1.0, 1.0],
            vec![2.0, 4.0],
            vec![3.0, 9.0],
            vec![4.0, 20.0],
        ];
        let new_x = vec![vec![5.0, 5.0], vec![6.0, 7.0]];
        for (constant, excel) in [(true, [3.416667, 5.166667]), (false, [3.584906, 5.377358])] {
            let result =
                codcel_trend_of_several(known_y.clone(), known_x.clone(), new_x.clone(), constant);
            for (value, excel) in result.unwrap().iter().zip(excel) {
                assert!((value - excel).abs() < 1e-6, "{value} {excel}");
            }
        }
    }

    /// =TREND({1;3;9;20},{1;2;3;4},{5;6},FALSE)
    #[test]
    fn a_line_through_the_origin() {
        let result = codcel_trend(
            vec![1.0, 3.0, 9.0, 20.0],
            None,
            Some(vec![5.0, 6.0]),
            Some(false),
        )
        .unwrap();
        assert!((result[0] - 19.0).abs() < 1e-12 && (result[1] - 22.8).abs() < 1e-12);
    }

    #[test]
    fn test_trend_error_kinds() {
        use crate::excel_error::ExcelError;
        // =TREND({1;2;3},{1;2})
        let err = codcel_trend(vec![1.0, 2.0, 3.0], Some(vec![1.0, 2.0]), None, None).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Ref, "{err}");
    }
}
