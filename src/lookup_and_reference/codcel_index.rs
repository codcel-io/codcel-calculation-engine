// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::value::Value;
use std::error::Error;

/// Returns the value at the given 1-based row and column in `array`, like Excel's `INDEX`.
///
/// When `column_num` is `None`, the array is treated as a single row and `row_num` selects the
/// column from that row. When `column_num` is provided, both coordinates must reference existing
/// entries in the 2D array.
///
/// # Errors
/// A `row_num` or `column_num` of 0 selects the whole column or row.
///
/// Returns an error when the array is empty, `row_num`/`column_num` is negative or out of range,
/// or when the requested coordinates do not exist.
pub fn codcel_index(
    array: Vec<Vec<Value>>,
    row_num: i32,
    column_num: Option<i32>,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if array.is_empty() {
        return Err("INDEX: Array cannot be empty".into());
    }

    if row_num < 0 || column_num.is_some_and(|c| c < 0) {
        return Err("#VALUE! INDEX: Row and column numbers cannot be negative".into());
    }

    // A row or column number of 0 is the whole column or row, as in Excel:
    // `INDEX(A1:B3, 0, 1)` is A1:A3, `INDEX(A1:B3, 2, 0)` is A2:B2, and both 0 the whole array.
    match (row_num, column_num) {
        (0, None) | (0, Some(0)) => return Ok(Value::AreaValue(array)),
        (0, Some(column)) => {
            let column = (column - 1) as usize;
            return array
                .iter()
                .map(|row| row.get(column).cloned().map(|cell| vec![cell]))
                .collect::<Option<Vec<_>>>()
                .map(Value::AreaValue)
                .ok_or_else(|| "#REF! INDEX: Column number is out of range".into());
        }
        (row, Some(0)) => {
            return array
                .get((row - 1) as usize)
                .map(|cells| Value::AreaValue(vec![cells.clone()]))
                .ok_or_else(|| "#REF! INDEX: Row number is out of range".into());
        }
        _ => {}
    }

    let row_num = (row_num - 1) as usize;

    if let Some(column_num) = column_num {
        let column_num = (column_num - 1) as usize;

        if let Some(value) = array.get(row_num).and_then(|row| row.get(column_num)) {
            Ok(value.clone())
        } else {
            Err("#REF! INDEX: Row number and column number combination are out of range".into())
        }
    } else if array.len() == 1 {
        // Single-row array: row_num selects the column
        if let Some(value) = array[0].get(row_num) {
            Ok(value.clone())
        } else {
            Err("#REF! INDEX: Row number is out of range".into())
        }
    } else if array[0].len() == 1 {
        // Single-column array: row_num selects the row
        if let Some(row) = array.get(row_num) {
            Ok(row[0].clone())
        } else {
            Err("#REF! INDEX: Row number is out of range".into())
        }
    } else {
        // Multi-row, multi-column array: row_num selects the entire row
        if let Some(row) = array.get(row_num) {
            Ok(Value::AreaValue(vec![row.clone()]))
        } else {
            Err("#REF! INDEX: Row number is out of range".into())
        }
    }
}
