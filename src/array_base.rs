// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::area::{is_several, map_args};
use crate::codcel_information;
use crate::excel_error::{coercion_error, error_type as excel_error, is_error, ExcelError};
use crate::information::codcel_cell::codcel_cell;
use crate::lookup_and_reference::codcel_address::codcel_address;
use crate::lookup_and_reference::codcel_areas::codcel_areas;
use crate::lookup_and_reference::codcel_choosecols::codcel_choosecols;
use crate::lookup_and_reference::codcel_chooserows::codcel_chooserows;
use crate::lookup_and_reference::codcel_column::codcel_column;
use crate::lookup_and_reference::codcel_columns::codcel_columns;
use crate::lookup_and_reference::codcel_drop::codcel_drop;
use crate::lookup_and_reference::codcel_expand::codcel_expand;
use crate::lookup_and_reference::codcel_h_stack::codcel_h_stack;
use crate::lookup_and_reference::codcel_offset::codcel_offset;
use crate::lookup_and_reference::codcel_row::codcel_row;
use crate::lookup_and_reference::codcel_rows::codcel_rows;
use crate::lookup_and_reference::codcel_take::codcel_take;
use crate::lookup_and_reference::codcel_tocol::codcel_tocol;
use crate::lookup_and_reference::codcel_torow::codcel_torow;
use crate::lookup_and_reference::codcel_transpose::codcel_transpose;
use crate::lookup_and_reference::codcel_trimrange::codcel_trimrange;
use crate::lookup_and_reference::codcel_v_stack::codcel_v_stack;
use crate::lookup_and_reference::codcel_wrapcols::codcel_wrapcols;
use crate::lookup_and_reference::codcel_wraprows::codcel_wraprows;
use crate::lookup_and_reference::codcel_x_match::lookup_order;
use crate::text::dbcs_utils::dbcs_byte_len;
use crate::value::vec_value_to_vec_i32;
use crate::value::Value;
use crate::value_format::ValueFormat;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::error::Error;

// TODO : CHECK HOW TO FIX THIS FOR WASM
//use rayon::prelude::*;

/// Excel's `SORTBY`: the rows of `area` in the order of `by_area`, pairs of the cells to sort by and
/// an order (1, the default, or -1 for descending). Cells to sort by that are a row sort the columns
/// instead. Numbers come first, then text (ignoring case), `FALSE`, `TRUE` and errors; blanks are
/// last in both orders. Rows with equal keys keep their order.
///
/// A list says nothing about its direction: it sorts the rows when there is one for each of its
/// cells, else the columns.
///
/// # Errors
/// `#VALUE!` when the cells to sort by are not one row or column of the size of `area`, or an order
/// is neither 1 nor -1.
pub fn sort_by(
    area: Value,
    by_area: Vec<(Value, Value)>,
    format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let wrong = |message: &str| -> Box<dyn Error + Send + Sync> {
        format!("#VALUE! SORTBY: {message}").into()
    };
    let values = area.into_area_of_value()?;
    let rows = values.len();
    let columns = values.first().map_or(0, Vec::len);

    let mut keys: Vec<(Vec<Value>, bool)> = Vec::with_capacity(by_area.len());
    let mut by_rows = None;
    for (by_array, sort_order) in by_area {
        let descending = match sort_order.option_i32(format)?.unwrap_or(1) {
            1 => false,
            -1 => true,
            _ => return Err(wrong("the order must be 1 or -1.")),
        };
        let is_list = by_array.is_array();
        let cells = by_array.into_area_of_value()?;
        let is_column = cells.iter().all(|row| row.len() == 1);
        if cells.len() != 1 && !is_column {
            return Err(wrong("the cells to sort by must be one row or column."));
        }
        let is_one_row = cells.len() == 1;
        let cells: Vec<Value> = cells.into_iter().flatten().collect();
        let fits_columns = is_one_row && cells.len() == columns;
        let sorts_rows = cells.len() == rows && (is_list || !fits_columns);
        if !sorts_rows && !fits_columns || *by_rows.get_or_insert(sorts_rows) != sorts_rows {
            return Err(wrong(
                "the cells to sort by must match the size of the array.",
            ));
        }
        keys.push((cells, descending));
    }
    let by_rows = by_rows.unwrap_or(true);

    let mut order: Vec<usize> = (0..if by_rows { rows } else { columns }).collect();
    order.sort_by(|&a, &b| {
        keys.iter()
            .map(|(cells, descending)| match (cells.get(a), cells.get(b)) {
                (Some(a), Some(b)) => sort_order(a, b, *descending),
                _ => Ordering::Equal,
            })
            .find(|order| order.is_ne())
            .unwrap_or(Ordering::Equal)
    });

    let sorted = if by_rows {
        order
            .iter()
            .filter_map(|&row| values.get(row).cloned())
            .collect()
    } else {
        values
            .iter()
            .map(|row| {
                order
                    .iter()
                    .filter_map(|&column| row.get(column).cloned())
                    .collect()
            })
            .collect()
    };
    Ok(Value::AreaValue(sorted))
}

/// The order of two cells when sorting. Blanks are last, whichever the direction.
fn sort_order(a: &Value, b: &Value, descending: bool) -> Ordering {
    match (a.is_none(), b.is_none()) {
        (true, true) => return Ordering::Equal,
        (true, false) => return Ordering::Greater,
        (false, true) => return Ordering::Less,
        (false, false) => {}
    }
    // Errors come after everything else, in the order of their ERROR.TYPE.
    let error = |cell| excel_error(cell).map_or(0.0, |error| error.to_type_code());
    let order = if is_error(a) || is_error(b) {
        error(a).total_cmp(&error(b))
    } else {
        lookup_order(a, b).unwrap_or(Ordering::Equal)
    };
    if descending {
        order.reverse()
    } else {
        order
    }
}

pub fn sort(
    area: Value,
    sort_index: Value,
    sort_order: Value,
    by_col: Value,
    format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let values = area.into_area_of_value()?;

    // Determine if the 'by_col' parameter is set to true
    let by_col = by_col.option_bool(format)?.unwrap_or_default();

    let keys: Vec<Value> = sort_index.into_area_of_value()?.concat();
    let orders: Vec<Value> = sort_order.into_area_of_value()?.concat();

    // Transpose the matrix if by_col is true
    let transposed_values = if by_col {
        transpose_internal(&values)
    } else {
        values
    };

    let columns = transposed_values.first().map_or(0, Vec::len);
    // One order is that of every key.
    if orders.len() != 1 && orders.len() != keys.len() {
        return Err("#VALUE! SORT: there must be one sort_order for each sort_index".into());
    }
    let keys = keys
        .into_iter()
        .enumerate()
        .map(|(position, key)| {
            let index = key.option_i32(format)?.unwrap_or(1);
            let order = orders.get(position).or(orders.first()).cloned();
            let order = order.unwrap_or(Value::None).option_i32(format)?;
            let descending = is_descending("SORT", order.unwrap_or(1))?;
            match usize::try_from(index) {
                Ok(index) if (1..=columns.max(1)).contains(&index) => Ok((index - 1, descending)),
                _ => Err("#VALUE! SORT: sort_index is not a row or column of the array".into()),
            }
        })
        .collect::<Result<Vec<_>, Box<dyn Error + Send + Sync>>>()?;

    // Create a new sorted matrix
    let sorted_values = sort_rows(transposed_values, &keys);

    // Transpose back if by_col is true to restore original structure
    let final_values = if by_col {
        transpose_ref_internal(&sorted_values)
    } else {
        sorted_values
    };

    // Return as AreaValue in the same format (rows/columns) as input
    Ok(Value::AreaValue(final_values))
}

/// The order that SORT takes: 1 is ascending and -1 descending.
fn is_descending(function: &str, order: i32) -> Result<bool, Box<dyn Error + Send + Sync>> {
    match order {
        1 => Ok(false),
        -1 => Ok(true),
        _ => Err(format!("#VALUE! {function}: The sort order must be 1 or -1").into()),
    }
}

// Helper function to transpose a 2D vector of owned values
fn transpose_ref_internal(matrix: &Vec<Vec<Value>>) -> Vec<Vec<Value>> {
    if matrix.is_empty() {
        return Vec::new();
    }
    let row_len = matrix[0].len();
    let mut transposed: Vec<Vec<Value>> = vec![Vec::new(); row_len];

    for row in matrix {
        for (i, value) in row.iter().enumerate() {
            transposed[i].push(value.clone());
        }
    }
    transposed
}

/// Excel's `UNIQUE`: the rows of `area` (its columns when `by_col`), each once, in the order they
/// first appear, or only those that appear once when `exactly_once`. Rows are equal when all their
/// cells are, and text is compared without regard to case. A list, which says nothing about its
/// direction, is compared cell by cell.
pub fn unique(
    area: Value,
    by_col: Value,
    exactly_once: Value,
    format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let is_list = matches!(area, Value::VecValue(_) | Value::OptionVecValue(_));
    let exactly_once = exactly_once.option_bool(format)?.unwrap_or_default();
    let by_col = by_col.option_bool(format)?.unwrap_or_default();

    let values = area.into_area_of_value()?;
    let rows: Vec<Vec<Value>> = if is_list {
        values
            .into_iter()
            .flatten()
            .map(|value| vec![value])
            .collect()
    } else if by_col {
        transpose_internal(&values)
    } else {
        values
    };

    let keys: Vec<Vec<Value>> = rows
        .iter()
        .map(|row| row.iter().map(caseless).collect())
        .collect();
    let mut occurrences: HashMap<&Vec<Value>, usize> = HashMap::new();
    for key in &keys {
        *occurrences.entry(key).or_insert(0) += 1;
    }

    let mut seen: HashSet<&Vec<Value>> = HashSet::new();
    let mut unique_rows: Vec<Vec<Value>> = Vec::new();
    for (row, key) in rows.into_iter().zip(&keys) {
        if seen.insert(key) && (!exactly_once || occurrences.get(key) == Some(&1)) {
            unique_rows.push(row);
        }
    }

    if unique_rows.is_empty() && !keys.is_empty() {
        return Err("#CALC! UNIQUE: No value is there only once".into());
    }
    Ok(Value::AreaValue(if unique_rows.is_empty() {
        Vec::new()
    } else if is_list {
        vec![unique_rows.into_iter().flatten().collect()]
    } else if by_col {
        transpose_internal(&unique_rows)
    } else {
        unique_rows
    }))
}

/// A cell as `unique` compares it.
pub(crate) fn caseless(value: &Value) -> Value {
    match value {
        Value::String(text) | Value::OptionString(Some(text)) => Value::String(text.to_lowercase()),
        other => other.clone(),
    }
}

pub fn take(
    area: Value,
    rows: Value,
    columns: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let is_list = matches!(&area, Value::VecValue(cells) | Value::OptionVecValue(Some(cells)) if cells.len() > 1);
    let array = area.into_area_of_value()?;
    let rows = rows.option_i32(value_format)?;
    let columns = columns.option_i32(value_format)?;

    // A list can also be a column, of which more than one row is not all of it.
    if is_list && rows.is_some_and(|rows| rows.unsigned_abs() > 1) {
        return Err("TAKE: Rows argument exceeds array dimensions".into());
    }

    codcel_take(array, rows, columns)
}

pub fn drop(
    area: Value,
    rows: Value,
    columns: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let array = area.into_area_of_value()?;
    let rows = rows.option_i32(value_format)?;
    let columns = columns.option_i32(value_format)?;

    codcel_drop(array, rows, columns)
}

#[allow(clippy::too_many_arguments)]
pub fn offset(
    area: Value,
    rows: Value,
    cols: Value,
    height: Value,
    width: Value,
    ref_row: Value,
    ref_col: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let array = area.into_area_of_value()?;
    let rows = rows.i32(value_format)?;
    let cols = cols.i32(value_format)?;
    let height = height.option_i32(value_format)?;
    let width = width.option_i32(value_format)?;
    let ref_row = ref_row.i32(value_format)?;
    let ref_col = ref_col.i32(value_format)?;

    codcel_offset(array, rows, cols, height, width, ref_row, ref_col)
}

pub fn transpose(
    area: Value,
    _value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let array = area.into_area_of_value()?;
    codcel_transpose(array)
}

pub fn column(
    area: Value,
    _value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let array = area.into_area_of_value()?;
    codcel_column(array)
}

pub fn columns(
    area: Value,
    _value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let array = area.into_area_of_value()?;
    codcel_columns(array)
}

pub fn row(
    area: Value,
    _value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let array = area.into_area_of_value()?;
    codcel_row(array)
}

pub fn rows(
    area: Value,
    _value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let array = area.into_area_of_value()?;
    codcel_rows(array)
}

pub fn areas(
    reference: Value,
    _value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    codcel_areas(reference)
}

pub fn address(
    row_num: Value,
    col_num: Value,
    abs_num: Value,
    a1: Value,
    sheet_text: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    // A list or area gives the address for each cell, not for its first.
    crate::area::map_args(
        [row_num, col_num, abs_num, a1, sheet_text],
        |[row_num, col_num, abs_num, a1, sheet_text]| {
            let row_num = row_num.i32(value_format)?;
            let col_num = col_num.i32(value_format)?;
            let abs_num = abs_num.option_i32(value_format)?;
            let a1 = a1.option_bool(value_format)?;
            let sheet_text = sheet_text.option_string(value_format)?;
            codcel_address(row_num, col_num, abs_num, a1, sheet_text)
        },
    )
}

pub fn cell(
    info_type: Value,
    reference: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let info_type_str = info_type.string(value_format)?;
    codcel_cell(&info_type_str, &reference, value_format)
}

pub fn tocol(
    area: Value,
    ignore: Value,
    scan_by_column: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let array = area.into_area_of_value()?;
    let ignore = ignore.option_i32(value_format)?;
    let scan_by_column = scan_by_column.option_bool(value_format)?;
    codcel_tocol(array, ignore, scan_by_column)
}

pub fn torow(
    area: Value,
    ignore: Value,
    scan_by_column: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let array = area.into_area_of_value()?;
    let ignore = ignore.option_i32(value_format)?;
    let scan_by_column = scan_by_column.option_bool(value_format)?;
    codcel_torow(array, ignore, scan_by_column)
}

pub fn chooserows(
    area: Value,
    indices: Vec<Value>,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let array = area.into_area_of_value()?;
    let row_indices = vec_value_to_vec_i32(indices, value_format)?;
    codcel_chooserows(array, row_indices)
}

pub fn choosecols(
    area: Value,
    indices: Vec<Value>,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let array = area.into_area_of_value()?;
    let col_indices = vec_value_to_vec_i32(indices, value_format)?;
    codcel_choosecols(array, col_indices)
}

pub fn wraprows(
    area: Value,
    wrap_count: Value,
    pad_with: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let array = area.into_area_of_value()?;
    let wrap_count = wrap_count.i32(value_format)?;
    let pad_with = if pad_with.is_none() {
        None
    } else {
        Some(pad_with)
    };
    codcel_wraprows(array, wrap_count, pad_with)
}

pub fn wrapcols(
    area: Value,
    wrap_count: Value,
    pad_with: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let array = area.into_area_of_value()?;
    let wrap_count = wrap_count.i32(value_format)?;
    let pad_with = if pad_with.is_none() {
        None
    } else {
        Some(pad_with)
    };
    codcel_wrapcols(array, wrap_count, pad_with)
}

pub fn expand(
    area: Value,
    rows: Value,
    columns: Value,
    pad_with: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let array = area.into_area_of_value()?;
    let target_rows = if rows.is_none() {
        array.len() as i32
    } else {
        rows.i32(value_format)?
    };
    let columns = columns.option_i32(value_format)?;
    let pad_with = if pad_with.is_none() {
        None
    } else {
        Some(pad_with)
    };
    codcel_expand(array, target_rows, columns, pad_with)
}

pub fn trimrange(
    area: Value,
    trim_rows: Value,
    trim_columns: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let array = area.into_area_of_value()?;
    let trim_rows = trim_rows.option_i32(value_format)?;
    let trim_columns = trim_columns.option_i32(value_format)?;
    codcel_trimrange(array, trim_rows, trim_columns)
}

/// Unpacks the `Value::VecValue` envelope the transpiler emits for a
/// `MultipleArea` parameter into one normalised 2-D area per argument.
///
/// Deliberately matches on `VecValue` rather than calling `Value::vec_value()`:
/// that helper flattens an `AreaValue` into a single flat `Vec<Value>` of cells,
/// which would silently destroy the 2-D shape if a bare area were ever passed
/// instead of the envelope.
fn stack_arguments(values: Value) -> Result<Vec<Vec<Vec<Value>>>, Box<dyn Error + Send + Sync>> {
    let arguments = match values {
        Value::VecValue(arguments) => arguments,
        Value::OptionVecValue(Some(arguments)) => arguments,
        other => vec![other],
    };

    arguments
        .into_iter()
        .map(Value::into_area_of_value)
        .collect()
}

/// Excel-compatible `HSTACK` function.
/// Stacks arrays horizontally (side by side) into a single array.
///
/// # Parameters
/// - `values`: the `Value::VecValue` envelope holding one entry per argument.
/// - `_value_format`: format settings (unused; cells are copied verbatim).
///
/// # Returns
/// Returns a `Value::AreaValue` containing the combined array.
///
/// # Errors
/// Returns an error when no arrays are supplied or when any array is empty.
pub fn h_stack(
    values: Value,
    _value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    codcel_h_stack(stack_arguments(values)?)
}

/// Excel-compatible `VSTACK` function.
/// Stacks arrays vertically (one on top of another) into a single array.
///
/// # Parameters
/// - `values`: the `Value::VecValue` envelope holding one entry per argument.
/// - `_value_format`: format settings (unused; cells are copied verbatim).
///
/// # Returns
/// Returns a `Value::AreaValue` containing the combined array.
///
/// # Errors
/// Returns an error when no arrays are supplied or when any array is empty.
pub fn v_stack(
    values: Value,
    _value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    codcel_v_stack(stack_arguments(values)?)
}

/// The cells of a worksheet that an array formula fills: `rows` by `columns` of them, from the cell
/// `row`, `column` (from 1) of those with the formula. One cell is a single value.
///
/// - `fixed`: the formula was entered over a number of cells. One value, row or column fills them
///   all, and the cells past the end of a result are `#N/A`. A dynamic array leaves them blank.
/// - `across`: the formula fills cells of one row, so a list is a row and not a column.
/// - `order`: 0 gives the cells in their rows. 1 gives one row with all of them, column by column,
///   and 2 the same row by row.
///
/// A blank cell that the formula gives back is 0, as Excel shows it.
///
/// # Errors
/// When the place or the size is not a number.
#[allow(clippy::too_many_arguments)]
pub fn array_cells(
    array: Value,
    row: Value,
    column: Value,
    rows: Value,
    columns: Value,
    fixed: Value,
    across: Value,
    order: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let place = |value: Value| -> Result<usize, Box<dyn Error + Send + Sync>> {
        Ok(usize::try_from(value.i32(value_format)?)?)
    };
    let (row, column, rows, columns) = (place(row)?, place(column)?, place(rows)?, place(columns)?);
    let (fixed, across) = (fixed.bool(value_format)?, across.bool(value_format)?);
    let mut result = match array {
        Value::VecValue(cells) | Value::OptionVecValue(Some(cells)) if !across => {
            cells.into_iter().map(|cell| vec![cell]).collect()
        }
        Value::VecValue(cells) | Value::OptionVecValue(Some(cells)) => vec![cells],
        Value::AreaValue(cells) | Value::OptionAreaValue(Some(cells)) => cells,
        value => vec![vec![value]],
    };
    let one_row = result.len() == 1;
    let one_column = result.iter().all(|cells| cells.len() == 1);
    let mut cell = |row: usize, column: usize| {
        let row = if fixed && one_row { 0 } else { row };
        let column = if fixed && one_column { 0 } else { column };
        match result.get_mut(row).and_then(|cells| cells.get_mut(column)) {
            Some(Value::None) => Value::F64(0.0),
            // Each is read once, unless it fills several cells.
            Some(value) if fixed && (one_row || one_column) => value.clone(),
            Some(value) => std::mem::replace(value, Value::None),
            None if fixed => Value::Error(ExcelError::Na),
            None => Value::None,
        }
    };
    let (top, left) = (row.saturating_sub(1), column.saturating_sub(1));
    if rows == 1 && columns == 1 {
        return Ok(cell(top, left));
    }
    let lines = top..top + rows;
    let across_lines = left..left + columns;
    Ok(Value::AreaValue(match order.i32(value_format)? {
        1 => vec![across_lines
            .flat_map(|column| lines.clone().map(move |row| (row, column)))
            .map(|(row, column)| cell(row, column))
            .collect()],
        2 => vec![lines
            .flat_map(|row| across_lines.clone().map(move |column| (row, column)))
            .map(|(row, column)| cell(row, column))
            .collect()],
        _ => lines
            .map(|row| {
                across_lines
                    .clone()
                    .map(|column| cell(row, column))
                    .collect()
            })
            .collect(),
    }))
}

/*pub fn left(area: Value, num_chars: Value, value_format: &ValueFormat) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let values = area.into_area_of_value()?;

    // Extract the number of characters to take (default to 1 if not provided)
    let num_chars_option: Option<i32> = num_chars.option_i32(value_format).expect("LEFT: num_chars value is not a number");
    let chars_to_take = num_chars_option.unwrap_or(1);

    // Resultant 2D array for the final output
    let mut result: Vec<Vec<Value>> = Vec::new();

    // Iterate over each row in the 2D array
    for row in values.iter() {
        let mut result_row: Vec<Value> = Vec::new();

        // Iterate over each value (cell) in the row
        for value in row.iter() {
            let text_string = value.string(value_format).expect("LEFT: Text value is not a string");

            // Apply the `LEFT` logic for each string
            let left_value = if chars_to_take > text_string.len() as i32 {
                Value::String(text_string)  // Return the entire string if `chars_to_take` exceeds string length
            } else {
                Value::String(text_string.chars().take(chars_to_take as usize).collect())  // Take the first `chars_to_take` characters
            };

            // Add the processed string to the result row
            result_row.push(left_value);
        }

        // Add the processed row to the final result
        result.push(result_row);
    }

    // Return the 2D array as the final result
    Ok(Value::AreaValue(result))
}*/

pub fn excel_mod(
    area: Value,
    divisor: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if is_several(&divisor) {
        return map_args([area, divisor], |[number, divisor]| {
            excel_mod(number, divisor, value_format).map(Value::into_single_value)
        });
    }
    let divisor = divisor.f64(value_format)?;
    if divisor == 0.0 {
        return Err("#DIV/0! MOD: Division by zero error".into());
    }

    let values = area.into_area_of_value()?;

    // Resultant 2D array for the final output
    let mut result: Vec<Vec<Value>> = Vec::new();

    // Iterate over each row in the 2D array
    for row in values.iter() {
        let mut result_row: Vec<Value> = Vec::new();

        // Iterate over each value (cell) in the row
        for value in row.iter() {
            let number = value.f64(value_format).map_err(|_| coercion_error(value))?;

            // Excel gives up on a quotient this large.
            if (number / divisor).abs() >= 1.1259e12 {
                return Err("#NUM! MOD: The number is too large for the divisor".into());
            }
            // The exact remainder, with the sign of the divisor: MOD(5.5, 0.1) is
            // 0.0999999999999997, as 0.1 is stored as a little more.
            let remainder = number % divisor;
            let result = if remainder != 0.0 && (remainder < 0.0) != (divisor < 0.0) {
                remainder + divisor
            } else {
                remainder + 0.0
            };

            // Add the processed result to the result row
            result_row.push(Value::F64(result));
        }

        // Add the processed row to the final result
        result.push(result_row);
    }

    // Return the 2D array as the final result
    Ok(Value::AreaValue(result))
}

// Helper function to transpose a 2D vector
fn transpose_internal(area: &Vec<Vec<Value>>) -> Vec<Vec<Value>> {
    if area.is_empty() {
        return Vec::new();
    }

    let row_count = area.len();
    let col_count = area[0].len();
    let mut transposed: Vec<Vec<Value>> = vec![Vec::with_capacity(row_count); col_count];

    for row in area {
        for (col_idx, value) in row.iter().enumerate() {
            transposed[col_idx].push(value.clone());
        }
    }

    transposed
}

// Re-export information functions so generated code (which wildcards both
// `array_base::*` and `codcel_information::*`) sees the same symbol from both
// paths rather than two ambiguous wrappers.
pub use codcel_information::{error_type, iserr, iserror, isna};

pub fn len(area: Value, value_format: &ValueFormat) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let values = area.into_area_of_value()?;
    let is_array = values.iter().map(Vec::len).sum::<usize>() > 1;

    let mut result: Vec<Vec<Value>> = Vec::new();

    for row in values.iter() {
        let mut result_row: Vec<Value> = Vec::new();

        for value in row.iter() {
            // The error in a cell of an array is the result for that cell only.
            if let (Value::Error(error), true) = (value, is_array) {
                result_row.push(Value::Error(*error));
                continue;
            }
            let text_string = value.string(value_format)?;
            let len_value = Value::I32(text_string.chars().count() as i32);
            result_row.push(len_value);
        }

        result.push(result_row);
    }

    Ok(Value::AreaValue(result))
}

pub fn lenb(
    area: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let values = area.into_area_of_value()?;
    let is_array = values.iter().map(Vec::len).sum::<usize>() > 1;

    let mut result: Vec<Vec<Value>> = Vec::new();

    for row in values.iter() {
        let mut result_row: Vec<Value> = Vec::new();

        for value in row.iter() {
            // The error in a cell of an array is the result for that cell only.
            if let (Value::Error(error), true) = (value, is_array) {
                result_row.push(Value::Error(*error));
                continue;
            }
            let text_string = value.string(value_format)?;
            let len_value = Value::I32(dbcs_byte_len(&text_string) as i32);
            result_row.push(len_value);
        }

        result.push(result_row);
    }

    Ok(Value::AreaValue(result))
}

/// The rows of `area` in the order of `keys`: the position of a column, and whether it is
/// descending. Rows that are equal in a key are in the order of the next one.
fn sort_rows(area: Vec<Vec<Value>>, keys: &[(usize, bool)]) -> Vec<Vec<Value>> {
    let (valid_rows, invalid_rows): (Vec<_>, Vec<_>) = area
        .into_iter()
        .partition(|row| keys.iter().all(|(index, _)| row.len() > *index));

    // Text is sorted ignoring case: each key is lowercased once, not on every comparison. The sort
    // is stable, so rows with the same keys keep their order.
    let mut keyed: Vec<(Vec<Value>, Vec<Value>)> = valid_rows
        .into_iter()
        .map(|row| {
            let cells = keys.iter().map(|(index, _)| caseless(&row[*index]));
            (cells.collect(), row)
        })
        .collect();
    keyed.sort_by(|(a, _), (b, _)| {
        a.iter()
            .zip(b)
            .zip(keys)
            .map(|((a, b), (_, descending))| match (a, b) {
                (Value::String(a), Value::String(b)) if *descending => b.cmp(a),
                (Value::String(a), Value::String(b)) => a.cmp(b),
                _ => sort_order(a, b, *descending),
            })
            .find(|order| order.is_ne())
            .unwrap_or(Ordering::Equal)
    });
    let mut valid_rows: Vec<Vec<Value>> = keyed.into_iter().map(|(_, row)| row).collect();

    // Combine sorted valid rows with unsorted invalid rows
    valid_rows.extend(invalid_rows);
    valid_rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_value_format() -> ValueFormat {
        ValueFormat {
            use_excel_rounding: true,
            ..Default::default()
        }
    }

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
    fn an_error_in_an_array_is_the_length_of_its_own_cell() {
        let format = create_value_format();
        let error = Value::Error(crate::excel_error::ExcelError::Na);
        let text = Value::String("ab".to_string());
        let array = Value::VecValue(vec![text.clone(), error.clone()]);
        let expected = vec![vec![Value::I32(2), error.clone()]];
        assert_eq!(area(len(array.clone(), &format).unwrap()), expected);
        assert_eq!(area(lenb(array, &format).unwrap()), expected);
        assert!(len(error.clone(), &format).is_err());
        assert!(lenb(error, &format).is_err());
    }

    fn column_area(values: &[i32]) -> Value {
        Value::AreaValue(values.iter().map(|n| vec![Value::I32(*n)]).collect())
    }

    #[test]
    fn h_stack_unpacks_vec_value_envelope() {
        let envelope = Value::VecValue(vec![column_area(&[1, 2, 3]), column_area(&[4, 5, 6])]);
        let result = area(h_stack(envelope, &create_value_format()).unwrap());
        assert_eq!(result.len(), 3);
        assert_eq!(result[0].len(), 2);
        assert_eq!(i(&result[0][1]), 4);
        assert_eq!(i(&result[2][0]), 3);
    }

    #[test]
    fn h_stack_accepts_vec_value_row_argument() {
        // A 1-D range argument arrives as VecValue and normalises to one row.
        let envelope = Value::VecValue(vec![
            Value::VecValue(vec![Value::I32(1), Value::I32(2)]),
            Value::VecValue(vec![Value::I32(3), Value::I32(4)]),
        ]);
        let result = area(h_stack(envelope, &create_value_format()).unwrap());
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].len(), 4);
        assert_eq!(i(&result[0][3]), 4);
    }

    #[test]
    fn h_stack_accepts_scalar_arguments() {
        // =HSTACK(1, 2) -- two 1x1 areas.
        let envelope = Value::VecValue(vec![Value::I32(1), Value::I32(2)]);
        let result = area(h_stack(envelope, &create_value_format()).unwrap());
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].len(), 2);
        assert_eq!(i(&result[0][0]), 1);
        assert_eq!(i(&result[0][1]), 2);
    }

    #[test]
    fn h_stack_bare_area_keeps_its_shape() {
        // Defensive path: a bare AreaValue must not be flattened to one row.
        let result = area(h_stack(column_area(&[1, 2, 3]), &create_value_format()).unwrap());
        assert_eq!(result.len(), 3);
        assert_eq!(result[0].len(), 1);
    }

    #[test]
    fn h_stack_ragged_envelope_is_filled() {
        let envelope = Value::VecValue(vec![column_area(&[1, 2, 3]), column_area(&[4, 5])]);
        let result = area(h_stack(envelope, &create_value_format()).unwrap());
        assert_eq!(result.len(), 3);
        assert!(matches!(result[2][1], Value::Error(ExcelError::Na)));
    }

    #[test]
    fn v_stack_unpacks_vec_value_envelope() {
        let envelope = Value::VecValue(vec![
            Value::AreaValue(vec![vec![Value::I32(1), Value::I32(2)]]),
            Value::AreaValue(vec![vec![Value::I32(3), Value::I32(4)]]),
        ]);
        let result = area(v_stack(envelope, &create_value_format()).unwrap());
        assert_eq!(result.len(), 2);
        assert_eq!(result[0].len(), 2);
        assert_eq!(i(&result[1][0]), 3);
    }

    #[test]
    fn v_stack_accepts_vec_value_row_argument() {
        let envelope = Value::VecValue(vec![
            Value::VecValue(vec![Value::I32(1), Value::I32(2)]),
            Value::VecValue(vec![Value::I32(3), Value::I32(4)]),
        ]);
        let result = area(v_stack(envelope, &create_value_format()).unwrap());
        assert_eq!(result.len(), 2);
        assert_eq!(result[0].len(), 2);
        assert_eq!(i(&result[1][1]), 4);
    }

    #[test]
    fn v_stack_accepts_scalar_arguments() {
        let envelope = Value::VecValue(vec![Value::I32(1), Value::I32(2)]);
        let result = area(v_stack(envelope, &create_value_format()).unwrap());
        assert_eq!(result.len(), 2);
        assert_eq!(result[0].len(), 1);
        assert_eq!(i(&result[1][0]), 2);
    }

    #[test]
    fn v_stack_bare_area_keeps_its_shape() {
        let result = area(v_stack(column_area(&[1, 2, 3]), &create_value_format()).unwrap());
        assert_eq!(result.len(), 3);
        assert_eq!(result[0].len(), 1);
    }

    #[test]
    fn v_stack_ragged_envelope_is_filled() {
        let envelope = Value::VecValue(vec![
            Value::AreaValue(vec![vec![Value::I32(1), Value::I32(2)]]),
            Value::AreaValue(vec![vec![Value::I32(3)]]),
        ]);
        let result = area(v_stack(envelope, &create_value_format()).unwrap());
        assert_eq!(result.len(), 2);
        assert!(matches!(result[1][1], Value::Error(ExcelError::Na)));
    }

    fn strings(values: &[&str]) -> Vec<Value> {
        values
            .iter()
            .map(|v| Value::String(v.to_string()))
            .collect()
    }

    fn texts(row: &[Value]) -> Vec<String> {
        row.iter()
            .map(|v| v.string(&create_value_format()).unwrap())
            .collect()
    }

    #[test]
    fn sort_puts_blanks_last_and_numbers_before_text() {
        let format = create_value_format();
        let cells = [
            Value::None,
            Value::I32(2),
            strings(&["a"]).remove(0),
            Value::F64(1.5),
        ];
        let column = Value::AreaValue(cells.into_iter().map(|cell| vec![cell]).collect());
        let sorted = |order: i32| {
            let order = Value::I32(order);
            let rows = sort(column.clone(), Value::I32(1), order, Value::None, &format).unwrap();
            area(rows).concat()
        };
        let (number, text) = (Value::F64(1.5), strings(&["a"]).remove(0));
        assert_eq!(
            sorted(1),
            [number.clone(), Value::I32(2), text.clone(), Value::None]
        );
        assert_eq!(sorted(-1), [text, Value::I32(2), number, Value::None]);
    }

    #[test]
    fn sort_orders_text_ignoring_case_like_excel() {
        let column = Value::AreaValue(
            strings(&["MG", "Mazda", "apple", "Banana", "BMW"])
                .into_iter()
                .map(|v| vec![v])
                .collect(),
        );
        let format = create_value_format();
        let sorted = area(
            sort(
                column.clone(),
                Value::I32(1),
                Value::I32(1),
                Value::Bool(false),
                &format,
            )
            .unwrap(),
        );
        let sorted: Vec<String> = sorted.iter().map(|row| texts(row).remove(0)).collect();
        assert_eq!(sorted, vec!["apple", "Banana", "BMW", "Mazda", "MG"]);

        let descending = area(
            sort(
                column,
                Value::I32(1),
                Value::I32(-1),
                Value::Bool(false),
                &format,
            )
            .unwrap(),
        );
        let descending: Vec<String> = descending.iter().map(|row| texts(row).remove(0)).collect();
        assert_eq!(descending, vec!["MG", "Mazda", "BMW", "Banana", "apple"]);
    }

    #[test]
    fn sort_keeps_the_order_of_keys_that_differ_only_in_case() {
        let column = Value::AreaValue(
            strings(&["b", "A", "a", "B"])
                .into_iter()
                .map(|v| vec![v])
                .collect(),
        );
        let sorted = area(
            sort(
                column,
                Value::I32(1),
                Value::I32(1),
                Value::Bool(false),
                &create_value_format(),
            )
            .unwrap(),
        );
        let sorted: Vec<String> = sorted.iter().map(|row| texts(row).remove(0)).collect();
        assert_eq!(sorted, vec!["A", "a", "b", "B"]);
    }

    #[test]
    fn sort_takes_several_keys_each_with_its_order() {
        let list = |numbers: &[i32]| {
            Value::AreaValue(vec![numbers.iter().map(|n| Value::I32(*n)).collect()])
        };
        let rows = || {
            Value::AreaValue(vec![
                vec![Value::I32(1), Value::I32(5)],
                vec![Value::I32(2), Value::I32(7)],
                vec![Value::I32(1), Value::I32(9)],
            ])
        };
        let format = create_value_format();
        let sorted = |keys: &[i32], orders: &[i32]| {
            let result = sort(rows(), list(keys), list(orders), Value::None, &format);
            result.map(|value| area(value).iter().map(|row| i(&row[1])).collect::<Vec<_>>())
        };
        assert_eq!(sorted(&[1, 2], &[1, -1]).unwrap(), [9, 5, 7]);
        // One order is that of every key.
        assert_eq!(sorted(&[1, 2], &[-1]).unwrap(), [7, 9, 5]);
        for (keys, orders) in [
            (&[1, 2, 1][..], &[1, 1][..]),
            (&[1, 2], &[1, 0]),
            (&[1, 9], &[1]),
        ] {
            assert!(sorted(keys, orders).is_err(), "{keys:?} {orders:?}");
        }
    }

    #[test]
    fn sort_by_orders_text_keys_ignoring_case() {
        let values = Value::AreaValue(vec![strings(&["one", "two", "three"])]);
        let keys = Value::AreaValue(vec![strings(&["MG", "Mazda", "audi"])]);
        let sorted =
            area(sort_by(values, vec![(keys, Value::I32(1))], &create_value_format()).unwrap());
        assert_eq!(texts(&sorted[0]), vec!["three", "two", "one"]);
    }

    fn column(cells: Vec<Value>) -> Value {
        Value::AreaValue(cells.into_iter().map(|cell| vec![cell]).collect())
    }

    #[test]
    fn sort_by_puts_blanks_last_in_both_orders() {
        let keys = || {
            column(vec![
                Value::String("b".to_string()),
                Value::None,
                Value::F64(2.5),
                Value::Error(crate::excel_error::ExcelError::Na),
                Value::Bool(true),
            ])
        };
        let sorted = |order| {
            let rows = column(strings(&["text", "blank", "number", "error", "true"]));
            let format = create_value_format();
            let sorted = area(sort_by(rows, vec![(keys(), Value::I32(order))], &format).unwrap());
            sorted
                .concat()
                .iter()
                .flat_map(|cell| texts(std::slice::from_ref(cell)))
                .collect::<Vec<_>>()
        };
        assert_eq!(sorted(1), ["number", "text", "true", "error", "blank"]);
        assert_eq!(sorted(-1), ["error", "true", "text", "number", "blank"]);
    }

    #[test]
    fn sort_by_a_row_sorts_the_columns_and_by_a_column_the_rows() {
        let square = || Value::AreaValue(vec![strings(&["b", "a"]), strings(&["d", "c"])]);
        let row = Value::AreaValue(vec![vec![Value::I32(2), Value::I32(1)]]);
        let format = create_value_format();
        let sorted = area(sort_by(square(), vec![(row, Value::None)], &format).unwrap());
        assert_eq!(texts(&sorted.concat()), ["a", "b", "c", "d"]);
        let keys = column(vec![Value::I32(2), Value::I32(1)]);
        let sorted = area(sort_by(square(), vec![(keys, Value::None)], &format).unwrap());
        assert_eq!(texts(&sorted.concat()), ["d", "c", "b", "a"]);
    }

    #[test]
    fn sort_by_refuses_another_size_or_order() {
        let format = create_value_format();
        let sort = |keys: Vec<Value>, order| {
            let rows = column(strings(&["a", "b", "c"]));
            sort_by(rows, vec![(column(keys), Value::I32(order))], &format)
        };
        let keys = vec![Value::I32(1), Value::I32(2)];
        assert!(sort(keys.clone(), 1).is_err());
        assert!(sort([keys, vec![Value::I32(3)]].concat(), 2).is_err());
    }
}

#[cfg(test)]
mod unique_tests {
    use super::*;

    fn text(text: &str) -> Value {
        Value::String(text.to_string())
    }

    fn unique_of(area: Vec<Vec<Value>>, by_col: Value, exactly_once: Value) -> Value {
        unique(
            Value::AreaValue(area),
            by_col,
            exactly_once,
            &ValueFormat::default(),
        )
        .unwrap()
    }

    #[test]
    fn whole_rows_are_compared() {
        let row = |a: &str, b: f64| vec![text(a), Value::F64(b)];
        let area = vec![row("a", 5.0), row("b", 5.0), row("a", 5.0), row("a", 6.0)];
        assert_eq!(
            unique_of(area.clone(), Value::None, Value::None),
            Value::AreaValue(vec![row("a", 5.0), row("b", 5.0), row("a", 6.0)])
        );
        assert_eq!(
            unique_of(area, Value::None, Value::Bool(true)),
            Value::AreaValue(vec![row("b", 5.0), row("a", 6.0)])
        );
        let one_row = vec![vec![Value::F64(5.0), Value::F64(5.0)]];
        assert_eq!(
            unique_of(one_row.clone(), Value::None, Value::None),
            Value::AreaValue(one_row)
        );
    }

    #[test]
    fn text_is_compared_without_case_and_a_blank_stays() {
        let column = |cells: &[Value]| cells.iter().map(|c| vec![c.clone()]).collect::<Vec<_>>();
        let area = column(&[text("b"), text("B"), Value::None, text("a"), Value::None]);
        assert_eq!(
            unique_of(area, Value::None, Value::None),
            Value::AreaValue(column(&[text("b"), Value::None, text("a")]))
        );
    }

    #[test]
    fn columns_and_lists() {
        let row = vec![Value::F64(1.0), Value::F64(1.0), Value::F64(2.0)];
        let expected = Value::AreaValue(vec![vec![Value::F64(1.0), Value::F64(2.0)]]);
        let by_col = Value::OptionBool(Some(true));
        assert_eq!(unique_of(vec![row.clone()], by_col, Value::None), expected);
        let list = unique(
            Value::VecValue(row),
            Value::None,
            Value::None,
            &ValueFormat::default(),
        );
        assert_eq!(list.unwrap(), expected);
    }

    #[test]
    fn an_array_formula_fills_its_cells() {
        let format = ValueFormat::default();
        let number = |n: i32| Value::F64(f64::from(n));
        let get = |array: &Value, at: [i32; 4], fixed: bool, across: bool| {
            let [row, column, rows, columns] = at.map(Value::I32);
            array_cells(
                array.clone(),
                row,
                column,
                rows,
                columns,
                Value::Bool(fixed),
                Value::Bool(across),
                Value::I32(0),
                &format,
            )
            .unwrap()
        };
        let grid = Value::AreaValue(vec![
            vec![number(1), number(2)],
            vec![number(3), Value::None],
        ]);
        assert_eq!(get(&grid, [2, 1, 1, 1], true, false), number(3));
        // A blank cell is 0. Past the end is #N/A, or blank for a dynamic array.
        assert_eq!(get(&grid, [2, 2, 1, 1], true, false), number(0));
        assert_eq!(
            get(&grid, [3, 1, 1, 1], true, false),
            Value::Error(ExcelError::Na)
        );
        assert_eq!(get(&grid, [3, 1, 1, 1], false, false), Value::None);
        assert_eq!(
            get(&grid, [1, 1, 3, 1], false, false),
            Value::AreaValue(vec![vec![number(1)], vec![number(3)], vec![Value::None]])
        );
        // One value, row or column fills all the cells it was entered over.
        assert_eq!(get(&number(7), [4, 3, 1, 1], true, false), number(7));
        assert_eq!(get(&number(7), [2, 1, 1, 1], false, false), Value::None);
        let row = Value::AreaValue(vec![vec![number(1), number(2)]]);
        assert_eq!(get(&row, [3, 2, 1, 1], true, false), number(2));
        assert_eq!(
            get(&row, [1, 1, 2, 2], true, false),
            Value::AreaValue(vec![vec![number(1), number(2)]; 2])
        );
        assert_eq!(get(&row, [2, 1, 1, 1], false, false), Value::None);
        // For a function that takes a list: by column, or by row.
        let in_order = |order: i32| {
            let [one, two] = [1, 2].map(Value::I32);
            let no = Value::Bool(false);
            array_cells(
                grid.clone(),
                one.clone(),
                one,
                two.clone(),
                two,
                no.clone(),
                no,
                Value::I32(order),
                &format,
            )
            .unwrap()
        };
        assert_eq!(
            in_order(1),
            Value::AreaValue(vec![vec![number(1), number(3), number(2), number(0)]])
        );
        assert_eq!(
            in_order(2),
            Value::AreaValue(vec![vec![number(1), number(2), number(3), number(0)]])
        );
        // A list goes the way of the cells.
        let list = Value::VecValue(vec![number(1), number(2)]);
        assert_eq!(get(&list, [2, 1, 1, 1], true, false), number(2));
        assert_eq!(get(&list, [1, 2, 1, 1], true, true), number(2));
    }
}
