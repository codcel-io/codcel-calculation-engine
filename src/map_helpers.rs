// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

//! Helper functions for MAP operations over Value arrays.
//!
//! These functions enable applying async transformations to arrays while preserving
//! their structure (1D VecValue or 2D AreaValue).

use crate::excel_error::ExcelError;
use crate::value::Value;
use std::error::Error;
use std::future::Future;

/// What a LAMBDA gives for one cell. An error is the result of that cell only, as in Excel:
/// =MAP({1,0},LAMBDA(x,1/x)) is 1 and #DIV/0!.
fn cell(result: Result<Value, Box<dyn Error + Send + Sync>>) -> Value {
    result.unwrap_or_else(|error| Value::Error(ExcelError::from_err(error.as_ref())))
}

/// Maps an async function over a Value, preserving structure (1D vs 2D).
///
/// - `VecValue` -> iterates elements, returns `VecValue`
/// - `AreaValue` -> iterates elements preserving row/col structure, returns `AreaValue`
/// - Single value -> applies function directly, returns single result
///
/// # Example
/// ```ignore
/// map_value(array, |elem| async move {
///     let lambda_param_x = elem;
///     Ok(map_lambda_xxx(input, lambda_param_x).await?)
/// }).await?
/// ```
pub async fn map_value<F, Fut>(value: Value, f: F) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(Value) -> Fut,
    Fut: Future<Output = Result<Value, Box<dyn Error + Send + Sync>>>,
{
    match value {
        Value::VecValue(vec) => {
            let mut results = Vec::with_capacity(vec.len());
            for elem in vec {
                results.push(cell(f(elem).await));
            }
            Ok(Value::VecValue(results))
        }
        Value::AreaValue(rows) => {
            let mut area_results = Vec::with_capacity(rows.len());
            for row in rows {
                let mut row_results = Vec::with_capacity(row.len());
                for elem in row {
                    row_results.push(cell(f(elem).await));
                }
                area_results.push(row_results);
            }
            Ok(Value::AreaValue(area_results))
        }
        single => f(single).await,
    }
}

/// Maps an async function over multiple arrays, zipping element-by-element.
///
/// Arrays are flattened to 1D for zipping (AreaValue becomes row-major order).
/// Returns the mapped results with the rows and columns of the first array.
///
/// # Example
/// ```ignore
/// map_values_zipped(vec![arr1, arr2], |elems| async move {
///     let lambda_param_a = elems[0].clone();
///     let lambda_param_b = elems[1].clone();
///     Ok(map_lambda_xxx(input, lambda_param_a, lambda_param_b).await?)
/// }).await?
/// ```
pub async fn map_values_zipped<F, Fut>(
    arrays: Vec<Value>,
    f: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(Vec<Value>) -> Fut,
    Fut: Future<Output = Result<Value, Box<dyn Error + Send + Sync>>>,
{
    // The result has the rows and columns of the first array.
    let columns = match arrays.first() {
        Some(Value::AreaValue(rows)) => rows.first().map(Vec::len),
        _ => None,
    };

    // Convert all arrays to Vec<Value> for zipping
    let vecs: Vec<Vec<Value>> = arrays
        .into_iter()
        .map(|arr| match arr {
            Value::VecValue(v) => v,
            Value::AreaValue(a) => a.into_iter().flatten().collect(),
            other => vec![other],
        })
        .collect();

    // Determine the length (use first array's length)
    let len = vecs.first().map(|v| v.len()).unwrap_or(0);
    let mut results = Vec::with_capacity(len);

    for idx in 0..len {
        let elements: Vec<Value> = vecs
            .iter()
            .map(|v| v.get(idx).cloned().unwrap_or(Value::None))
            .collect();
        results.push(cell(f(elements).await));
    }

    Ok(match columns {
        Some(columns) if columns > 0 => {
            Value::AreaValue(results.chunks(columns).map(<[Value]>::to_vec).collect())
        }
        _ => Value::VecValue(results),
    })
}

/// Reduces a Value array to a single value using an async accumulator function.
///
/// - `VecValue` -> folds elements sequentially
/// - `AreaValue` -> flattens to 1D (row-major order) then folds
/// - Single value -> applies function with single element
/// - Empty array -> returns initial value
///
/// # Example
/// ```ignore
/// reduce_value(
///     initial,
///     array,
///     |acc, elem| async move {
///         let lambda_param_accumulator = acc;
///         let lambda_param_value = elem;
///         Ok(reduce_lambda_xxx(input, lambda_param_accumulator, lambda_param_value).await?)
///     },
/// ).await?
/// ```
pub async fn reduce_value<F, Fut>(
    initial: Value,
    array: Value,
    f: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(Value, Value) -> Fut,
    Fut: Future<Output = Result<Value, Box<dyn Error + Send + Sync>>>,
{
    // Convert array to Vec<Value> for iteration
    let elements: Vec<Value> = match array {
        Value::VecValue(vec) => vec,
        Value::AreaValue(rows) => rows.into_iter().flatten().collect(),
        Value::None => return Ok(initial), // Empty array returns initial
        single => vec![single],            // Single value treated as one-element array
    };

    // Handle empty array case - return initial value
    if elements.is_empty() {
        return Ok(initial);
    }

    // Fold the elements, threading the accumulator through each iteration
    let mut elements = elements.into_iter();
    // Without an initial value the first element is it: =REDUCE(,{5,2,3},LAMBDA(a,b,a-b)) is 0.
    let mut accumulator = match initial {
        Value::None => elements.next().unwrap_or(Value::None),
        initial => initial,
    };
    for elem in elements {
        accumulator = cell(f(accumulator, elem).await);
    }

    Ok(accumulator)
}

/// Scans a Value array and returns all intermediate accumulator values.
///
/// Unlike `reduce_value` which returns only the final accumulator,
/// `scan_value` returns an array of ALL intermediate accumulator values
/// after applying the lambda to each element.
///
/// Preserves structure (like `map_value`):
/// - `VecValue` -> iterates elements, returns `VecValue` of intermediate results
/// - `AreaValue` -> iterates elements preserving row/col structure, returns `AreaValue`
/// - Single value -> applies function once, returns single result wrapped in `VecValue`
/// - Empty array -> returns empty array (preserving type)
///
/// # Example
/// ```ignore
/// // =SCAN(0, {1,2,3,4}, LAMBDA(a,b, a+b)) returns {1, 3, 6, 10}
/// scan_value(
///     Value::from(0),
///     Value::VecValue(vec![Value::from(1), Value::from(2), Value::from(3), Value::from(4)]),
///     |acc, elem| async move {
///         let lambda_param_a = acc;
///         let lambda_param_b = elem;
///         Ok(scan_lambda_xxx(input, lambda_param_a, lambda_param_b).await?)
///     },
/// ).await?
/// // Result: VecValue([1, 3, 6, 10])
/// ```
pub async fn scan_value<F, Fut>(
    initial: Value,
    array: Value,
    f: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(Value, Value) -> Fut,
    Fut: Future<Output = Result<Value, Box<dyn Error + Send + Sync>>>,
{
    match array {
        Value::VecValue(vec) => {
            if vec.is_empty() {
                return Ok(Value::VecValue(vec![]));
            }
            let mut results = Vec::with_capacity(vec.len());
            let mut accumulator = initial;
            for elem in vec {
                accumulator = match accumulator {
                    // Without an initial value the first element is it.
                    Value::None if results.is_empty() => elem,
                    accumulator => cell(f(accumulator, elem).await),
                };
                results.push(accumulator.clone());
            }
            Ok(Value::VecValue(results))
        }
        Value::AreaValue(rows) => {
            if rows.is_empty() {
                return Ok(Value::AreaValue(vec![]));
            }
            let mut area_results = Vec::with_capacity(rows.len());
            let mut accumulator = initial;
            for row in rows {
                let mut row_results = Vec::with_capacity(row.len());
                for elem in row {
                    accumulator = match accumulator {
                        Value::None if area_results.is_empty() && row_results.is_empty() => elem,
                        accumulator => cell(f(accumulator, elem).await),
                    };
                    row_results.push(accumulator.clone());
                }
                area_results.push(row_results);
            }
            Ok(Value::AreaValue(area_results))
        }
        Value::None => Ok(Value::VecValue(vec![])),
        single => {
            // Single value treated as one-element array
            let accumulator = match initial {
                Value::None => single,
                initial => cell(f(initial, single).await),
            };
            Ok(Value::VecValue(vec![accumulator]))
        }
    }
}

/// Creates a 2D array by applying an async function at each row/column position.
///
/// MAKEARRAY(rows, cols, LAMBDA(r, c, expr)) creates a `rows x cols` array where
/// each cell value is computed by calling the lambda with 1-based row and column indices.
///
/// # Arguments
/// - `rows` - A Value that evaluates to the number of rows (will be converted to integer)
/// - `cols` - A Value that evaluates to the number of columns (will be converted to integer)
/// - `f` - An async function that takes (row_index, col_index) as 1-based Values and returns the cell value
///
/// # Returns
/// - `Value::AreaValue` containing the computed 2D array
/// - Empty array if rows or cols <= 0
///
/// # Example
/// ```ignore
/// // =MAKEARRAY(3, 2, LAMBDA(r, c, r*c)) returns {{1, 2}, {2, 4}, {3, 6}}
/// makearray_value(
///     Value::from(3),  // 3 rows
///     Value::from(2),  // 2 cols
///     |row, col| async move {
///         let lambda_param_r = row;
///         let lambda_param_c = col;
///         Ok(makearray_lambda_xxx(input, lambda_param_r, lambda_param_c).await?)
///     },
/// ).await?
/// // Result: AreaValue([[1, 2], [2, 4], [3, 6]])
/// ```
pub async fn makearray_value<F, Fut>(
    rows: Value,
    cols: Value,
    f: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(Value, Value) -> Fut,
    Fut: Future<Output = Result<Value, Box<dyn Error + Send + Sync>>>,
{
    // Convert rows and cols to integers
    let num_rows = match &rows {
        Value::F64(v) => *v as usize,
        Value::I32(v) => *v as usize,
        _ => {
            // Try to extract from single-element arrays or other Value types
            match rows.clone() {
                Value::VecValue(vec) if vec.len() == 1 => match &vec[0] {
                    Value::F64(v) => *v as usize,
                    Value::I32(v) => *v as usize,
                    _ => return Ok(Value::AreaValue(vec![])),
                },
                Value::AreaValue(area) if area.len() == 1 && area[0].len() == 1 => {
                    match &area[0][0] {
                        Value::F64(v) => *v as usize,
                        Value::I32(v) => *v as usize,
                        _ => return Ok(Value::AreaValue(vec![])),
                    }
                }
                _ => return Ok(Value::AreaValue(vec![])),
            }
        }
    };

    let num_cols = match &cols {
        Value::F64(v) => *v as usize,
        Value::I32(v) => *v as usize,
        _ => {
            // Try to extract from single-element arrays or other Value types
            match cols.clone() {
                Value::VecValue(vec) if vec.len() == 1 => match &vec[0] {
                    Value::F64(v) => *v as usize,
                    Value::I32(v) => *v as usize,
                    _ => return Ok(Value::AreaValue(vec![])),
                },
                Value::AreaValue(area) if area.len() == 1 && area[0].len() == 1 => {
                    match &area[0][0] {
                        Value::F64(v) => *v as usize,
                        Value::I32(v) => *v as usize,
                        _ => return Ok(Value::AreaValue(vec![])),
                    }
                }
                _ => return Ok(Value::AreaValue(vec![])),
            }
        }
    };

    // Handle edge cases - zero dimensions result in empty array
    if num_rows == 0 || num_cols == 0 {
        return Ok(Value::AreaValue(vec![]));
    }

    // Build the 2D array with 1-based indices passed to lambda
    let mut area_results = Vec::with_capacity(num_rows);
    for row in 1..=num_rows {
        let mut row_results = Vec::with_capacity(num_cols);
        for col in 1..=num_cols {
            // Convert row and col to Value (1-based indices as f64)
            let row_value = Value::F64(row as f64);
            let col_value = Value::F64(col as f64);
            row_results.push(cell(f(row_value, col_value).await));
        }
        area_results.push(row_results);
    }

    Ok(Value::AreaValue(area_results))
}

/// Applies an async function to each row of a 2D array and returns a column vector.
///
/// BYROW(array, LAMBDA(row, expr)) applies a lambda to each row of the input array,
/// where each row is passed as a 1D VecValue, and returns a column vector (VecValue)
/// of the results.
///
/// - `AreaValue` -> iterates rows, passes each as an `AreaValue`, returns an `AreaValue` of n rows
/// - `VecValue` -> treated as single row, returns `VecValue` with 1 element
/// - Single value -> treated as 1x1 array, returns `VecValue` with 1 element
///
/// # Example
/// ```ignore
/// // =BYROW({1,2,3;4,5,6;7,8,9}, LAMBDA(row, SUM(row))) returns {6, 15, 24} (column vector)
/// byrow_value(
///     Value::AreaValue(vec![
///         vec![Value::from(1), Value::from(2), Value::from(3)],
///         vec![Value::from(4), Value::from(5), Value::from(6)],
///         vec![Value::from(7), Value::from(8), Value::from(9)],
///     ]),
///     |row| async move {
///         let lambda_param_row = row;
///         Ok(byrow_lambda_xxx(input, lambda_param_row).await?)
///     },
/// ).await?
/// // Result: AreaValue([[6], [15], [24]])
/// ```
pub async fn byrow_value<F, Fut>(array: Value, f: F) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(Value) -> Fut,
    Fut: Future<Output = Result<Value, Box<dyn Error + Send + Sync>>>,
{
    match array {
        Value::AreaValue(rows) => {
            if rows.is_empty() {
                return Ok(Value::VecValue(vec![]));
            }
            let mut results = Vec::with_capacity(rows.len());
            for row in rows {
                // Beside a range, a VecValue is read as a column.
                results.push(vec![cell(f(Value::AreaValue(vec![row])).await)]);
            }
            // A column: a VecValue is read as one row by functions such as TAKE.
            Ok(Value::AreaValue(results))
        }
        Value::VecValue(vec) => {
            // Treat a 1D array as a single row
            // The lambda receives the entire VecValue as its row argument
            if vec.is_empty() {
                return Ok(Value::VecValue(vec![]));
            }
            let row_as_vec = Value::VecValue(vec);
            let result = cell(f(row_as_vec).await);
            // Return as a column vector with 1 element
            Ok(Value::VecValue(vec![result]))
        }
        Value::None => Ok(Value::VecValue(vec![])),
        single => {
            // Single value treated as 1x1 array
            // Create a VecValue containing just this single value
            let row_as_vec = Value::VecValue(vec![single]);
            let result = cell(f(row_as_vec).await);
            Ok(Value::VecValue(vec![result]))
        }
    }
}

/// Applies an async function to each column of a 2D array and returns a row vector.
///
/// BYCOL(array, LAMBDA(col, expr)) applies a lambda to each column of the input array,
/// where each column is passed with its rows, and returns a row vector
/// of the results.
///
/// - `AreaValue` -> iterates columns, passes each column as an `AreaValue`, returns an `AreaValue` of one row
/// - `VecValue` -> treated as single column, returns `VecValue` with 1 element
/// - Single value -> treated as 1x1 array, returns `VecValue` with 1 element
///
/// # Example
/// ```ignore
/// // =BYCOL({1,2,3;4,5,6;7,8,9}, LAMBDA(col, SUM(col))) returns {12, 15, 18} (row vector)
/// bycol_value(
///     Value::AreaValue(vec![
///         vec![Value::from(1), Value::from(2), Value::from(3)],
///         vec![Value::from(4), Value::from(5), Value::from(6)],
///         vec![Value::from(7), Value::from(8), Value::from(9)],
///     ]),
///     |col| async move {
///         let lambda_param_col = col;
///         Ok(bycol_lambda_xxx(input, lambda_param_col).await?)
///     },
/// ).await?
/// // Result: AreaValue([[12, 15, 18]])
/// ```
pub async fn bycol_value<F, Fut>(array: Value, f: F) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(Value) -> Fut,
    Fut: Future<Output = Result<Value, Box<dyn Error + Send + Sync>>>,
{
    match array {
        Value::AreaValue(rows) => {
            if rows.is_empty() {
                return Ok(Value::VecValue(vec![]));
            }
            // Determine the number of columns from the first row
            let num_cols = rows.first().map(|r| r.len()).unwrap_or(0);
            if num_cols == 0 {
                return Ok(Value::VecValue(vec![]));
            }

            let mut results = Vec::with_capacity(num_cols);

            // Iterate over each column index
            for col_idx in 0..num_cols {
                // Extract all values from this column across all rows
                let column_values: Vec<Vec<Value>> = rows
                    .iter()
                    .filter_map(|row| row.get(col_idx).map(|cell| vec![cell.clone()]))
                    .collect();

                results.push(cell(f(Value::AreaValue(column_values)).await));
            }

            // A row: beside a range, a VecValue is read as a column.
            Ok(Value::AreaValue(vec![results]))
        }
        Value::VecValue(vec) => {
            // Treat a 1D array as a single column
            // The lambda receives the entire VecValue as its column argument
            if vec.is_empty() {
                return Ok(Value::VecValue(vec![]));
            }
            let col_as_vec = Value::VecValue(vec);
            let result = cell(f(col_as_vec).await);
            // Return as a row vector with 1 element
            Ok(Value::VecValue(vec![result]))
        }
        Value::None => Ok(Value::VecValue(vec![])),
        single => {
            // Single value treated as 1x1 array
            // Create a VecValue containing just this single value
            let col_as_vec = Value::VecValue(vec![single]);
            let result = cell(f(col_as_vec).await);
            Ok(Value::VecValue(vec![result]))
        }
    }
}

/// Applies GROUPBY: groups rows by key columns and aggregates values using a lambda.
///
/// Groups `row_fields` rows, collects corresponding `values` rows per group,
/// calls `f` on each group's values (as an AreaValue), and assembles the result
/// with optional headers, grand totals, and sorting.
///
/// # Parameters
/// - `row_fields`: The grouping key columns (Value::AreaValue or VecValue)
/// - `values`: The value columns to aggregate (Value::AreaValue or VecValue)
/// - `f`: Async aggregation lambda — receives AreaValue of group values, returns aggregated Value
/// - `field_headers`: 0=no headers, 1=first row is header, 2=generate, 3=header+generate
/// - `total_depth`: 0=none, 1=grand totals, 2=grand+subtotals, -1=only grand, -2=only subtotals
/// - `sort_order`: the column of the result to sort by, from 1, negative for descending, or several
/// - `filter_array`: Boolean array to filter rows before grouping
///
/// # Example
/// ```ignore
/// // =GROUPBY(A1:A5, B1:B5, SUM)
/// groupby_value(
///     row_fields_value,
///     values_value,
///     |vals| async move {
///         let lambda_param_v = vals;
///         Ok(groupby_lambda_xxx(input, lambda_param_v).await?)
///     },
///     Value::None,  // field_headers
///     Value::None,  // total_depth
///     Value::None,  // sort_order
///     Value::None,  // filter_array
/// ).await?
/// ```
pub async fn groupby_value<F, Fut>(
    row_fields: Value,
    values: Value,
    f: F,
    field_headers: Value,
    total_depth: Value,
    sort_order: Value,
    filter_array: Value,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(Value) -> Fut,
    Fut: Future<Output = Result<Value, Box<dyn Error + Send + Sync>>>,
{
    use crate::lookup_and_reference::codcel_groupby::{
        codcel_groupby, compare_keys, compare_values,
    };

    // Convert inputs to 2D arrays
    let rf_area = value_to_area(row_fields)?;
    let v_area = value_to_area(values)?;

    // Convert optional parameters
    let field_headers_opt = value_to_option_i32(&field_headers);
    let total_depth_opt = value_to_option_i32(&total_depth);
    let sort_order = match sort_order {
        Value::None => Vec::new(),
        orders => value_to_area(orders)?
            .concat()
            .iter()
            .map(|order| value_to_option_i32(order).unwrap_or(0))
            .collect(),
    };
    let filter_opt = value_to_bool_vec(&filter_array);

    // Perform core grouping
    let group_data = codcel_groupby(
        rf_area,
        v_area,
        field_headers_opt,
        total_depth_opt,
        &sort_order,
        filter_opt,
    )?;

    let total_depth_val = group_data.total_depth.unwrap_or(1);
    let num_value_cols = group_data.num_value_cols;
    let num_key_cols = if group_data.groups.is_empty() {
        0
    } else {
        group_data.groups[0].key.len()
    };

    // Each group's row: its key, then the function over each value column (Excel aggregates
    // the value columns separately: SUM over two columns gives two sums).
    let mut group_rows: Vec<(Vec<Value>, Vec<Value>)> = Vec::with_capacity(group_data.groups.len());
    for group in &group_data.groups {
        let mut row = group.key.clone();
        aggregate_columns(&f, &group.values, num_value_cols, &mut row).await?;
        group_rows.push((group.key.clone(), row));
    }

    // Sorting by a column of values needs the aggregates, on each level of the keys: the groups of the
    // first column are in the order of their totals, and those of the next column within each.
    if sort_order
        .iter()
        .any(|order| order.unsigned_abs() as usize > num_key_cols)
    {
        // The totals of the groups above the last level, by level and the first columns of the key.
        let mut totals: Vec<Vec<(Vec<Value>, Vec<Value>)>> = Vec::new();
        for level in 1..num_key_cols {
            let mut of_level: Vec<(Vec<Value>, Vec<Vec<Value>>)> = Vec::new();
            for group in &group_data.groups {
                let key = &group.key[..level];
                match of_level.last_mut() {
                    Some((last, values)) if last == key => values.extend(group.values.clone()),
                    _ => of_level.push((key.to_vec(), group.values.clone())),
                }
            }
            let mut of_keys = Vec::with_capacity(of_level.len());
            for (key, values) in of_level {
                let mut row = Vec::new();
                aggregate_columns(&f, &values, num_value_cols, &mut row).await?;
                of_keys.push((key, row));
            }
            totals.push(of_keys);
        }
        let total = |row: &(Vec<Value>, Vec<Value>), level: usize, column: usize| {
            let (key, cells) = row;
            if level == num_key_cols {
                return cells.get(column).cloned();
            }
            let of_keys = totals[level - 1].iter().find(|(of, _)| *of == key[..level]);
            of_keys.and_then(|(_, cells)| cells.get(column - num_key_cols).cloned())
        };
        group_rows.sort_by(|a, b| {
            for level in 1..=num_key_cols {
                if a.0[..level] == b.0[..level] {
                    continue;
                }
                for order in &sort_order {
                    let column = order.unsigned_abs() as usize - 1;
                    let cmp = if column + 1 == level {
                        compare_values(&a.0[column], &b.0[column])
                    } else if column >= num_key_cols {
                        let value = |row| total(row, level, column).unwrap_or(Value::None);
                        compare_values(&value(a), &value(b))
                    } else {
                        continue;
                    };
                    if cmp != std::cmp::Ordering::Equal {
                        return if *order < 0 { cmp.reverse() } else { cmp };
                    }
                }
                return compare_keys(&a.0, &b.0, &[]);
            }
            std::cmp::Ordering::Equal
        });
    }

    // A total row: its label in the first key column, then `key_cells`, then the aggregates.
    async fn total_row<F, Fut>(
        f: &F,
        label: Value,
        key_cells: Vec<Value>,
        values: &[Vec<Value>],
        num_value_cols: usize,
    ) -> Result<Vec<Value>, Box<dyn Error + Send + Sync>>
    where
        F: Fn(Value) -> Fut,
        Fut: Future<Output = Result<Value, Box<dyn Error + Send + Sync>>>,
    {
        let mut row = vec![label];
        row.extend(key_cells);
        aggregate_columns(f, values, num_value_cols, &mut row).await?;
        Ok(row)
    }

    let grand = total_depth_val != 0 && !group_data.all_values.is_empty();
    // Subtotals by the first key column need a second key column to subtotal over.
    let subtotals = total_depth_val.abs() >= 2 && num_key_cols > 1;
    let at_top = total_depth_val < 0;
    // Excel leaves the other labels of a total as empty text, not blank.
    let blanks = |n: usize| vec![Value::String(String::new()); n];

    let grand_row = if grand {
        let label = if total_depth_val.abs() >= 2 {
            "Grand Total"
        } else {
            "Total"
        };
        Some(
            total_row(
                &f,
                Value::String(label.to_string()),
                blanks(num_key_cols.saturating_sub(1)),
                &group_data.all_values,
                num_value_cols,
            )
            .await?,
        )
    } else {
        None
    };

    let mut result_rows: Vec<Vec<Value>> = Vec::new();
    if let Some(headers) = &group_data.headers {
        result_rows.push(headers.clone());
    }
    if at_top {
        if let Some(row) = &grand_row {
            result_rows.push(row.clone());
        }
    }
    if subtotals {
        // The top-level keys in the order their first group appears.
        let mut top_keys: Vec<Value> = Vec::new();
        for (key, _) in &group_rows {
            if !top_keys.contains(&key[0]) {
                top_keys.push(key[0].clone());
            }
        }
        for top in top_keys {
            let members: Vec<&Vec<Value>> = group_rows
                .iter()
                .filter(|(key, _)| key[0] == top)
                .map(|(_, row)| row)
                .collect();
            let values: Vec<Vec<Value>> = group_data
                .groups
                .iter()
                .filter(|group| group.key[0] == top)
                .flat_map(|group| group.values.iter().cloned())
                .collect();
            let subtotal = total_row(
                &f,
                top.clone(),
                blanks(num_key_cols - 1),
                &values,
                num_value_cols,
            )
            .await?;
            if at_top {
                result_rows.push(subtotal);
                result_rows.extend(members.into_iter().cloned());
            } else {
                result_rows.extend(members.into_iter().cloned());
                result_rows.push(subtotal);
            }
        }
    } else {
        result_rows.extend(group_rows.into_iter().map(|(_, row)| row));
    }
    if !at_top {
        if let Some(row) = grand_row {
            result_rows.push(row);
        }
    }

    if result_rows.is_empty() {
        Ok(Value::AreaValue(vec![vec![Value::None]]))
    } else {
        Ok(Value::AreaValue(result_rows))
    }
}

/// Appends the function over each value column of `values` (rows) to `row`. A single value
/// column is passed as it is; with several, each column is passed on its own, as in Excel.
async fn aggregate_columns<F, Fut>(
    f: &F,
    values: &[Vec<Value>],
    num_value_cols: usize,
    row: &mut Vec<Value>,
) -> Result<(), Box<dyn Error + Send + Sync>>
where
    F: Fn(Value) -> Fut,
    Fut: Future<Output = Result<Value, Box<dyn Error + Send + Sync>>>,
{
    if num_value_cols <= 1 {
        let result = cell(f(Value::AreaValue(values.to_vec())).await);
        append_agg_result(row, &result, num_value_cols);
        return Ok(());
    }
    for column in 0..num_value_cols {
        let column_values: Vec<Vec<Value>> = values
            .iter()
            .map(|r| vec![r.get(column).cloned().unwrap_or(Value::None)])
            .collect();
        let result = cell(f(Value::AreaValue(column_values)).await);
        append_agg_result(row, &result, 1);
    }
    Ok(())
}

/// Convert a Value to a 2D array (Vec<Vec<Value>>).
fn value_to_area(v: Value) -> Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> {
    match v {
        Value::AreaValue(area) => Ok(area),
        Value::VecValue(vec) => {
            // Treat 1D as a single-column 2D array
            Ok(vec.into_iter().map(|v| vec![v]).collect())
        }
        Value::None => Err("GROUPBY: expected an array, got empty value".into()),
        single => {
            // Single value = 1x1 array
            Ok(vec![vec![single]])
        }
    }
}

/// Extract an optional i32 from a Value.
fn value_to_option_i32(v: &Value) -> Option<i32> {
    match v {
        Value::I32(n) => Some(*n),
        Value::F64(n) => Some(*n as i32),
        Value::None => None,
        _ => None,
    }
}

/// Extract a boolean vector from a Value (for filter_array).
fn value_to_bool_vec(v: &Value) -> Option<Vec<bool>> {
    match v {
        Value::VecValue(vec) => Some(
            vec.iter()
                .map(|v| match v {
                    Value::Bool(b) => *b,
                    Value::I32(n) => *n != 0,
                    Value::F64(n) => *n != 0.0,
                    _ => true,
                })
                .collect(),
        ),
        Value::AreaValue(area) => {
            // Flatten 2D to 1D (take first column)
            Some(
                area.iter()
                    .map(|row| {
                        if let Some(v) = row.first() {
                            match v {
                                Value::Bool(b) => *b,
                                Value::I32(n) => *n != 0,
                                Value::F64(n) => *n != 0.0,
                                _ => true,
                            }
                        } else {
                            true
                        }
                    })
                    .collect(),
            )
        }
        Value::None => None,
        _ => None,
    }
}

/// Append aggregation result(s) to a row.
/// The lambda may return a single value or a VecValue/AreaValue with multiple columns.
fn append_agg_result(row: &mut Vec<Value>, agg_result: &Value, num_value_cols: usize) {
    match agg_result {
        Value::VecValue(vec) => {
            for v in vec {
                row.push(v.clone());
            }
        }
        Value::AreaValue(area) => {
            // If the lambda returns a single-row area, use those values
            if let Some(first_row) = area.first() {
                for v in first_row {
                    row.push(v.clone());
                }
            } else {
                for _ in 0..num_value_cols {
                    row.push(Value::None);
                }
            }
        }
        single => {
            // Single aggregation result
            row.push(single.clone());
        }
    }
}

// Tests are performed in the generated calculation projects
