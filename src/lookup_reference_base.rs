// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::area::{is_several, map_args};
use crate::excel_error::{chosen_cell, coercion_error, err_to_box, ExcelError};
use crate::lookup_and_reference::codcel_choose::codcel_choose;
use crate::lookup_and_reference::codcel_h_lookup::h_lookup_in;
use crate::lookup_and_reference::codcel_index::codcel_index;
use crate::lookup_and_reference::codcel_lookup::{codcel_lookup, codcel_lookup_array};
use crate::lookup_and_reference::codcel_v_lookup::v_lookup_in;
use crate::lookup_and_reference::codcel_x_lookup::codcel_x_lookup;
use crate::lookup_and_reference::codcel_x_match::codcel_x_match;
use crate::lookup_and_reference::lookup_match::{approximate_match, LookupMatcher};
use crate::statistical_base::size_of;
use crate::value::Value::VecValue;
use crate::value::{FlatRef, Value};
use crate::value_format::ValueFormat;
use std::error::Error;

/// Excel-compatible `FORMULATEXT` function.
/// Returns the formula as a text string, adjusting for locale-specific separators.
/// - `formulas`: the formula value(s) to convert to text.
/// - `value_format`: locale settings including the decimal separator.
///
/// Returns the formula text with commas replaced by semicolons when the locale uses comma as decimal separator.
///
/// For single values, returns a `Value::String`; for arrays, returns `Value::VecValue` or `Value::AreaValue`.
pub fn formula_text(
    formulas: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if value_format.decimal_separator == "," {
        let formulas = formulas.area_of_string(value_format)?;

        let formulas: Vec<Vec<Value>> = formulas
            .iter()
            .map(|values| {
                values
                    .iter()
                    .map(|value| Value::String(value.replace(",", ";")))
                    .collect()
            })
            .collect();

        if formulas.len() == 1 && formulas[0].len() == 1 {
            Ok(formulas[0][0].clone())
        } else if formulas.len() == 1 {
            Ok(Value::VecValue(formulas[0].clone()))
        } else {
            Ok(Value::AreaValue(formulas))
        }
    } else {
        Ok(formulas)
    }
}

/// Excel-compatible `CHOOSE` function.
/// Returns a value from a list of values based on an index number.
/// - `indices`: the index (1-based) specifying which value to return.
/// - `values`: a list of values from which to choose (up to 254 values).
/// - `value_format`: locale settings for numeric conversion.
///
/// Returns the value at the specified index position.
///
/// Returns an error if the index is less than 1 or exceeds the number of available values.
pub fn choose(
    indices: Value,
    values: Vec<Value>,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    // A one-cell index (`CHOOSE(A1, "a", "b")`) is that cell's value: =CHOOSE(A1, "a", "b") with
    // A1 = 2 is "b" in Excel, and with A1 = #N/A it is #N/A.
    let indices = match &indices {
        Value::VecValue(row) | Value::OptionVecValue(Some(row)) if row.len() == 1 => {
            indices.into_single_value()
        }
        Value::AreaValue(rows) | Value::OptionAreaValue(Some(rows))
            if rows.len() == 1 && rows[0].len() == 1 =>
        {
            indices.into_single_value()
        }
        _ => indices,
    };
    // One index: the argument it picks, as it is (a value, or a whole range: `CHOOSE(2, 1,
    // A1:A3)` is A1:A3), so a function reading it sees what Excel's CHOOSE returns.
    if !matches!(
        indices,
        Value::VecValue(_)
            | Value::AreaValue(_)
            | Value::OptionVecValue(Some(_))
            | Value::OptionAreaValue(Some(_))
    ) {
        let index = indices.i32(value_format)?;
        return Ok(codcel_choose(vec![index], &values)?.remove(0));
    }
    choose_broadcast(&indices, &values, value_format)
}

/// The rows of `value` as a grid: a single value is 1x1, a list one row.
fn as_grid(value: &Value) -> Vec<Vec<Value>> {
    match value {
        Value::AreaValue(rows) | Value::OptionAreaValue(Some(rows)) => rows.clone(),
        Value::VecValue(row) | Value::OptionVecValue(Some(row)) => vec![row.clone()],
        other => vec![vec![other.clone()]],
    }
}

/// The element of `grid` at (`row`, `column`) when the grid is spread to a larger shape: a single
/// row or column is repeated, and a position beyond a larger grid is #N/A, as in Excel.
fn spread(grid: &[Vec<Value>], row: usize, column: usize) -> Value {
    let rows = grid.len();
    let columns = grid.first().map_or(0, Vec::len);
    let r = if rows == 1 { 0 } else { row };
    let c = if columns == 1 { 0 } else { column };
    grid.get(r)
        .and_then(|cells| cells.get(c))
        .cloned()
        .unwrap_or(Value::Error(ExcelError::Na))
}

/// CHOOSE with an array of indices: element (i, j) is the argument the index at (i, j) picks, at
/// (i, j). The index and the arguments are spread to the largest shape among them, so
/// `CHOOSE({1,2}, B1:B3, A1:A3)` is the 3x2 table of B1:B3 beside A1:A3 (`VLOOKUP(x, CHOOSE(...), 2)`
/// looks to the left). An index that is not 1 to the number of arguments is #VALUE! there.
fn choose_broadcast(
    indices: &Value,
    values: &[Value],
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let index_grid = as_grid(indices);
    let grids: Vec<Vec<Vec<Value>>> = values.iter().map(as_grid).collect();
    let rows = std::iter::once(&index_grid)
        .chain(&grids)
        .map(Vec::len)
        .max()
        .unwrap_or(0);
    let columns = std::iter::once(&index_grid)
        .chain(&grids)
        .map(|grid| grid.first().map_or(0, Vec::len))
        .max()
        .unwrap_or(0);
    let result: Vec<Vec<Value>> = (0..rows)
        .map(|i| {
            (0..columns)
                .map(|j| match spread(&index_grid, i, j) {
                    Value::Error(error) => Value::Error(error),
                    index => match index.i32(value_format) {
                        Ok(k) if k >= 1 && (k as usize) <= grids.len() => {
                            chosen_cell(spread(&grids[k as usize - 1], i, j))
                        }
                        _ => Value::Error(ExcelError::Value),
                    },
                })
                .collect()
        })
        .collect();
    Ok(if rows == 1 {
        VecValue(result.into_iter().next().unwrap_or_default())
    } else {
        Value::AreaValue(result)
    })
}

/// Excel-compatible `MATCH` function.
/// Returns the relative position of a value within an array.
/// - `lookup_value`: the value to search for in the lookup array.
/// - `lookup_array`: a contiguous range of cells or array containing possible lookup values.
/// - `match_type`: specifies the match behavior:
///   - `1` or omitted: finds the largest value less than or equal to `lookup_value` (array must be sorted ascending).
///   - `0`: finds the first value exactly equal to `lookup_value` (supports wildcards `*` and `?`).
///   - `-1`: finds the smallest value greater than or equal to `lookup_value` (array must be sorted descending).
/// - `value_format`: locale settings for type conversion.
///
/// Returns the 1-based position of the matched value.
///
/// Returns an error if no match is found.
pub fn match_array(
    lookup_value: Value,
    lookup_array: Value,
    match_type: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    match_array_ref(lookup_value, &lookup_array, match_type, value_format)
}

/// [`match_array`] reading `lookup_array` where it is. The cells are compared by reference, with
/// the same comparisons.
pub fn match_array_ref(
    lookup_value: Value,
    lookup_array: &Value,
    match_type: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if is_several(&lookup_value) {
        return map_args([lookup_value], |[lookup_value]| {
            match_array_ref(lookup_value, lookup_array, match_type.clone(), value_format)
        });
    }
    let lookup_value = blank_as_zero(searched_value(lookup_value, value_format)?);
    // Excel searches one row or one column, never a block.
    if let Value::AreaValue(rows) | Value::OptionAreaValue(Some(rows)) = lookup_array {
        if rows.len() > 1 && rows.iter().any(|row| row.len() > 1) {
            return Err("#N/A MATCH: The range must be one row or one column".into());
        }
    }
    let lookup_array = lookup_array.flattened_ref()?;
    // Any number above 0 is 1, and any below is -1.
    let match_type = match_type.option_f64(value_format)?.map_or(1, |number| {
        i32::from(number > 0.0) - i32::from(number < 0.0)
    });

    // An exact match compares as Excel's lookups do: `2` is `2.0` whatever the storage type, text
    // ignores case, and `*`, `?` and `~` in the text looked for are wildcards.
    let cells: Vec<&Value> = match &lookup_array {
        FlatRef::Borrowed(cells) => cells.clone(),
        FlatRef::Owned(cells) => cells.iter().collect(),
    };
    let numbers;
    let cells = if cells.iter().any(|cell| is_date(cell)) {
        numbers = dates_as_numbers(cells.into_iter().cloned().collect(), value_format)?;
        numbers.iter().collect()
    } else {
        cells
    };
    if cells.is_empty() {
        return Err("#N/A MATCH: Array cannot be empty".into());
    }
    if match_type == 0 {
        let matcher = LookupMatcher::new(&lookup_value)?;
        return cells
            .iter()
            .position(|cell| matcher.matches(cell))
            .map(|i| Value::I32(i as i32 + 1))
            .ok_or_else(|| "#N/A MATCH: Exact match not found.".into());
    }
    approximate_match(&lookup_value, &cells, match_type < 0)
        .map(|i| Value::I32(i as i32 + 1))
        .ok_or_else(|| "#N/A MATCH: No match found.".into())
}

/// The one value a lookup looks for. An error is never found, even among the same errors: it is
/// the result, whatever the lookup gives when nothing is found.
fn searched_value(
    lookup_value: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    match lookup_value.into_single_value() {
        Value::Error(error) => Err(err_to_box(error)),
        value => date_as_number(value, value_format),
    }
}

/// Whether a cell is a date or time, which a lookup finds by its number.
fn is_date(cell: &Value) -> bool {
    matches!(
        cell,
        Value::ChronoDateTime(_)
            | Value::Time(_)
            | Value::OptionChronoDateTime(Some(_))
            | Value::OptionTime(Some(_))
    )
}

/// A date or time as its number, and any other value as it is.
fn date_as_number(
    cell: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if is_date(&cell) {
        return Ok(Value::F64(cell.f64(value_format)?));
    }
    Ok(cell)
}

/// The cells that a lookup searches, with a date or time as its number.
fn dates_as_numbers(
    cells: Vec<Value>,
    value_format: &ValueFormat,
) -> Result<Vec<Value>, Box<dyn Error + Send + Sync>> {
    if !cells.iter().any(is_date) {
        return Ok(cells);
    }
    cells
        .into_iter()
        .map(|cell| date_as_number(cell, value_format))
        .collect()
}

/// The value `MATCH`, `VLOOKUP`, `HLOOKUP` and `LOOKUP` look for: 0 for a blank one.
pub fn blank_as_zero(lookup_value: Value) -> Value {
    if lookup_value.is_none() {
        Value::I32(0)
    } else {
        lookup_value
    }
}

/// Excel-compatible `VLOOKUP` function.
/// Searches for a value in the first column of a table and returns a value in the same row from a specified column.
/// - `lookup_value`: the value to search for in the first column of the table.
/// - `lookup_array`: a 2D array (table) containing the data to search.
/// - `col_index_num`: the column number (1-based) in the table from which to return a value.
/// - `range_lookup`: determines the match type:
///   - `true` or omitted: approximate match (first column must be sorted ascending).
///   - `false`: exact match required, and the lookup value may contain the wildcards `*`,
///     `?` and the escape `~`.
/// - `value_format`: locale settings for type conversion.
///
/// Returns the value from the specified column in the matching row. Matching is
/// case-insensitive, and numbers match across storage types, but numbers never match text.
///
/// Returns `#VALUE!` when `col_index_num` is less than 1, `#REF!` when it exceeds the table
/// width, and `#N/A` when no row matches.
pub fn v_lookup_array(
    lookup_value: Value,
    lookup_array: Value,
    col_index_num: Value,
    range_lookup: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let mut lookup_array = lookup_array.into_area_of_value()?;
    for searched in lookup_array.iter_mut().filter_map(|row| row.first_mut()) {
        *searched = date_as_number(std::mem::replace(searched, Value::None), value_format)?;
    }
    let range_lookup = range_lookup.option_bool(value_format)?;
    let find = |lookup_value: Value, index: Value| {
        let lookup_value = blank_as_zero(searched_value(lookup_value, value_format)?);
        v_lookup_in(
            &lookup_value,
            &lookup_array,
            index.i32(value_format)?,
            range_lookup,
        )
    };
    // Several values looked for give a result each, all from the first of several indices.
    if is_several(&lookup_value) {
        let index = col_index_num.into_single_value();
        return map_args([lookup_value], |[lookup_value]| {
            find(lookup_value, index.clone())
        });
    }
    let lookup_value = lookup_value.into_single_value();
    if is_several(&col_index_num) {
        return map_args([col_index_num], |[index]| find(lookup_value.clone(), index));
    }
    find(lookup_value, col_index_num)
}

/// Excel-compatible `INDEX` function.
/// Returns the value at a specified row and column intersection within an array.
/// - `array`: the range or array from which to return a value.
/// - `row_num`: the row number (1-based) in the array. Use `0` to return the entire column.
/// - `column_num`: the column number (1-based) in the array. Use `0` or omit to return the entire row.
/// - `value_format`: locale settings for type conversion.
///
/// Returns the value at the intersection of the specified row and column.
///
/// Returns an error if row or column numbers are out of range.
pub fn index_array(
    array: Value,
    row_num: Value,
    column_num: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if is_several(&row_num) || is_several(&column_num) {
        return map_args([row_num, column_num], |[row_num, column_num]| {
            index_array(array.clone(), row_num, column_num, value_format)
                .map(Value::into_single_value)
        });
    }
    let array = array.into_area_of_value()?;
    let row_num = row_num.i32(value_format)?;
    let column_num = column_num.option_i32(value_format)?;

    codcel_index(array, row_num, column_num)
}

/// Excel-compatible `LOOKUP` function.
/// Searches for a value in a vector and returns a value from the same position in a second vector.
/// - `lookup_value`: the value to search for in the lookup array.
/// - `lookup_array`: a one-row or one-column range to search (must be sorted in ascending order).
/// - `result_vector`: a one-row or one-column range from which to return the result. If omitted, the lookup array is used.
/// - `value_format`: locale settings (unused for a single value).
///
/// Returns the value from `result_vector` at the position where the match was found.
///
/// The function finds the largest value less than or equal to `lookup_value`.
///
/// Returns an error if no suitable match is found.
#[allow(clippy::only_used_in_recursion)]
pub fn lookup_array(
    lookup_value: Value,
    lookup_array: Value,
    result_vector: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if is_several(&lookup_value) {
        return map_args([lookup_value], |[value]| {
            self::lookup_array(
                value,
                lookup_array.clone(),
                result_vector.clone(),
                value_format,
            )
        });
    }
    let lookup_value = blank_as_zero(searched_value(lookup_value, value_format)?);
    let result_vector = result_vector.option_vec_of_value()?;
    // Without results, a block is searched in its first column (or row) and gives its last one's.
    let is_block = matches!(&lookup_array, Value::AreaValue(rows)
        if rows.len() > 1 && rows.first().is_some_and(|row| row.len() > 1));
    if is_block && result_vector.is_none() {
        let mut block = lookup_array.into_area_of_value()?;
        if let Some(row) = block.first_mut() {
            *row = dates_as_numbers(std::mem::take(row), value_format)?;
        }
        for cell in block.iter_mut().filter_map(|row| row.first_mut()) {
            *cell = date_as_number(std::mem::replace(cell, Value::None), value_format)?;
        }
        return codcel_lookup_array(lookup_value, block);
    }
    let lookup_array = dates_as_numbers(lookup_array.into_flattened_vec_value()?, value_format)?;
    codcel_lookup(lookup_value, lookup_array, result_vector)
}

/// Excel-compatible `HLOOKUP` function.
/// Searches for a value in the first row of a table and returns a value in the same column from a specified row.
/// - `lookup_value`: the value to search for in the first row of the table.
/// - `lookup_array`: a 2D array (table) containing the data to search.
/// - `col_index_num`: the row number (1-based) in the table from which to return a value.
/// - `range_lookup`: determines the match type:
///   - `true` or omitted: approximate match (first row must be sorted ascending).
///   - `false`: exact match required, and the lookup value may contain the wildcards `*`,
///     `?` and the escape `~`.
/// - `value_format`: locale settings for type conversion.
///
/// Returns the value from the specified row in the matching column. Matching is
/// case-insensitive, and numbers match across storage types, but numbers never match text.
///
/// Returns `#VALUE!` when `col_index_num` is less than 1, `#REF!` when it exceeds the table
/// height, and `#N/A` when no column matches.
pub fn h_lookup_array(
    lookup_value: Value,
    lookup_array: Value,
    col_index_num: Value,
    range_lookup: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let mut lookup_array = lookup_array.into_area_of_value()?;
    if let Some(searched) = lookup_array.first_mut() {
        *searched = dates_as_numbers(std::mem::take(searched), value_format)?;
    }
    let range_lookup = range_lookup.option_bool(value_format)?;
    let find = |lookup_value: Value, index: Value| {
        let lookup_value = blank_as_zero(searched_value(lookup_value, value_format)?);
        h_lookup_in(
            &lookup_value,
            &lookup_array,
            index.i32(value_format)?,
            range_lookup,
        )
    };
    // Several values looked for give a result each, all from the first of several indices.
    if is_several(&lookup_value) {
        let index = col_index_num.into_single_value();
        return map_args([lookup_value], |[lookup_value]| {
            find(lookup_value, index.clone())
        });
    }
    let lookup_value = lookup_value.into_single_value();
    if is_several(&col_index_num) {
        return map_args([col_index_num], |[index]| find(lookup_value.clone(), index));
    }
    find(lookup_value, col_index_num)
}

/// Excel-compatible `XLOOKUP` function.
/// Searches for a value in a range and returns a corresponding value from another range.
/// - `lookup_value`: the value to search for.
/// - `lookup_array`: the array or range to search.
/// - `return_array`: the array or range from which to return values.
/// - `if_not_found`: the value to return if no match is found. If omitted, returns an error on no match.
/// - `match_mode`: specifies the match type:
///   - `0` or omitted: exact match.
///   - `-1`: exact match or next smaller item.
///   - `1`: exact match or next larger item.
///   - `2`: wildcard match (`*`, `?`, `~`).
/// - `search_mode`: specifies the search direction:
///   - `1` or omitted: search first to last.
///   - `-1`: search last to first.
///   - `2`: binary search ascending (lookup array must be sorted ascending).
///   - `-2`: binary search descending (lookup array must be sorted descending).
/// - `value_format`: locale settings for type conversion.
///
/// Returns the corresponding value from `return_array` at the matched position.
pub fn x_lookup_array(
    lookup_value: Value,
    lookup_array: Value,
    return_array: Value,
    if_not_found: Value,
    match_mode: Value,
    search_mode: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let return_array = x_lookup_return_entries(&lookup_array, return_array)?;
    let lookup_array = dates_as_numbers(lookup_array.into_flattened_vec_value()?, value_format)?;
    let match_mode = match_mode.option_i32(value_format)?;
    let search_mode = search_mode.option_i32(value_format)?;
    let find = |lookup_value: Value, lookup_array, return_array, if_not_found: Value| {
        codcel_x_lookup(
            searched_value(lookup_value, value_format)?,
            lookup_array,
            return_array,
            if_not_found.option_value()?,
            match_mode,
            search_mode,
        )
    };
    // Several values give a result each: the first cell of the row or column found for it.
    if is_several(&lookup_value) {
        return map_args([lookup_value], |[value]| {
            find(
                value,
                lookup_array.clone(),
                return_array.clone(),
                if_not_found.clone(),
            )
            .map(Value::into_single_value)
        });
    }
    find(lookup_value, lookup_array, return_array, if_not_found)
}

/// What XLOOKUP can return for each entry of `lookup_array`: the cell of a one-row or one-column
/// `return_array`, or, when `return_array` has several rows and columns, the whole row (for a
/// lookup down a column) or column (for a lookup along a row) at that position, as in Excel:
/// `XLOOKUP("c", A1:A3, B1:C3)` is the row B3:C3.
fn x_lookup_return_entries(
    lookup_array: &Value,
    return_array: Value,
) -> Result<Vec<Value>, Box<dyn Error + Send + Sync>> {
    let is_grid = matches!(&return_array, Value::AreaValue(rows) | Value::OptionAreaValue(Some(rows))
        if rows.len() > 1 && rows.first().is_some_and(|row| row.len() > 1));
    if !is_grid {
        return return_array.into_flattened_vec_value();
    }
    let lookup = lookup_array.clone().into_area_of_value()?;
    let grid = return_array.clone().into_area_of_value()?;
    let (lookup_rows, lookup_columns) = (lookup.len(), lookup.first().map_or(0, Vec::len));
    let columns = grid.first().map_or(0, Vec::len);
    if lookup_columns == 1 && lookup_rows == grid.len() {
        Ok(grid
            .into_iter()
            .map(|row| Value::AreaValue(vec![row]))
            .collect())
    } else if lookup_rows == 1 && lookup_columns == columns {
        Ok((0..columns)
            .map(|c| Value::AreaValue(grid.iter().map(|row| vec![row[c].clone()]).collect()))
            .collect())
    } else {
        return_array.into_flattened_vec_value()
    }
}

/// Excel-compatible `XMATCH` function.
/// Returns the relative position of a value in an array with flexible matching options.
/// - `lookup_value`: the value to search for.
/// - `lookup_array`: the array or range to search.
/// - `match_mode`: specifies the match type:
///   - `0` or omitted: exact match.
///   - `-1`: exact match or next smaller item.
///   - `1`: exact match or next larger item.
///   - `2`: wildcard match (`*`, `?`, `~`).
/// - `search_mode`: specifies the search direction:
///   - `1` or omitted: search first to last.
///   - `-1`: search last to first.
///   - `2`: binary search ascending (lookup array must be sorted ascending).
///   - `-2`: binary search descending (lookup array must be sorted descending).
/// - `value_format`: locale settings for type conversion.
///
/// Returns the 1-based position of the matched value.
///
/// Returns an error if no match is found.
pub fn x_match_array(
    lookup_value: Value,
    lookup_array: Value,
    match_mode: Value,
    search_mode: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if is_several(&lookup_value) {
        return map_args([lookup_value], |[lookup_value]| {
            x_match_array(
                lookup_value,
                lookup_array.clone(),
                match_mode.clone(),
                search_mode.clone(),
                value_format,
            )
        });
    }
    let lookup_value = searched_value(lookup_value, value_format)?;
    // MATCH finds nothing in a block.
    if matches!(size_of(&lookup_array), Some((rows, columns)) if rows > 1 && columns > 1) {
        return Err(err_to_box(ExcelError::Value));
    }
    let lookup_array = dates_as_numbers(lookup_array.into_flattened_vec_value()?, value_format)?;
    let match_mode = match_mode.option_i32(value_format)?;
    let search_mode = search_mode.option_i32(value_format)?;

    Ok(Value::I32(codcel_x_match(
        lookup_value,
        lookup_array,
        match_mode,
        search_mode,
    )?))
}

/// Whether a value of FILTER's `include` keeps its row or column. An error in it, and a text that is
/// not TRUE, FALSE or a number, is the error of the whole FILTER.
fn is_included(
    include: &Value,
    value_format: &ValueFormat,
) -> Result<bool, Box<dyn Error + Send + Sync>> {
    if include.is_none() {
        return Ok(false);
    }
    include
        .bool(value_format)
        .map_err(|_| coercion_error(include))
}

/// FILTER on a grid, keeping its shape as Excel does: an include row as wide as the grid keeps
/// the columns where it is true (a row stays a row), and an include column as tall as the grid
/// keeps the rows where it is true. `None` for a list as long as a single
/// row or column, and `#VALUE!` when the include fits neither way.
fn filter_area(
    array: &Value,
    include: &Value,
    value_format: &ValueFormat,
) -> Result<Option<Vec<Vec<Value>>>, Box<dyn Error + Send + Sync>> {
    let grid = array.clone().into_area_of_value()?;
    let mask_grid = include.clone().into_area_of_value()?;
    let rows = grid.len();
    let columns = grid.first().map_or(0, Vec::len);
    let truthy = |v: &Value| is_included(v, value_format);
    // One include per column: a single include row as wide as the grid (not also as tall, which
    // is the include column case below).
    let by_columns = mask_grid.len() == 1 && mask_grid[0].len() == columns && columns > 1;
    if by_columns {
        let keep: Vec<bool> = mask_grid[0].iter().map(truthy).collect::<Result<_, _>>()?;
        let result = grid
            .iter()
            .map(|row| {
                row.iter()
                    .zip(&keep)
                    .filter(|(_, k)| **k)
                    .map(|(v, _)| v.clone())
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        return Ok(Some(result));
    }
    // One include per row: an include column as tall as the grid.
    if mask_grid.len() == rows && mask_grid.iter().all(|r| r.len() == 1) {
        let mut result = Vec::new();
        for (row, m) in grid.into_iter().zip(mask_grid.iter()) {
            if truthy(&m[0])? {
                result.push(row);
            }
        }
        return Ok(Some(result));
    }
    // A list has no direction, so one as long as a single row or column is for its cells.
    let cells = |grid: &[Vec<Value>]| grid.iter().map(Vec::len).sum::<usize>();
    let is_line = rows == 1 || columns == 1;
    let is_list = |v: &Value| !matches!(v, Value::AreaValue(_) | Value::OptionAreaValue(_));
    if !is_line || cells(&grid) != cells(&mask_grid) || !(is_list(array) || is_list(include)) {
        return Err(err_to_box(ExcelError::Value));
    }
    Ok(None)
}

/// The error of a FILTER that keeps nothing and has no `if_empty`: Excel's `#CALC!`, with a
/// message saying what happened. Table engines raise the same one.
///
/// Nothing matching is often expected; a workbook that expects it gives FILTER an `if_empty`
/// (`FILTER(A:A, B:B="x", "")`), which then comes back as an ordinary result, as in Excel.
pub fn filter_no_match_error() -> Box<dyn Error + Send + Sync> {
    "#CALC! FILTER: no rows match the condition (give FILTER an if_empty argument for a result to use instead)".into()
}

/// Excel-compatible `FILTER` function for array values.
/// Filters an array based on a boolean include mask.
/// Used when FILTER is called inside a lambda (BYROW, MAP, etc.) with lambda parameters.
///
/// - `array`: the array to filter
/// - `include`: boolean array (same size) - true keeps element, false excludes
/// - `if_empty`: value to return if all elements are filtered out; [`filter_without_if_empty`]
///   when FILTER has none, which makes keeping nothing `#CALC!`, as in Excel. A blank cell as
///   `if_empty` is 0, as in Excel.
/// - `value_format`: locale settings for type conversion
///
/// Returns filtered array containing only elements where include is truthy.
pub fn filter_array(
    array: Value,
    include: Value,
    if_empty: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    // One condition is that of every cell: `FILTER(A1:A9,B1="all")`.
    if !is_several(&include) {
        // Only a single row or column: one condition is not for the rows of a block.
        if matches!(size_of(&array), Some((rows, columns)) if rows > 1 && columns > 1) {
            return Err(err_to_box(ExcelError::Value));
        }
        return if is_included(&include.into_single_value(), value_format)? {
            Ok(array)
        } else {
            if_empty_or_no_match(if_empty)
        };
    }
    let is_area = |v: &Value| matches!(v, Value::AreaValue(_) | Value::OptionAreaValue(Some(_)));
    if is_area(&array) || is_area(&include) {
        if let Some(result) = filter_area(&array, &include, value_format)? {
            if result.is_empty() || result[0].is_empty() {
                return if_empty_or_no_match(if_empty);
            }
            return Ok(Value::AreaValue(result));
        }
    }

    let array_elements = array.into_flattened_vec_value()?;
    let include_elements = include.into_flattened_vec_value()?;

    if array_elements.len() != include_elements.len() {
        return Err(err_to_box(ExcelError::Value));
    }

    let mut results: Vec<Value> = Vec::new();
    for (elem, inc) in array_elements.into_iter().zip(include_elements) {
        if is_included(&inc, value_format)? {
            results.push(elem);
        }
    }

    if results.is_empty() {
        if_empty_or_no_match(if_empty)
    } else {
        Ok(Value::VecValue(results))
    }
}

/// The `if_empty` of a FILTER written without one (`FILTER(A:A, B:B="x")`, or with the argument
/// left empty, `FILTER(A:A, B:B="x", )`): keeping nothing is then `#CALC!`. It is that error, so
/// a blank cell (`Value::None`) can stay a blank cell.
pub fn filter_without_if_empty() -> Value {
    Value::Error(ExcelError::Calc)
}

/// FILTER's result when it keeps nothing, as Excel gives it: `#CALC!` (saying no rows match) for
/// a FILTER without `if_empty`, the error of an `if_empty` that is one, 0 for a blank cell, and
/// any other `if_empty` as it is. The generated table code uses it too, for a table FILTER that
/// matched no rows.
pub fn if_empty_or_no_match(if_empty: Value) -> Result<Value, Box<dyn Error + Send + Sync>> {
    match if_empty {
        Value::Error(ExcelError::Calc) => Err(filter_no_match_error()),
        Value::Error(error) => Err(err_to_box(error)),
        Value::None
        | Value::OptionF64(None)
        | Value::OptionI32(None)
        | Value::OptionString(None)
        | Value::OptionBool(None) => Ok(Value::F64(0.0)),
        given => Ok(given),
    }
}

#[cfg(test)]
mod filter_array_shape_tests {
    use super::*;

    /// `DATE(1900,1,5)` is 5 and `TIME(12,0,0)` is 0.5, whichever of the two is a date.
    #[test]
    fn a_date_or_time_is_found_by_its_number() {
        let format = ValueFormat::default();
        let one = || Value::I32(1);
        let date = |day: i32| {
            crate::date_time_base::date(Value::I32(1900), one(), Value::I32(day), &format).unwrap()
        };
        let noon =
            crate::date_time_base::time(Value::I32(12), Value::I32(0), Value::I32(0), &format);
        let numbers = || Value::VecValue(vec![Value::I32(2), Value::I32(5), Value::I32(8)]);
        let exact = || Value::Bool(false);
        let found = match_array(date(5), numbers(), Value::I32(0), &format).unwrap();
        assert_eq!(found, Value::I32(2));
        let found = match_array(
            Value::I32(5),
            Value::VecValue(vec![date(2), date(5)]),
            Value::I32(0),
            &format,
        );
        assert_eq!(found.unwrap(), Value::I32(2));
        let times = Value::VecValue(vec![Value::F64(0.25), Value::F64(0.5)]);
        let found = x_match_array(noon.unwrap(), times, Value::None, Value::None, &format);
        assert_eq!(found.unwrap(), Value::I32(2));
        let block = || {
            Value::AreaValue(vec![
                vec![date(2), Value::I32(3)],
                vec![date(5), Value::I32(7)],
            ])
        };
        let found = v_lookup_array(Value::I32(5), block(), Value::I32(2), exact(), &format);
        assert_eq!(found.unwrap(), Value::I32(7));
        let found = lookup_array(Value::I32(6), block(), Value::None, &format);
        assert_eq!(found.unwrap(), Value::I32(7));
    }

    /// One condition is for every cell of a row or column, and for no block.
    #[test]
    fn one_condition_keeps_or_drops_a_whole_list() {
        let format = ValueFormat::default();
        let list = || Value::VecValue(vec![Value::I32(1), Value::I32(2)]);
        let keep = |array, condition| {
            filter_array(
                array,
                Value::Bool(condition),
                filter_without_if_empty(),
                &format,
            )
        };
        assert_eq!(keep(list(), true).unwrap(), list());
        let error = keep(list(), false).unwrap_err();
        assert_eq!(ExcelError::from_err(error.as_ref()), ExcelError::Calc);
        let block = Value::AreaValue(vec![vec![Value::I32(1); 2]; 2]);
        let error = keep(block, true).unwrap_err();
        assert_eq!(ExcelError::from_err(error.as_ref()), ExcelError::Value);
    }

    #[test]
    fn an_error_looked_for_is_the_result() {
        let format = ValueFormat::default();
        let div = || Value::Error(ExcelError::Div0);
        let list = || Value::VecValue(vec![Value::I32(1), div()]);
        let exact = || Value::Bool(false);
        let results = [
            match_array(div(), list(), Value::I32(0), &format),
            match_array(div(), list(), Value::None, &format),
            x_match_array(div(), list(), Value::None, Value::None, &format),
            v_lookup_array(div(), list(), Value::I32(1), exact(), &format),
            h_lookup_array(div(), list(), Value::I32(1), exact(), &format),
            lookup_array(div(), list(), Value::None, &format),
            x_lookup_array(
                div(),
                list(),
                list(),
                Value::String("none".to_string()),
                Value::None,
                Value::None,
                &format,
            ),
        ];
        for result in results {
            assert_eq!(
                ExcelError::from_err(result.unwrap_err().as_ref()),
                ExcelError::Div0
            );
        }
    }

    fn f(n: f64) -> Value {
        Value::F64(n)
    }

    #[test]
    fn a_row_filtered_by_a_row_stays_a_row() {
        let array = Value::AreaValue(vec![vec![f(1.0), f(5.0), f(10.0)]]);
        let include = Value::AreaValue(vec![vec![
            Value::Bool(false),
            Value::Bool(true),
            Value::Bool(true),
        ]]);
        let result = filter_array(array, include, Value::None, &ValueFormat::default()).unwrap();
        assert_eq!(result, Value::AreaValue(vec![vec![f(5.0), f(10.0)]]));
    }

    #[test]
    fn a_grid_filtered_by_a_column_keeps_whole_rows() {
        let array = Value::AreaValue(vec![
            vec![f(1.0), f(2.0)],
            vec![f(3.0), f(4.0)],
            vec![f(5.0), f(6.0)],
        ]);
        let include = Value::AreaValue(vec![
            vec![Value::Bool(true)],
            vec![Value::Bool(false)],
            vec![Value::Bool(true)],
        ]);
        let result = filter_array(array, include, Value::None, &ValueFormat::default()).unwrap();
        assert_eq!(
            result,
            Value::AreaValue(vec![vec![f(1.0), f(2.0)], vec![f(5.0), f(6.0)]])
        );
    }

    #[test]
    fn a_column_filtered_by_a_column_stays_a_column() {
        let array = Value::AreaValue(vec![vec![f(1.0)], vec![f(2.0)], vec![f(3.0)]]);
        let include = Value::AreaValue(vec![
            vec![Value::Bool(true)],
            vec![Value::Bool(false)],
            vec![Value::Bool(true)],
        ]);
        let result = filter_array(array, include, Value::None, &ValueFormat::default()).unwrap();
        // Not a list, which ROWS, SORT and UNIQUE read as one row.
        assert_eq!(result, Value::AreaValue(vec![vec![f(1.0)], vec![f(3.0)]]));
    }

    #[test]
    fn nothing_kept_gives_if_empty() {
        let array = Value::AreaValue(vec![vec![f(1.0)], vec![f(2.0)]]);
        let include = Value::AreaValue(vec![vec![Value::Bool(false)], vec![Value::Bool(false)]]);
        let result = filter_array(
            array,
            include,
            Value::String("none".into()),
            &ValueFormat::default(),
        )
        .unwrap();
        assert_eq!(result, Value::String("none".into()));
    }

    /// Excel's FILTER with nothing kept and no if_empty is #CALC!, and the message says why.
    #[test]
    fn nothing_kept_without_if_empty_is_calc() {
        use crate::excel_error::ExcelError;
        let area = Value::AreaValue(vec![vec![f(1.0)], vec![f(2.0)]]);
        let none_kept = Value::AreaValue(vec![vec![Value::Bool(false)], vec![Value::Bool(false)]]);
        let error = filter_array(
            area,
            none_kept.clone(),
            filter_without_if_empty(),
            &ValueFormat::default(),
        )
        .unwrap_err();
        assert_eq!(ExcelError::from_err(error.as_ref()), ExcelError::Calc);
        assert!(error.to_string().contains("no rows match"), "{error}");

        let list = Value::VecValue(vec![f(1.0), f(2.0)]);
        let mask = Value::VecValue(vec![Value::Bool(false), Value::Bool(false)]);
        let error = filter_array(
            list,
            mask,
            filter_without_if_empty(),
            &ValueFormat::default(),
        )
        .unwrap_err();
        assert_eq!(ExcelError::from_err(error.as_ref()), ExcelError::Calc);
    }

    /// Excel: an if_empty that is a blank cell is 0 (`=FILTER({1;2},{1;2}>5,C5)` with C5 empty).
    #[test]
    fn a_blank_if_empty_is_zero() {
        for blank in [
            Value::None,
            Value::OptionF64(None),
            Value::OptionString(None),
        ] {
            let area = Value::AreaValue(vec![vec![f(1.0)], vec![f(2.0)]]);
            let none_kept =
                Value::AreaValue(vec![vec![Value::Bool(false)], vec![Value::Bool(false)]]);
            assert_eq!(
                filter_array(area, none_kept, blank, &ValueFormat::default()).unwrap(),
                f(0.0)
            );
        }
    }

    /// An if_empty that is an error gives that error.
    #[test]
    fn an_error_if_empty_is_that_error() {
        use crate::excel_error::ExcelError;
        let area = Value::AreaValue(vec![vec![f(1.0)], vec![f(2.0)]]);
        let none_kept = Value::AreaValue(vec![vec![Value::Bool(false)], vec![Value::Bool(false)]]);
        let error = filter_array(
            area,
            none_kept,
            Value::Error(ExcelError::Na),
            &ValueFormat::default(),
        )
        .unwrap_err();
        assert_eq!(ExcelError::from_err(error.as_ref()), ExcelError::Na);
    }

    /// An empty-text if_empty is a result, not a missing one.
    #[test]
    fn an_empty_text_if_empty_is_returned() {
        let array = Value::AreaValue(vec![vec![f(1.0)], vec![f(2.0)]]);
        let include = Value::AreaValue(vec![vec![Value::Bool(false)], vec![Value::Bool(false)]]);
        let result = filter_array(
            array,
            include,
            Value::String(String::new()),
            &ValueFormat::default(),
        )
        .unwrap();
        assert_eq!(result, Value::String(String::new()));
    }
}

#[cfg(test)]
mod choose_argument_tests {
    use super::*;

    fn text(t: &str) -> Value {
        Value::String(t.to_string())
    }

    #[test]
    fn one_index_returns_the_argument_it_picks_as_it_is() {
        let vf = ValueFormat::default();
        // CHOOSE(2, K1, "12"): the literal, not a one-cell list (SUM of it is 12, as in Excel).
        assert_eq!(
            choose(
                Value::I32(2),
                vec![Value::VecValue(vec![text("12")]), text("12")],
                &vf
            )
            .unwrap(),
            text("12")
        );
        // CHOOSE(1, K1, 5) with K1 marked a reference: the reference, so SUM skips its text.
        assert_eq!(
            choose(
                Value::F64(1.0),
                vec![Value::VecValue(vec![text("12")]), Value::F64(5.0)],
                &vf
            )
            .unwrap(),
            Value::VecValue(vec![text("12")])
        );
        // CHOOSE(2, 1, A1:A2, "z"): the whole range.
        let range = Value::AreaValue(vec![vec![Value::F64(3.0)], vec![Value::F64(4.0)]]);
        assert_eq!(
            choose(
                Value::I32(2),
                vec![Value::F64(1.0), range.clone(), text("z")],
                &vf
            )
            .unwrap(),
            range
        );
        assert!(choose(Value::I32(4), vec![Value::F64(1.0)], &vf).is_err());
    }

    fn column(values: &[f64]) -> Value {
        Value::AreaValue(values.iter().map(|v| vec![Value::F64(*v)]).collect())
    }

    // Expected values are Excel's (Excel for Mac, November 2026).
    #[test]
    fn an_array_of_indices_spreads_the_arguments_side_by_side() {
        let vf = ValueFormat::default();
        let l = column(&[10.0, 20.0, 30.0]);
        let m = Value::AreaValue(vec![vec![text("a")], vec![text("b")], vec![text("c")]]);
        // CHOOSE({1,2}, M1:M3, L1:L3): a 3x2 table, M beside L.
        assert_eq!(
            choose(
                Value::VecValue(vec![Value::I32(1), Value::I32(2)]),
                vec![m.clone(), l.clone()],
                &vf
            )
            .unwrap(),
            Value::AreaValue(vec![
                vec![text("a"), Value::F64(10.0)],
                vec![text("b"), Value::F64(20.0)],
                vec![text("c"), Value::F64(30.0)],
            ])
        );
        // CHOOSE({1,2}, 10, 20) is {10,20}; CHOOSE({1,2,1}, L1, N1) is {10,1,10}.
        assert_eq!(
            choose(
                Value::VecValue(vec![Value::I32(1), Value::I32(2)]),
                vec![Value::F64(10.0), Value::F64(20.0)],
                &vf
            )
            .unwrap(),
            Value::VecValue(vec![Value::F64(10.0), Value::F64(20.0)])
        );
        // CHOOSE({1;2}, L1:L3, N1:N3): row 3 of the index is beyond it, so #N/A.
        let n = column(&[1.0, 2.0, 3.0]);
        let indices = Value::AreaValue(vec![vec![Value::I32(1)], vec![Value::I32(2)]]);
        assert_eq!(
            choose(indices, vec![l.clone(), n], &vf).unwrap(),
            Value::AreaValue(vec![
                vec![Value::F64(10.0)],
                vec![Value::F64(2.0)],
                vec![Value::Error(ExcelError::Na)]
            ])
        );
        // CHOOSE({1,2}, L1:L3, 5): the value fills its column. CHOOSE({1,3}, ...): #VALUE! there.
        assert_eq!(
            spread(
                &as_grid(
                    &choose(
                        Value::VecValue(vec![Value::I32(1), Value::I32(2)]),
                        vec![l.clone(), Value::F64(5.0)],
                        &vf
                    )
                    .unwrap()
                ),
                2,
                1
            ),
            Value::F64(5.0)
        );
        assert_eq!(
            spread(
                &as_grid(
                    &choose(
                        Value::VecValue(vec![Value::I32(1), Value::I32(3)]),
                        vec![l, m],
                        &vf
                    )
                    .unwrap()
                ),
                0,
                1
            ),
            Value::Error(ExcelError::Value)
        );
    }
}

#[cfg(test)]
mod lookup_2d_tests {
    use super::*;

    fn column(values: &[f64]) -> Value {
        Value::AreaValue(values.iter().map(|v| vec![Value::F64(*v)]).collect())
    }

    // Expected values are Excel's (Excel for Mac, November 2026).
    #[test]
    fn x_lookup_into_a_table_returns_the_row() {
        let vf = ValueFormat::default();
        let keys = Value::AreaValue(vec![
            vec![Value::String("a".into())],
            vec![Value::String("b".into())],
            vec![Value::String("c".into())],
        ]);
        let table = Value::AreaValue(vec![
            vec![Value::F64(10.0), Value::F64(1.0)],
            vec![Value::F64(20.0), Value::F64(2.0)],
            vec![Value::F64(30.0), Value::F64(3.0)],
        ]);
        let row = x_lookup_array(
            Value::String("c".into()),
            keys,
            table,
            Value::None,
            Value::None,
            Value::None,
            &vf,
        )
        .unwrap();
        assert_eq!(
            row,
            Value::AreaValue(vec![vec![Value::F64(30.0), Value::F64(3.0)]])
        );
        // A one-column return array is unchanged.
        let keys = column(&[1.0, 2.0]);
        assert_eq!(
            x_lookup_array(
                Value::F64(2.0),
                keys,
                column(&[5.0, 6.0]),
                Value::None,
                Value::None,
                Value::None,
                &vf
            )
            .unwrap(),
            Value::F64(6.0)
        );
    }

    #[test]
    fn match_finds_a_whole_number_in_a_column_of_numbers() {
        let vf = ValueFormat::default();
        assert_eq!(
            match_array(
                Value::I32(20),
                column(&[10.0, 20.0, 30.0]),
                Value::I32(0),
                &vf
            )
            .unwrap(),
            Value::I32(2)
        );
        assert_eq!(
            match_array(
                Value::F64(20.0),
                column(&[10.0, 20.0, 30.0]),
                Value::I32(0),
                &vf
            )
            .unwrap(),
            Value::I32(2)
        );
    }

    /// The results are Excel's.
    #[test]
    fn match_finds_wildcards_in_text() {
        let vf = ValueFormat::default();
        let text = |t: &str| Value::String(t.to_string());
        let position = |lookup: &str, cells: &[Value], match_type: i32| {
            match_array(
                text(lookup),
                Value::VecValue(cells.to_vec()),
                Value::I32(match_type),
                &vf,
            )
            .ok()
        };
        for (lookup, cells, expected) in [
            ("b*", vec!["abc", "Bcd", "bx"], Some(2)),
            ("?x", vec!["abc", "xx"], Some(2)),
            ("a~*", vec!["ab", "a*"], Some(2)),
            ("a~?", vec!["ab", "a?"], Some(2)),
            ("a~~b", vec!["a~b", "ab"], Some(1)),
            ("a~b", vec!["ab", "a~b"], Some(1)),
            ("a~b", vec!["a~b"], None),
            ("ab~", vec!["ab", "ab~"], Some(1)),
            ("a?", vec!["a", "ab"], Some(2)),
            ("b", vec!["b*", "b"], Some(2)),
            ("a.*", vec!["abc", "a.b"], Some(2)),
        ] {
            let cells: Vec<Value> = cells.into_iter().map(text).collect();
            assert_eq!(
                position(lookup, &cells, 0),
                expected.map(Value::I32),
                "{lookup}"
            );
        }
        // Only text has wildcards, and only an exact match uses them.
        let mixed = [Value::F64(1.0), Value::F64(12.0), text("12")];
        assert_eq!(position("1*", &mixed, 0), Some(Value::I32(3)));
        assert_eq!(
            position("*", &[Value::None, text("")], 0),
            Some(Value::I32(2))
        );
        let letters = [text("a"), text("b"), text("c")];
        assert_eq!(position("b*", &letters, 1), Some(Value::I32(2)));
    }

    #[test]
    fn index_with_a_zero_row_or_column_is_the_whole_column_or_row() {
        let vf = ValueFormat::default();
        let table = Value::AreaValue(vec![
            vec![Value::F64(10.0), Value::F64(1.0)],
            vec![Value::F64(20.0), Value::F64(2.0)],
        ]);
        assert_eq!(
            index_array(table.clone(), Value::I32(0), Value::I32(1), &vf).unwrap(),
            column(&[10.0, 20.0])
        );
        assert_eq!(
            index_array(table.clone(), Value::I32(2), Value::I32(0), &vf).unwrap(),
            Value::AreaValue(vec![vec![Value::F64(20.0), Value::F64(2.0)]])
        );
        assert_eq!(
            index_array(table.clone(), Value::I32(0), Value::I32(0), &vf).unwrap(),
            table
        );
        assert!(index_array(table, Value::I32(0), Value::I32(3), &vf).is_err());
    }
}

#[cfg(test)]
mod choose_tests {
    use super::*;

    #[test]
    fn choose_one_cell_index_is_its_value() {
        let f = ValueFormat::default();
        let args = vec![Value::String("a".into()), Value::String("b".into())];
        // =CHOOSE(A1, "a", "b") with A1 = 2 is "b" in Excel
        let r = choose(
            Value::AreaValue(vec![vec![Value::F64(2.0)]]),
            args.clone(),
            &f,
        )
        .unwrap();
        assert_eq!(r, Value::String("b".into()));
        // =CHOOSE(A1, "a", "b") with A1 = #N/A is #N/A in Excel
        let e = choose(
            Value::AreaValue(vec![vec![Value::Error(ExcelError::Na)]]),
            args,
            &f,
        )
        .unwrap_err();
        assert_eq!(ExcelError::from_err(e.as_ref()), ExcelError::Na);
    }
}

#[cfg(test)]
mod several_values_tests {
    use super::*;

    fn numbers(values: &[i32]) -> Value {
        Value::AreaValue(values.iter().map(|v| vec![Value::I32(*v)]).collect())
    }

    fn table() -> Value {
        // 3, 6, 9 beside 10, 20, 30
        Value::AreaValue(
            (1..4)
                .map(|n| vec![Value::I32(n * 3), Value::I32(n * 10)])
                .collect(),
        )
    }

    fn not_found(row: i32, first: i32) -> Value {
        Value::AreaValue(vec![
            vec![Value::I32(first)],
            vec![Value::I32(row)],
            vec![Value::Error(ExcelError::Na)],
        ])
    }

    #[test]
    fn each_value_looked_for_gives_a_result() {
        let f = ValueFormat::default();
        let exact = Value::Bool(false);
        let lookup = numbers(&[9, 6, 7]);
        // =VLOOKUP({9;6;7},A1:B3,2,FALSE)
        assert_eq!(
            v_lookup_array(lookup.clone(), table(), Value::I32(2), exact.clone(), &f).unwrap(),
            not_found(20, 30)
        );
        // =XLOOKUP({9;6;7},A1:A3,B1:B3), and with 0 for what is not found
        let (keys, results) = (numbers(&[3, 6, 9]), numbers(&[10, 20, 30]));
        let found = |default: Value| {
            x_lookup_array(
                lookup.clone(),
                keys.clone(),
                results.clone(),
                default,
                Value::None,
                Value::None,
                &f,
            )
            .unwrap()
        };
        assert_eq!(found(Value::None), not_found(20, 30));
        assert_eq!(found(Value::I32(0)), numbers(&[30, 20, 0]));
        // =LOOKUP({9;7},A1:A3,B1:B3)
        assert_eq!(
            lookup_array(numbers(&[9, 7]), keys, results, &f).unwrap(),
            numbers(&[30, 20])
        );
        // =HLOOKUP({6,3},A2:B3,2,FALSE): 6 is above 9, and 3 is not there
        let row = Value::VecValue(vec![Value::I32(6), Value::I32(3)]);
        let rows = Value::AreaValue(vec![
            vec![Value::I32(6), Value::I32(20)],
            vec![Value::I32(9), Value::I32(30)],
        ]);
        assert_eq!(
            h_lookup_array(row, rows, Value::I32(2), exact, &f).unwrap(),
            Value::VecValue(vec![Value::I32(9), Value::Error(ExcelError::Na)])
        );
    }

    #[test]
    fn several_columns_are_returned_for_one_value_and_the_first_for_several() {
        let f = ValueFormat::default();
        let columns = Value::VecValue(vec![Value::I32(1), Value::I32(2)]);
        let find = |value| {
            v_lookup_array(value, table(), columns.clone(), Value::Bool(false), &f).unwrap()
        };
        // =VLOOKUP(9,A1:B3,{1,2},FALSE)
        assert_eq!(
            find(Value::I32(9)),
            Value::VecValue(vec![Value::I32(9), Value::I32(30)])
        );
        // =VLOOKUP({9;6},A1:B3,{1,2},FALSE) is 9 and 6 in Excel
        assert_eq!(find(numbers(&[9, 6])), numbers(&[9, 6]));
    }
}
