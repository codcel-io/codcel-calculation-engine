// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::excel_error::ExcelError;
use crate::value::Value;
use std::error::Error;

/// Wraps a flattened array into columns of a specified height, like Excel's `WRAPCOLS`.
///
/// The input is one row or one column, which is filled into columns of `wrap_count` height.
/// Element at position `i` goes to row `i % wrap_count`, column `i / wrap_count`.
/// The last column is padded with `pad_with` (default: `#N/A`) if it has fewer elements.
///
/// # Errors
/// Returns an error when the array is empty or has several rows and columns, or when
/// `wrap_count` is not positive.
pub fn codcel_wrapcols(
    array: Vec<Vec<Value>>,
    wrap_count: i32,
    pad_with: Option<Value>,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if array.is_empty() {
        return Err("WRAPCOLS: Array cannot be empty".into());
    }
    if array.len() > 1 && array.iter().any(|row| row.len() > 1) {
        return Err("WRAPCOLS: The array must be one row or one column".into());
    }
    if wrap_count <= 0 {
        return Err("#NUM! WRAPCOLS: wrap_count must be a positive integer".into());
    }

    let flat: Vec<Value> = array.into_iter().flat_map(|row| row.into_iter()).collect();
    // A row or column is no longer than the values there are.
    let wrap = (wrap_count as usize).min(flat.len());
    let pad = pad_with.unwrap_or(Value::Error(ExcelError::Na));
    let total = flat.len();
    let num_cols = total.div_ceil(wrap); // ceiling division

    // Initialize result: wrap rows x num_cols columns
    let mut result: Vec<Vec<Value>> = vec![Vec::with_capacity(num_cols); wrap];

    for (idx, value) in flat.into_iter().enumerate() {
        let row = idx % wrap;
        result[row].push(value);
    }

    // Pad incomplete last column
    for row in &mut result {
        while row.len() < num_cols {
            row.push(pad.clone());
        }
    }

    Ok(Value::AreaValue(result))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(v: Value) -> Vec<Vec<Value>> {
        match v {
            Value::AreaValue(a) => a,
            _ => panic!("expected AreaValue"),
        }
    }

    fn i(v: &Value) -> i32 {
        match v {
            Value::I32(n) => *n,
            _ => panic!("expected I32"),
        }
    }

    #[test]
    fn wrapcols_exact_fit() {
        // [1,2,3,4,5,6] wrap=3 -> [[1,4],[2,5],[3,6]]
        let array = vec![vec![
            Value::I32(1),
            Value::I32(2),
            Value::I32(3),
            Value::I32(4),
            Value::I32(5),
            Value::I32(6),
        ]];
        let result = area(codcel_wrapcols(array, 3, None).unwrap());
        assert_eq!(result.len(), 3);
        assert_eq!(result[0].len(), 2);
        assert_eq!(i(&result[0][0]), 1);
        assert_eq!(i(&result[0][1]), 4);
        assert_eq!(i(&result[1][0]), 2);
        assert_eq!(i(&result[1][1]), 5);
        assert_eq!(i(&result[2][0]), 3);
        assert_eq!(i(&result[2][1]), 6);
    }

    #[test]
    fn wrapcols_needs_padding() {
        // [1,2,3,4,5] wrap=3 -> [[1,4],[2,5],[3,#N/A]]
        let array = vec![vec![
            Value::I32(1),
            Value::I32(2),
            Value::I32(3),
            Value::I32(4),
            Value::I32(5),
        ]];
        let result = area(codcel_wrapcols(array, 3, None).unwrap());
        assert_eq!(result.len(), 3);
        assert_eq!(result[0].len(), 2);
        assert_eq!(i(&result[0][0]), 1);
        assert_eq!(i(&result[0][1]), 4);
        assert_eq!(i(&result[1][0]), 2);
        assert_eq!(i(&result[1][1]), 5);
        assert_eq!(i(&result[2][0]), 3);
        assert!(matches!(result[2][1], Value::Error(ExcelError::Na)));
    }

    #[test]
    fn wrapcols_custom_pad() {
        // [1,2,3,4,5] wrap=3, pad=0 -> [[1,4],[2,5],[3,0]]
        let array = vec![vec![
            Value::I32(1),
            Value::I32(2),
            Value::I32(3),
            Value::I32(4),
            Value::I32(5),
        ]];
        let result = area(codcel_wrapcols(array, 3, Some(Value::I32(0))).unwrap());
        assert_eq!(result[2][1], Value::I32(0));
    }

    #[test]
    fn wrapcols_wrap_count_1() {
        // [1,2,3] wrap=1 -> [[1,2,3]] (single row, each element is a column)
        let array = vec![vec![Value::I32(1), Value::I32(2), Value::I32(3)]];
        let result = area(codcel_wrapcols(array, 1, None).unwrap());
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].len(), 3);
        assert_eq!(i(&result[0][0]), 1);
        assert_eq!(i(&result[0][1]), 2);
        assert_eq!(i(&result[0][2]), 3);
    }

    #[test]
    fn wrapcols_wrap_count_exceeds_total() {
        // =WRAPCOLS({1,2},5) has only the two values
        let array = vec![vec![Value::I32(1), Value::I32(2)]];
        let result = area(codcel_wrapcols(array, 5, None).unwrap());
        assert_eq!(result.len(), 2);
        assert_eq!(result[0].len(), 1);
    }

    #[test]
    fn wrapcols_2d_input() {
        // =WRAPCOLS({1,2,3;4,5,6},2) is #VALUE!
        let array = vec![
            vec![Value::I32(1), Value::I32(2), Value::I32(3)],
            vec![Value::I32(4), Value::I32(5), Value::I32(6)],
        ];
        let err = codcel_wrapcols(array, 2, None).unwrap_err();
        assert!(err.to_string().contains("one row or one column"));
    }

    #[test]
    fn wrapcols_zero_error() {
        let err = codcel_wrapcols(vec![vec![Value::I32(1)]], 0, None).unwrap_err();
        assert!(err.to_string().contains("positive"));
    }

    #[test]
    fn wrapcols_negative_error() {
        let err = codcel_wrapcols(vec![vec![Value::I32(1)]], -1, None).unwrap_err();
        assert!(err.to_string().contains("positive"));
    }

    #[test]
    fn wrapcols_empty_error() {
        let err = codcel_wrapcols(vec![], 3, None).unwrap_err();
        assert!(err.to_string().contains("empty"));
    }

    #[test]
    fn wrapcols_error_kind() {
        assert_eq!(
            crate::excel_error::ExcelError::from_err(
                super::codcel_wrapcols(vec![vec![Value::I32(1)]], 0, None)
                    .unwrap_err()
                    .as_ref()
            ),
            crate::excel_error::ExcelError::Num
        );
    }
}
