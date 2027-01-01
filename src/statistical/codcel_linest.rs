// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::compensated_sum::CompensatedSumExt;
use crate::statistical::regression::Regression;
use std::error::Error;

/// Excel-compatible `LINEST` that returns statistics for a linear regression line.
/// Supports simple and multiple regression.
/// - `known_ys`: the dependent array of known y-values.
/// - `known_xs`: optional 2D array of known x-values. Each row is one observation,
///   each column is one independent variable. Defaults to {1, 2, 3, ...}.
/// - `constant`: if `true` or omitted, calculates the y-intercept normally;
///   if `false`, forces the y-intercept to 0.
/// - `stats`: if `true`, returns additional regression statistics; if `false` or omitted, returns only coefficients.
///
/// Returns an array containing slope(s) and intercept (in reverse order: m_k, ..., m_1, b),
/// and optionally additional regression statistics. As in Excel, the intercept column is there
/// even when `constant` is `false`: b is 0, and its standard error is #N/A (NaN). The F statistic of
/// a line through every point is infinite, which is #NUM! in Excel.
pub fn codcel_linest(
    known_ys: Vec<f64>,
    known_xs: Option<Vec<Vec<f64>>>,
    constant: Option<bool>,
    stats: Option<bool>,
) -> Result<Vec<Vec<f64>>, Box<dyn Error + Send + Sync>> {
    let constant = constant.unwrap_or(true);
    let stats = stats.unwrap_or(false);

    let n = known_ys.len();
    if n == 0 {
        return Err("LINEST: known_ys must not be empty.".into());
    }

    // Build the X matrix: each row is one observation
    // If known_xs is None, use {1, 2, 3, ...} as a single independent variable
    let x_cols: Vec<Vec<f64>> = match known_xs {
        Some(mut xs_2d) => {
            // xs_2d is row-major: xs_2d[row][col]
            if xs_2d.is_empty() {
                return Err("LINEST: known_xs must not be empty.".into());
            }

            // If X is a single row but Y has multiple elements, transpose X
            // (Excel treats a 1×N X array as N observations when Y has N elements)
            if xs_2d.len() == 1 && xs_2d[0].len() == n && n > 1 {
                xs_2d = xs_2d[0].iter().map(|&v| vec![v]).collect();
            }

            let n_rows = xs_2d.len();
            if n_rows != n {
                return Err(
                    "#REF! LINEST: known_ys and known_xs must have the same number of rows.".into(),
                );
            }
            let k = xs_2d[0].len();
            if k == 0 {
                return Err("LINEST: known_xs must have at least one column.".into());
            }
            // Transpose to column-major for easier processing
            let mut cols = vec![vec![0.0; n]; k];
            for i in 0..n {
                if xs_2d[i].len() != k {
                    return Err(
                        "LINEST: All rows in known_xs must have the same number of columns.".into(),
                    );
                }
                for j in 0..k {
                    cols[j][i] = xs_2d[i][j];
                }
            }
            cols
        }
        None => {
            vec![(1..=n).map(|i| i as f64).collect()]
        }
    };

    let fit = Regression::fit(&known_ys, &x_cols, constant);

    // Excel returns coefficients in reverse order: m_k, m_{k-1}, ..., m_1, b
    let slopes: Vec<f64> = fit.slopes.iter().rev().copied().collect();
    let intercept = fit.intercept;

    if !stats {
        let mut row = slopes;
        row.push(intercept);
        return Ok(vec![row]);
    }

    // Calculate statistics. A variable that was left out (see `Regression`) takes no degree of
    // freedom.
    let n_f = n as f64;
    let df_residual = (n - fit.used - usize::from(constant)) as f64;

    // Fitted values and residuals
    let observation = |i: usize| x_cols.iter().map(|x| x[i]).collect::<Vec<f64>>();

    // SSE (sum of squared errors). With no degrees of freedom the line goes through every point.
    let sse: f64 = if df_residual == 0.0 {
        0.0
    } else {
        known_ys
            .iter()
            .enumerate()
            .map(|(i, y)| (y - fit.at(&observation(i))).powi(2))
            .compensated_sum()
    };

    // SST (total sum of squares)
    let mean_y = known_ys.iter().compensated_sum() / n_f;
    let sst = if constant {
        known_ys
            .iter()
            .map(|&yi| (yi - mean_y).powi(2))
            .compensated_sum()
    } else {
        known_ys.iter().map(|&yi| yi.powi(2)).compensated_sum()
    };

    // SSR (regression sum of squares)
    let ssr = sst - sse;

    // R-squared
    let r_squared = if sst == 0.0 { 1.0 } else { 1.0 - (sse / sst) };

    // Standard error of regression: 0 for a line through every point, as in Excel
    let mse = if df_residual == 0.0 {
        0.0
    } else {
        sse / df_residual
    };
    let se_regression = crate::portable_math::sqrt(mse);

    // Standard errors in reverse order to match coefficients
    let mut se_slopes = fit.slope_errors(mse);
    se_slopes.reverse();
    let se_intercept = if constant {
        fit.intercept_error(mse)
    } else {
        f64::NAN
    };

    // F-statistic. Without a constant Excel still reports it, from the uncentred sums of squares.
    // It is infinite, #NUM! in Excel, for a line through every point.
    let f_statistic = if mse == 0.0 || fit.used == 0 {
        f64::INFINITY
    } else {
        (ssr / fit.used as f64) / mse
    };

    // Build result array
    // Row 1: coefficients (m_k, ..., m_1, b)
    let mut row1 = slopes;
    row1.push(intercept);

    // Row 2: standard errors (#N/A for the intercept when it is forced to 0)
    let mut row2 = se_slopes;
    row2.push(se_intercept);

    // Rows 3 to 5 have two statistics each. With more than one x-column the array is wider, and
    // Excel fills the rest of these rows with #N/A (NaN here), not 0.
    let width = row1.len();

    // Row 3: R-squared, standard error of regression
    let mut row3 = vec![f64::NAN; width];
    row3[0] = r_squared;
    row3[1] = se_regression;

    // Row 4: F-statistic, degrees of freedom
    let mut row4 = vec![f64::NAN; width];
    row4[0] = f_statistic;
    row4[1] = df_residual;

    // Row 5: Regression SS, Residual SS
    let mut row5 = vec![f64::NAN; width];
    row5[0] = ssr;
    row5[1] = sse;

    Ok(vec![row1, row2, row3, row4, row5])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn xs_1d(xs: Vec<f64>) -> Option<Vec<Vec<f64>>> {
        Some(xs.into_iter().map(|x| vec![x]).collect())
    }

    #[test]
    fn test_linest_basic() {
        // y = 2x + 3
        let known_ys = vec![3.0, 5.0, 7.0, 9.0];
        let known_xs = xs_1d(vec![0.0, 1.0, 2.0, 3.0]);
        let result = codcel_linest(known_ys, known_xs, Some(true), Some(false)).unwrap();
        assert!((result[0][0] - 2.0).abs() < 0.0001);
        assert!((result[0][1] - 3.0).abs() < 0.0001);
    }

    #[test]
    fn test_linest_no_constant() {
        // y = 2x (b = 0). Excel still returns the intercept column: {m, 0}
        let known_ys = vec![0.0, 2.0, 4.0, 6.0];
        let known_xs = xs_1d(vec![0.0, 1.0, 2.0, 3.0]);
        let result = codcel_linest(known_ys, known_xs, Some(false), Some(false)).unwrap();
        assert_eq!(result, vec![vec![result[0][0], 0.0]]);
        assert!((result[0][0] - 2.0).abs() < 0.0001);
    }

    #[test]
    fn test_linest_no_constant_matches_excel() {
        // =LINEST(B2:B15,C2:C15,FALSE,FALSE) in the statistical regression workbook
        let known_ys = vec![
            1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 7.0, 9.0, 10.0, 12.0, 13.0, 17.0, 18.0,
        ];
        let known_xs = xs_1d(vec![
            4.0, 6.0, 5.0, 5.0, 7.0, 8.0, 7.0, 8.0, 9.0, 14.0, 10.0, 13.0, 14.0, 17.0,
        ]);
        let result = codcel_linest(known_ys, known_xs, Some(false), Some(false)).unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].len(), 2);
        assert!((result[0][0] - 0.9514348785871963).abs() < 1e-9);
        assert_eq!(result[0][1], 0.0);
    }

    #[test]
    fn test_linest_no_constant_with_stats() {
        let known_ys = vec![1.0, 3.0, 4.0, 8.0, 9.0];
        let known_xs = xs_1d(vec![1.0, 2.0, 3.0, 4.0, 5.0]);
        let result = codcel_linest(known_ys, known_xs, Some(false), Some(true)).unwrap();
        assert_eq!(result.len(), 5);
        assert!(result.iter().all(|row| row.len() == 2));
        assert_eq!(result[0][1], 0.0); // b
        assert!(result[1][1].is_nan()); // se(b) is #N/A

        // F from the uncentred sums of squares: (SSreg / k) / (SSresid / df)
        let (ssr, sse, df) = (result[4][0], result[4][1], result[3][1]);
        assert_eq!(df, 4.0);
        assert!((result[3][0] - (ssr / 1.0) / (sse / df)).abs() < 1e-9);
    }

    #[test]
    fn test_linest_with_stats() {
        let known_ys = vec![3.0, 5.0, 7.0, 9.0];
        let known_xs = xs_1d(vec![0.0, 1.0, 2.0, 3.0]);
        let result = codcel_linest(known_ys, known_xs, Some(true), Some(true)).unwrap();
        assert_eq!(result.len(), 5);
        assert_eq!(result[0].len(), 2);
        assert!((result[0][0] - 2.0).abs() < 0.0001);
        assert!((result[0][1] - 3.0).abs() < 0.0001);
        assert!(result[2][0] > 0.99); // R-squared
    }

    #[test]
    fn test_linest_no_xs() {
        // x = 1, 2, 3, 4 => y = 2x + 1
        let known_ys = vec![3.0, 5.0, 7.0, 9.0];
        let result = codcel_linest(known_ys, None, Some(true), Some(false)).unwrap();
        assert!((result[0][0] - 2.0).abs() < 0.0001);
        assert!((result[0][1] - 1.0).abs() < 0.0001);
    }

    #[test]
    fn test_linest_multiple_regression() {
        // y = 2*x1 + 3*x2 + 1
        let known_ys = vec![
            2.0 * 1.0 + 3.0 * 0.0 + 1.0, // 3.0
            2.0 * 0.0 + 3.0 * 1.0 + 1.0, // 4.0
            2.0 * 1.0 + 3.0 * 1.0 + 1.0, // 6.0
            2.0 * 2.0 + 3.0 * 1.0 + 1.0, // 8.0
            2.0 * 1.0 + 3.0 * 2.0 + 1.0, // 9.0
        ];
        let known_xs = Some(vec![
            vec![1.0, 0.0],
            vec![0.0, 1.0],
            vec![1.0, 1.0],
            vec![2.0, 1.0],
            vec![1.0, 2.0],
        ]);
        let result = codcel_linest(known_ys, known_xs, Some(true), Some(false)).unwrap();
        // Excel returns [m2, m1, b] (reverse order)
        assert!((result[0][0] - 3.0).abs() < 0.0001); // m2
        assert!((result[0][1] - 2.0).abs() < 0.0001); // m1
        assert!((result[0][2] - 1.0).abs() < 0.0001); // b
    }

    #[test]
    fn test_linest_test_data() {
        // Test data matching the failing generated test
        // Y: [1, 3, 7, 10, 15], X: [[1,2],[3,1],[2,4],[4,3],[5,2]]
        let known_ys = vec![1.0, 3.0, 7.0, 10.0, 15.0];
        let known_xs = Some(vec![
            vec![1.0, 2.0],
            vec![3.0, 1.0],
            vec![2.0, 4.0],
            vec![4.0, 3.0],
            vec![5.0, 2.0],
        ]);
        let result = codcel_linest(known_ys, known_xs, None, None).unwrap();
        // Expected: result[0][0] ≈ 1.901960784313725 (Excel's value)
        assert!((result[0][0] - 1.901960784313725).abs() < 0.0001);
    }

    #[test]
    fn test_linest_different_length_arrays() {
        let known_ys = vec![3.0, 5.0, 7.0];
        let known_xs = xs_1d(vec![0.0, 1.0, 2.0, 3.0]);
        let result = codcel_linest(known_ys, known_xs, None, None);
        assert!(result.is_err());
    }

    #[test]
    fn test_linest_empty_arrays() {
        let known_ys: Vec<f64> = vec![];
        let result = codcel_linest(known_ys, Some(vec![]), None, None);
        assert!(result.is_err());
    }

    #[test]
    fn test_linest_zero_variance() {
        let known_ys = vec![3.0, 5.0, 7.0, 9.0];
        let known_xs = xs_1d(vec![1.0, 1.0, 1.0, 1.0]);
        let result = codcel_linest(known_ys, known_xs, None, None).unwrap();
        // Excel leaves the variable out: the line is the mean
        assert_eq!(result, vec![vec![0.0, 6.0]]);
    }

    /// Excel's results for =LINEST({1;3;9;20},{1,2,3;2,4,1;3,6,4;4,8,4},TRUE,TRUE), where the
    /// second variable is twice the first.
    #[test]
    fn a_variable_that_the_others_give_is_left_out() {
        let known_ys = vec![1.0, 3.0, 9.0, 20.0];
        let known_xs = vec![
            vec![1.0, 2.0, 3.0],
            vec![2.0, 4.0, 1.0],
            vec![3.0, 6.0, 4.0],
            vec![4.0, 8.0, 4.0],
        ];
        let result = codcel_linest(known_ys, Some(known_xs), None, Some(true)).unwrap();
        let excel = [
            vec![0.97619, 2.857143, 0.0, -8.96429],
            vec![1.969869, 1.078942, 0.0, 5.759974],
            vec![0.925497, 4.037031],
            vec![6.211103, 1.0],
            vec![202.4524, 16.29762],
        ];
        for (row, excel) in result.iter().zip(&excel) {
            assert_eq!(row.len(), 4);
            for (value, excel) in row.iter().zip(excel) {
                assert!((value - excel).abs() < 1e-4, "{result:?}");
            }
            assert!(row[excel.len()..].iter().all(|value| value.is_nan()));
        }
    }

    #[test]
    fn test_linest_negative_slope() {
        // y = -3x + 10
        let known_ys = vec![10.0, 7.0, 4.0, 1.0];
        let known_xs = xs_1d(vec![0.0, 1.0, 2.0, 3.0]);
        let result = codcel_linest(known_ys, known_xs, Some(true), Some(false)).unwrap();
        assert!((result[0][0] + 3.0).abs() < 0.0001);
        assert!((result[0][1] - 10.0).abs() < 0.0001);
    }

    #[test]
    fn test_linest_horizontal_line() {
        // y = 5
        let known_ys = vec![5.0, 5.0, 5.0, 5.0];
        let known_xs = xs_1d(vec![1.0, 2.0, 3.0, 4.0]);
        let result = codcel_linest(known_ys, known_xs, Some(true), Some(false)).unwrap();
        assert!((result[0][0]).abs() < 0.0001); // slope ≈ 0
        assert!((result[0][1] - 5.0).abs() < 0.0001);
    }

    #[test]
    fn test_linest_stats_detailed() {
        // y = 2x + 3 with perfect fit
        let known_ys = vec![3.0, 5.0, 7.0, 9.0];
        let known_xs = xs_1d(vec![0.0, 1.0, 2.0, 3.0]);
        let result = codcel_linest(known_ys, known_xs, Some(true), Some(true)).unwrap();

        assert!((result[0][0] - 2.0).abs() < 0.0001); // m
        assert!((result[0][1] - 3.0).abs() < 0.0001); // b
        assert!(result[1][0] < 0.0001); // se(m)
        assert!(result[1][1] < 0.0001); // se(b)
        assert!(result[2][0] > 0.99); // R-squared
        assert!(result[2][1] < 0.0001); // se(y)
        assert!(result[3][0] > 1000.0); // F
        assert!((result[3][1] - 2.0).abs() < 0.0001); // df
    }

    #[test]
    fn test_linest_not_enough_data_for_stats() {
        // =LINEST({1;2},{1;2},TRUE,TRUE): a line through both points, with no degree of freedom.
        // Its F statistic is #NUM! in Excel.
        let result = codcel_linest(
            vec![1.0, 2.0],
            xs_1d(vec![1.0, 2.0]),
            Some(true),
            Some(true),
        )
        .unwrap();
        let excel = [
            [1.0, 0.0],
            [0.0, 0.0],
            [1.0, 0.0],
            [f64::INFINITY, 0.0],
            [0.5, 0.0],
        ];
        for (row, excel) in result.iter().zip(excel) {
            for (value, excel) in row.iter().zip(excel) {
                assert!(
                    *value == excel || (value - excel).abs() < 1e-12,
                    "{result:?}"
                );
            }
        }
    }

    #[test]
    fn test_linest_multiple_regression_stats_fill_with_na() {
        // Two x-columns: rows 3 to 5 hold two statistics each, and Excel shows #N/A in the
        // third column
        let known_ys = vec![1.0, 3.0, 7.0, 10.0, 15.0];
        let known_xs = Some(vec![
            vec![1.0, 2.0],
            vec![3.0, 1.0],
            vec![2.0, 4.0],
            vec![4.0, 3.0],
            vec![5.0, 2.0],
        ]);
        let result = codcel_linest(known_ys, known_xs, Some(true), Some(true)).unwrap();
        assert_eq!(result.len(), 5);
        assert!(result.iter().all(|row| row.len() == 3));
        // Rows 1 and 2: m2, m1, b and their standard errors, all numbers
        assert!(result[0].iter().chain(&result[1]).all(|v| v.is_finite()));
        for row in &result[2..] {
            assert!(row[0].is_finite() && row[1].is_finite());
            assert!(row[2].is_nan());
        }
        assert_eq!(result[3][1], 2.0); // df = n - k - 1
    }

    #[test]
    fn test_linest_error_kinds() {
        use crate::excel_error::ExcelError;
        // =LINEST({1;2;3},{1;2})
        let err = codcel_linest(
            vec![1.0, 2.0, 3.0],
            Some(vec![vec![1.0], vec![2.0]]),
            None,
            None,
        )
        .unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Ref, "{err}");
    }
}
