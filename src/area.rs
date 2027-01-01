// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::excel_error::{err_to_box, ExcelError};
use crate::value::Value;
use crate::value_format::ValueFormat;
use chrono::{DateTime, Utc};
use std::error::Error;

/// The result of a calculation with single values.
type Calculated<T> = Result<T, Box<dyn Error + Send + Sync>>;

/// A list or area value (the kinds [`map_cells`] applies a function to cell by cell).
pub(crate) fn is_array(value: &Value) -> bool {
    matches!(
        value,
        Value::VecValue(_)
            | Value::OptionVecValue(Some(_))
            | Value::AreaValue(_)
            | Value::OptionAreaValue(Some(_))
    )
}

/// A list or area of more than one cell, which gives a result for each where a function takes one
/// value (`=LARGE(A1:A9,{1,2,3})`). One cell is its value.
pub(crate) fn is_several(value: &Value) -> bool {
    match value {
        Value::VecValue(cells) | Value::OptionVecValue(Some(cells)) => cells.len() > 1,
        Value::AreaValue(rows) | Value::OptionAreaValue(Some(rows)) => {
            rows.iter().map(Vec::len).sum::<usize>() > 1
        }
        _ => false,
    }
}

/// Refuses an array in which a cell is no number, as Excel's matrix and regression functions do: a
/// blank cell, a text or a logical value is `#VALUE!`. An error in a cell is the result.
pub(crate) fn numbers_only(value: &Value) -> Result<(), Box<dyn Error + Send + Sync>> {
    match value {
        Value::VecValue(cells) | Value::OptionVecValue(Some(cells)) => {
            cells.iter().try_for_each(numbers_only)
        }
        Value::AreaValue(rows) | Value::OptionAreaValue(Some(rows)) => {
            rows.iter().flatten().try_for_each(numbers_only)
        }
        Value::Error(error) => Err(err_to_box(*error)),
        Value::F64(_)
        | Value::I32(_)
        | Value::OptionF64(Some(_))
        | Value::OptionI32(Some(_))
        | Value::ChronoDateTime(_)
        | Value::OptionChronoDateTime(Some(_))
        | Value::Time(_)
        | Value::OptionTime(Some(_)) => Ok(()),
        _ => Err(err_to_box(ExcelError::Value)),
    }
}

/// [`map_cells`] with the arguments by name: `map_args([number, digits], |[number, digits]| ...)`.
pub(crate) fn map_args<const N: usize, F>(
    args: [Value; N],
    op: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn([Value; N]) -> Result<Value, Box<dyn Error + Send + Sync>>,
{
    if !args.iter().any(is_array) {
        return op(args);
    }
    map_cells(args.into(), |cells| {
        op(cells
            .try_into()
            .map_err(|_| "a function was given another number of arguments")?)
    })
}

/// A list as an area of one row, which is how the `process_area_…` functions read one.
pub(crate) fn as_row(value: Value) -> Value {
    match value {
        Value::VecValue(cells) | Value::OptionVecValue(Some(cells)) => {
            Value::AreaValue(vec![cells])
        }
        value => value,
    }
}

/// The value of a function's result for one cell, which may be an area of one cell.
///
/// The `process_area_…` functions call themselves with [`map_args`] when an argument is an array, so
/// each cell has its own result or error, as in Excel (`=LEFT({"ab","c"},{1,-1})` is `a` and
/// `#VALUE!`), then read the one value of each cell with this.
fn cell_of(result: Value) -> Result<Value, Box<dyn Error + Send + Sync>> {
    match result {
        Value::AreaValue(mut rows) if rows.len() == 1 && rows[0].len() == 1 => {
            Ok(rows.remove(0).remove(0))
        }
        other => Ok(other),
    }
}

/// Applies a function written for single values to each cell of its list and area arguments,
/// as Excel does when such a function is given a range (`=ROUND(A1:A3, 2)`).
///
/// With no list or area argument, `op` is called once with the arguments unchanged, so a
/// single-value call behaves exactly as before. Otherwise the result has the largest number of
/// rows and columns among the arguments. An argument with a single row or column is repeated
/// across the other direction, a single value is repeated everywhere, and a position past the end
/// of a smaller argument is `#N/A`. A cell whose argument is an error gives that error, and a
/// cell `op` fails on gives its Excel error (`#VALUE!` when the message names none), without
/// failing the other cells. When every list or area argument is a list the result is a list,
/// otherwise an area (a list counting as a column).
pub(crate) fn map_cells<F>(args: Vec<Value>, op: F) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(Vec<Value>) -> Result<Value, Box<dyn Error + Send + Sync>>,
{
    if !args.iter().any(is_array) {
        return op(args);
    }
    map_cells_and_errors(args, |values| {
        match values.iter().find(|value| matches!(value, Value::Error(_))) {
            Some(error) => Ok(error.clone()),
            None => op(values),
        }
    })
}

/// [`map_cells`] for a function that takes an error as a value, as a criterion does: `op` is called
/// for each cell, with the `#N/A` of a position past the end of a smaller argument too.
pub(crate) fn map_cells_and_errors<F>(
    args: Vec<Value>,
    op: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(Vec<Value>) -> Result<Value, Box<dyn Error + Send + Sync>>,
{
    use crate::excel_error::ExcelError;

    enum Arg {
        Single(Value),
        List(Vec<Value>),
        Area(Vec<Vec<Value>>),
    }
    let mut any_array = false;
    let mut all_lists = true;
    let args: Vec<Arg> = args
        .into_iter()
        .map(|value| match value {
            Value::VecValue(values) | Value::OptionVecValue(Some(values)) => {
                any_array = true;
                Arg::List(values)
            }
            Value::AreaValue(rows) | Value::OptionAreaValue(Some(rows)) => {
                any_array = true;
                all_lists = false;
                Arg::Area(rows)
            }
            other => Arg::Single(other),
        })
        .collect();
    if !any_array {
        return op(args
            .into_iter()
            .map(|arg| match arg {
                Arg::Single(value) => value,
                _ => unreachable!(),
            })
            .collect());
    }

    // A list is a row when every array argument is a list, else a column.
    let size = |arg: &Arg| -> (usize, usize) {
        match arg {
            Arg::Single(_) => (1, 1),
            Arg::List(values) if all_lists => (1, values.len()),
            Arg::List(values) => (values.len(), 1),
            Arg::Area(rows) => (rows.len(), rows.first().map_or(0, |row| row.len())),
        }
    };
    let rows = args.iter().map(|arg| size(arg).0).max().unwrap_or(0);
    let columns = args.iter().map(|arg| size(arg).1).max().unwrap_or(0);
    let at = |arg: &Arg, row: usize, column: usize| -> Value {
        let (arg_rows, arg_columns) = size(arg);
        let r = if arg_rows == 1 { 0 } else { row };
        let c = if arg_columns == 1 { 0 } else { column };
        let cell = match arg {
            Arg::Single(value) => Some(value),
            Arg::List(values) if all_lists => values.get(c),
            Arg::List(values) => values.get(r),
            Arg::Area(grid) => grid.get(r).and_then(|cells| cells.get(c)),
        };
        cell.cloned().unwrap_or(Value::Error(ExcelError::Na))
    };
    let cell = |row: usize, column: usize| -> Value {
        let values = args.iter().map(|arg| at(arg, row, column)).collect();
        op(values).unwrap_or_else(|e| Value::Error(ExcelError::from_err(e.as_ref())))
    };
    if all_lists {
        Ok(Value::VecValue((0..columns).map(|c| cell(0, c)).collect()))
    } else {
        Ok(Value::AreaValue(
            (0..rows)
                .map(|r| (0..columns).map(|c| cell(r, c)).collect())
                .collect(),
        ))
    }
}

#[allow(clippy::type_complexity)]
#[allow(clippy::too_many_arguments)]
fn process_area<T, U, F>(
    inputs: Vec<Value>,
    value_format: &ValueFormat,
    function_name: &str,
    converter: fn(&Value, &ValueFormat) -> Result<Vec<Vec<T>>, Box<dyn Error + Send + Sync>>,
    operation: F,
    result_mapper: fn(U) -> Value,
    default: T,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    T: Clone,
    U: 'static,
    F: Fn(Vec<T>) -> Result<U, Box<dyn Error + Send + Sync>>,
{
    // Given a range, each cell gets its own result or error, as in Excel
    // (`=GAUSS(A1:A3)` with text in A2 is #VALUE! only in the second cell).
    if inputs.iter().any(is_array) {
        return map_cells(inputs, |args| {
            let values = args
                .iter()
                .map(|arg| {
                    converter(arg, value_format)
                        .map(|area| {
                            area.into_iter()
                                .flatten()
                                .next()
                                .unwrap_or_else(|| default.clone())
                        })
                        .map_err(|e| -> Box<dyn Error + Send + Sync> {
                            format!("{function_name}: {e}").into()
                        })
                })
                .collect::<Result<Vec<T>, _>>()?;
            operation(values)
                .map(result_mapper)
                .map_err(|e| format!("{function_name}: {e}").into())
        });
    }

    // Convert all inputs to areas of T
    let areas: Vec<Vec<Vec<T>>> = inputs
        .iter()
        .map(|input| converter(input, value_format))
        .collect::<Result<_, _>>()?;

    // Determine the maximum dimensions
    let max_rows = areas.iter().map(|area| area.len()).max().unwrap_or(0);
    let max_cols = areas
        .iter()
        .map(|area| area.first().map_or(0, |row| row.len()))
        .max()
        .unwrap_or(0);

    // Compute the result matrix
    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = (0..max_rows)
        .map(|i| {
            (0..max_cols)
                .map(|j| {
                    // Gather the values for the current cell from all inputs
                    let values_at_cell: Vec<T> = areas
                        .iter()
                        .map(|area| {
                            let value = area
                                .get(i % area.len())
                                .and_then(|row| row.get(j % row.len()));
                            if std::mem::size_of::<T>() == 0 {
                                value.cloned().unwrap_or_else(|| default.clone())
                            } else {
                                value.map_or(default.clone(), |v| v.clone())
                            }
                        })
                        .collect();

                    // Apply the operation
                    operation(values_at_cell)
                        .map(result_mapper)
                        .map_err(|e| format!("{function_name}: {e}").into())
                })
                .collect::<Result<Vec<_>, _>>()
        })
        .collect();

    Ok(Value::AreaValue(result?))
}

/// Specialized function for float operations
pub(crate) fn process_area_float_multi_to_float<F>(
    inputs: Vec<Value>,
    value_format: &ValueFormat,
    function_name: &str,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(Vec<f64>) -> Result<f64, Box<dyn Error + Send + Sync>>,
{
    process_area(
        inputs,
        value_format,
        function_name,
        Value::area_of_f64,
        operation,
        Value::F64,
        0.0,
    )
}

/// Specialized function for integer operations
pub(crate) fn process_area_int_multi_to_float<F>(
    inputs: Vec<Value>,
    value_format: &ValueFormat,
    function_name: &str,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(Vec<i32>) -> Result<f64, Box<dyn Error + Send + Sync>>,
{
    process_area(
        inputs,
        value_format,
        function_name,
        Value::area_of_i32,
        operation,
        Value::F64,
        0,
    )
}

/// Specialized function for string operations
pub(crate) fn process_area_string_multi_to_bool<F>(
    inputs: Vec<Value>,
    value_format: &ValueFormat,
    function_name: &str,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(Vec<String>) -> Result<bool, Box<dyn Error + Send + Sync>>,
{
    process_area(
        inputs,
        value_format,
        function_name,
        Value::area_of_string,
        operation,
        Value::Bool,
        "".to_string(),
    )
}

pub(crate) fn process_area_float_float_int_to_float<F>(
    values_1: Value,
    values_2: Value,
    values_3: Value,
    value_format: &ValueFormat,
    function_name: &str,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(f64, f64, i32) -> Result<f64, Box<dyn Error + Send + Sync>>,
{
    if [&values_1, &values_2, &values_3].into_iter().any(is_array) {
        let one_by_one: &dyn Fn(f64, f64, i32) -> Calculated<f64> = &operation;
        return map_args(
            [as_row(values_1), as_row(values_2), as_row(values_3)],
            |[values_1, values_2, values_3]| {
                process_area_float_float_int_to_float(
                    values_1,
                    values_2,
                    values_3,
                    value_format,
                    function_name,
                    one_by_one,
                )
                .and_then(cell_of)
            },
        );
    }

    // Convert the inputs into appropriate matrices
    let area_1 = values_1.area_of_f64(value_format)?;
    let area_2 = values_2.area_of_f64(value_format)?;
    let area_3 = values_3.area_of_i32(value_format)?;

    // Determine the maximum dimensions across inputs
    let max_rows = area_1.len().max(area_2.len()).max(area_3.len());

    let max_cols = area_1
        .first()
        .map_or(0, |row| row.len())
        .max(area_2.first().map_or(0, |row| row.len()))
        .max(area_3.first().map_or(0, |row| row.len()));

    // Compute the result matrix
    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = (0..max_rows)
        .map(|i| {
            (0..max_cols)
                .map(|j| {
                    let value_1 = area_1
                        .get(i % area_1.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_2 = area_2
                        .get(i % area_2.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_3 = area_3
                        .get(i % area_3.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    // Apply the operation
                    operation(value_1, value_2, value_3)
                        .map(Value::F64)
                        .map_err(|e| format!("{function_name}: {e}").into())
                })
                .collect::<Result<Vec<_>, _>>() // Specify the inner result type for the row
        })
        .collect::<Result<Vec<_>, _>>(); // Specify the outer result type for the matrix

    let result = result?;

    Ok(Value::AreaValue(result))
}

pub(crate) fn process_area_string_multi_to_float<F>(
    inputs: Vec<Value>,
    value_format: &ValueFormat,
    function_name: &str,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(Vec<String>) -> Result<f64, Box<dyn Error + Send + Sync>>,
{
    if inputs.iter().any(is_array) {
        let one_by_one: &dyn Fn(Vec<String>) -> Calculated<f64> = &operation;
        return map_cells(inputs.into_iter().map(as_row).collect(), |inputs| {
            process_area_string_multi_to_float(inputs, value_format, function_name, one_by_one)
                .and_then(cell_of)
        });
    }

    // Convert all inputs to areas of strings
    let areas: Vec<Vec<Vec<String>>> = inputs
        .into_iter()
        .map(|input| input.area_of_string(value_format))
        .collect::<Result<_, _>>()?;

    // Determine the maximum dimensions
    let max_rows = areas.iter().map(|area| area.len()).max().unwrap_or(0);
    let max_cols = areas
        .iter()
        .map(|area| area.first().map_or(0, |row| row.len()))
        .max()
        .unwrap_or(0);

    // Compute the result matrix
    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = (0..max_rows)
        .map(|i| {
            (0..max_cols)
                .map(|j| {
                    // Gather the string values for the current cell from all inputs
                    let values_at_cell: Vec<String> = areas
                        .iter()
                        .map(|area| {
                            area.get(i % area.len())
                                .and_then(|row| row.get(j % row.len()))
                                .cloned()
                                .unwrap_or_default()
                        })
                        .collect();

                    // Apply the operation
                    operation(values_at_cell)
                        .map(Value::F64)
                        .map_err(|e| format!("{function_name}: {e}").into())
                })
                .collect::<Result<Vec<_>, _>>() // Specify the inner result type for the row
        })
        .collect::<Result<Vec<_>, _>>(); // Specify the outer result type for the matrix

    let result = result?;

    Ok(Value::AreaValue(result))
}

/*pub(crate) fn process_area_string_float_to_string<F>(
    string_values: Value,
    f64_values: Value,
    value_format: &ValueFormat,
    function_name: &str,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(String, f64) -> Result<String, Box<dyn Error + Send + Sync>>,
{
    // Convert the inputs into appropriate matrices
    let string_area = string_values.area_of_string( value_format)?;
    let f64_area = f64_values.area_of_f64( value_format)?;

    // Determine the maximum dimensions across inputs
    let max_rows = string_area.len().max(f64_area.len());

    let max_cols = string_area
        .first()
        .map_or(0, |row| row.len())
        .max(f64_area.first().map_or(0, |row| row.len()));

    // Compute the result matrix
    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = (0..max_rows)
        .map(|i| {
            (0..max_cols)
                .map(|j| {
                    // Retrieve the string value
                    let string_value = string_area
                        .get(i % string_area.len())
                        .and_then(|row| row.get(j % row.len()))
                        .cloned()
                        .unwrap_or_default();  // TODO: CHECK THIS CODE

                    // Retrieve the f64 value
                    let f64_value = f64_area
                        .get(i % f64_area.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();  // TODO: CHECK THIS CODE

                    // Apply the operation
                    operation(string_value, f64_value)
                        .map(Value::String)
                        .map_err(|e| format!("{function_name}: {e}").into())
                })
                .collect::<Result<Vec<_>, _>>() // Specify the inner result type for the row
        })
        .collect::<Result<Vec<_>, _>>(); // Specify the outer result type for the matrix

    let result = result?;

    Ok(Value::AreaValue(result))
}*/

pub(crate) fn process_area_float_string_to_string<F>(
    f64_values: Value,
    string_values: Value,
    value_format: &ValueFormat,
    function_name: &str,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(f64, String) -> Result<String, Box<dyn Error + Send + Sync>>,
{
    if [&f64_values, &string_values].into_iter().any(is_array) {
        let one_by_one: &dyn Fn(f64, String) -> Calculated<String> = &operation;
        return map_args(
            [as_row(f64_values), as_row(string_values)],
            |[f64_values, string_values]| {
                process_area_float_string_to_string(
                    f64_values,
                    string_values,
                    value_format,
                    function_name,
                    one_by_one,
                )
                .and_then(cell_of)
            },
        );
    }

    // Convert the inputs into appropriate matrices
    let f64_area = f64_values.area_of_f64(value_format)?;
    let string_area = string_values.area_of_string(value_format)?;

    // Determine the maximum dimensions across inputs
    let max_rows = f64_area.len().max(string_area.len());

    let max_cols = f64_area
        .first()
        .map_or(0, |row| row.len())
        .max(string_area.first().map_or(0, |row| row.len()));

    // Compute the result matrix
    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = (0..max_rows)
        .map(|i| {
            (0..max_cols)
                .map(|j| {
                    // Retrieve the f64 value
                    let f64_value = f64_area
                        .get(i % f64_area.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default(); // TODO: CHECK THIS

                    // Retrieve the string value
                    let string_value = string_area
                        .get(i % string_area.len())
                        .and_then(|row| row.get(j % row.len()))
                        .cloned()
                        .unwrap_or_default(); // TODO: CHECK THIS

                    // Apply the operation
                    operation(f64_value, string_value)
                        .map(Value::String)
                        .map_err(|e| format!("{function_name}: {e}").into())
                })
                .collect::<Result<Vec<_>, _>>() // Specify the inner result type for the row
        })
        .collect::<Result<Vec<_>, _>>(); // Specify the outer result type for the matrix

    let result = result?;

    Ok(Value::AreaValue(result))
}

pub(crate) fn process_area_string_int_int_to_string<F>(
    string_values: Value,
    int_values_1: Value,
    int_values_2: Value,
    value_format: &ValueFormat,
    function_name: &str,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(String, i32, i32) -> Result<String, Box<dyn Error + Send + Sync>>,
{
    if [&string_values, &int_values_1, &int_values_2]
        .into_iter()
        .any(is_array)
    {
        let one_by_one: &dyn Fn(String, i32, i32) -> Calculated<String> = &operation;
        return map_args(
            [
                as_row(string_values),
                as_row(int_values_1),
                as_row(int_values_2),
            ],
            |[string_values, int_values_1, int_values_2]| {
                process_area_string_int_int_to_string(
                    string_values,
                    int_values_1,
                    int_values_2,
                    value_format,
                    function_name,
                    one_by_one,
                )
                .and_then(cell_of)
            },
        );
    }

    // Convert the inputs into appropriate matrices
    let string_area = string_values.area_of_string(value_format)?;
    let int_area_1 = int_values_1.area_of_i32(value_format)?;
    let int_area_2 = int_values_2.area_of_i32(value_format)?;

    // Determine the maximum dimensions across inputs
    let max_rows = string_area
        .len()
        .max(int_area_1.len())
        .max(int_area_2.len());
    let max_cols = string_area
        .first()
        .map_or(0, |row| row.len())
        .max(int_area_1.first().map_or(0, |row| row.len()))
        .max(int_area_2.first().map_or(0, |row| row.len()));

    // Compute the result matrix
    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = (0..max_rows)
        .map(|i| {
            (0..max_cols)
                .map(|j| {
                    let string_value = string_area
                        .get(i % string_area.len())
                        .and_then(|row| row.get(j % row.len()))
                        .cloned()
                        .unwrap_or_default();

                    let int_value_1 = int_area_1
                        .get(i % int_area_1.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or(0);

                    let int_value_2 = int_area_2
                        .get(i % int_area_2.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or(0);

                    // Apply the operation
                    operation(string_value, int_value_1, int_value_2)
                        .map(Value::String)
                        .map_err(|e| format!("{function_name}: {e}").into())
                })
                .collect::<Result<Vec<_>, _>>() // Specify the inner result type for the row
        })
        .collect::<Result<Vec<_>, _>>(); // Specify the outer result type for the matrix

    let result = result?;

    Ok(Value::AreaValue(result))
}

pub(crate) fn process_area_string_int_to_string<F>(
    string_values: Value,
    int_values: Value,
    value_format: &ValueFormat,
    function_name: &str,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(String, i32) -> Result<String, Box<dyn Error + Send + Sync>>,
{
    if [&string_values, &int_values].into_iter().any(is_array) {
        let one_by_one: &dyn Fn(String, i32) -> Calculated<String> = &operation;
        return map_args(
            [as_row(string_values), as_row(int_values)],
            |[string_values, int_values]| {
                process_area_string_int_to_string(
                    string_values,
                    int_values,
                    value_format,
                    function_name,
                    one_by_one,
                )
                .and_then(cell_of)
            },
        );
    }

    // Convert the inputs into appropriate matrices
    let string_area = string_values.area_of_string(value_format)?;
    let int_area = int_values.area_of_i32(value_format)?;

    // Determine the maximum dimensions across inputs
    let max_rows = string_area.len().max(int_area.len());
    let max_cols = string_area
        .first()
        .map_or(0, |row| row.len())
        .max(int_area.first().map_or(0, |row| row.len()));

    // Compute the result matrix
    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = (0..max_rows)
        .map(|i| {
            (0..max_cols)
                .map(|j| {
                    let string_value = string_area
                        .get(i % string_area.len())
                        .and_then(|row| row.get(j % row.len()))
                        .cloned()
                        .unwrap_or_default();

                    let int_value = int_area
                        .get(i % int_area.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or(0);

                    // Apply the operation
                    operation(string_value, int_value)
                        .map(Value::String)
                        .map_err(|e| format!("{function_name}: {e}").into())
                })
                .collect::<Result<Vec<_>, _>>() // Specify the inner result type for the row
        })
        .collect::<Result<Vec<_>, _>>(); // Specify the outer result type for the matrix

    let result = result?;

    Ok(Value::AreaValue(result))
}

pub(crate) fn process_area_string_opt_int_to_string<F>(
    string_values: Value,
    optional_int_values: Value,
    value_format: &ValueFormat,
    function_name: &str,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(String, Option<i32>) -> Result<String, Box<dyn Error + Send + Sync>>,
{
    if [&string_values, &optional_int_values]
        .into_iter()
        .any(is_array)
    {
        let one_by_one: &dyn Fn(String, Option<i32>) -> Calculated<String> = &operation;
        return map_args(
            [as_row(string_values), as_row(optional_int_values)],
            |[string_values, optional_int_values]| {
                process_area_string_opt_int_to_string(
                    string_values,
                    optional_int_values,
                    value_format,
                    function_name,
                    one_by_one,
                )
                .and_then(cell_of)
            },
        );
    }

    let area_strings = string_values.area_of_string(value_format)?;
    let area_opt_int = optional_int_values.option_area_of_i32(value_format)?;

    let max_rows = area_strings
        .len()
        .max(area_opt_int.as_ref().map_or(0, |area| area.len()));

    let max_cols = area_strings.first().map_or(0, |row| row.len()).max(
        area_opt_int
            .as_ref()
            .and_then(|area| area.first().map(|row| row.len()))
            .unwrap_or(0),
    );

    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = (0..max_rows)
        .map(|i| {
            (0..max_cols)
                .map(|j| {
                    let string_value = area_strings
                        .get(i % area_strings.len())
                        .and_then(|row| row.get(j % row.len()))
                        .cloned()
                        .unwrap_or_default();

                    let opt_int = area_opt_int.as_ref().and_then(|area| {
                        area.get(i % area.len())
                            .and_then(|row| row.get(j % row.len()))
                            .copied()
                    });

                    operation(string_value, opt_int)
                        .map(Value::String)
                        .map_err(|e| format!("{function_name}: {e}").into())
                })
                .collect::<Result<Vec<_>, _>>()
        })
        .collect::<Result<Vec<_>, _>>();

    Ok(Value::AreaValue(result?))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn process_area_string_string_string_opt_int_to_string<F>(
    string_values_1: Value,
    string_values_2: Value,
    string_values_3: Value,
    optional_int_values: Value,
    value_format: &ValueFormat,
    function_name: &str,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(String, String, String, Option<i32>) -> Result<String, Box<dyn Error + Send + Sync>>,
{
    if [
        &string_values_1,
        &string_values_2,
        &string_values_3,
        &optional_int_values,
    ]
    .into_iter()
    .any(is_array)
    {
        let one_by_one: &dyn Fn(String, String, String, Option<i32>) -> Calculated<String> =
            &operation;
        return map_args(
            [
                as_row(string_values_1),
                as_row(string_values_2),
                as_row(string_values_3),
                as_row(optional_int_values),
            ],
            |[string_values_1, string_values_2, string_values_3, optional_int_values]| {
                process_area_string_string_string_opt_int_to_string(
                    string_values_1,
                    string_values_2,
                    string_values_3,
                    optional_int_values,
                    value_format,
                    function_name,
                    one_by_one,
                )
                .and_then(cell_of)
            },
        );
    }

    // Convert the inputs into appropriate matrices
    let area_1 = string_values_1.area_of_string(value_format)?;
    let area_2 = string_values_2.area_of_string(value_format)?;
    let area_3 = string_values_3.area_of_string(value_format)?;
    let area_opt_int = optional_int_values.option_area_of_i32(value_format)?;

    // Determine the maximum dimensions across inputs
    let max_rows = area_1
        .len()
        .max(area_2.len())
        .max(area_3.len())
        .max(area_opt_int.as_ref().map_or(0, |area| area.len()));

    let max_cols = area_1
        .first()
        .map_or(0, |row| row.len())
        .max(area_2.first().map_or(0, |row| row.len()))
        .max(area_3.first().map_or(0, |row| row.len()))
        .max(
            area_opt_int
                .as_ref()
                .and_then(|area| area.first().map(|row| row.len()))
                .unwrap_or(0),
        );

    // Compute the result matrix
    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = (0..max_rows)
        .map(|i| {
            (0..max_cols)
                .map(|j| {
                    let value_1 = area_1
                        .get(i % area_1.len())
                        .and_then(|row| row.get(j % row.len()))
                        .cloned()
                        .unwrap_or_default();

                    let value_2 = area_2
                        .get(i % area_2.len())
                        .and_then(|row| row.get(j % row.len()))
                        .cloned()
                        .unwrap_or_default();

                    let value_3 = area_3
                        .get(i % area_3.len())
                        .and_then(|row| row.get(j % row.len()))
                        .cloned()
                        .unwrap_or_default();

                    let opt_int = area_opt_int.as_ref().and_then(|area| {
                        area.get(i % area.len())
                            .and_then(|row| row.get(j % row.len()))
                            .copied()
                    });

                    // Apply the operation
                    operation(value_1, value_2, value_3, opt_int)
                        .map(Value::String)
                        .map_err(|e| format!("{function_name}: {e}").into())
                })
                .collect::<Result<Vec<_>, _>>() // Specify the inner result type for the row
        })
        .collect::<Result<Vec<_>, _>>(); // Specify the outer result type for the matrix

    let result = result?;

    Ok(Value::AreaValue(result))
}

pub(crate) fn process_area_f64_opt_int_opt_bool_to_string<F>(
    number_values: Value,
    optional_int_values: Value,
    optional_bool_values: Value,
    value_format: &ValueFormat,
    function_name: &str,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(
        f64,
        Option<i32>,
        Option<bool>,
        &str,
        &str,
    ) -> Result<String, Box<dyn Error + Send + Sync>>,
{
    if [&number_values, &optional_int_values, &optional_bool_values]
        .into_iter()
        .any(is_array)
    {
        type OneByOne<'a> =
            dyn Fn(f64, Option<i32>, Option<bool>, &str, &str) -> Calculated<String> + 'a;
        let one_by_one: &OneByOne<'_> = &operation;
        return map_args(
            [
                as_row(number_values),
                as_row(optional_int_values),
                as_row(optional_bool_values),
            ],
            |[number_values, optional_int_values, optional_bool_values]| {
                process_area_f64_opt_int_opt_bool_to_string(
                    number_values,
                    optional_int_values,
                    optional_bool_values,
                    value_format,
                    function_name,
                    one_by_one,
                )
                .and_then(cell_of)
            },
        );
    }

    let area_f64 = number_values.area_of_f64(value_format)?;
    let area_opt_int = optional_int_values.option_area_of_i32(value_format)?;
    let area_opt_bool = optional_bool_values.option_area_of_bool(value_format)?;

    let max_rows = area_f64
        .len()
        .max(area_opt_int.as_ref().map_or(0, |a| a.len()))
        .max(area_opt_bool.as_ref().map_or(0, |a| a.len()));

    let max_cols = area_f64
        .first()
        .map_or(0, |r| r.len())
        .max(
            area_opt_int
                .as_ref()
                .and_then(|a| a.first().map(|r| r.len()))
                .unwrap_or(0),
        )
        .max(
            area_opt_bool
                .as_ref()
                .and_then(|a| a.first().map(|r| r.len()))
                .unwrap_or(0),
        );

    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = (0..max_rows)
        .map(|i| {
            (0..max_cols)
                .map(|j| {
                    let num_val = area_f64
                        .get(i % area_f64.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or(0.0);

                    let opt_int = area_opt_int.as_ref().and_then(|area| {
                        area.get(i % area.len())
                            .and_then(|row| row.get(j % row.len()))
                            .copied()
                    });

                    let opt_bool = area_opt_bool.as_ref().and_then(|area| {
                        area.get(i % area.len())
                            .and_then(|row| row.get(j % row.len()))
                            .copied()
                    });

                    operation(
                        num_val,
                        opt_int,
                        opt_bool,
                        &value_format.thousands_separator,
                        &value_format.decimal_separator,
                    )
                    .map(Value::String)
                    .map_err(|e| format!("{function_name}: {e}").into())
                })
                .collect::<Result<Vec<_>, _>>()
        })
        .collect::<Result<Vec<_>, _>>();

    Ok(Value::AreaValue(result?))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn process_area_string_int_int_string_to_string<F>(
    string_values: Value,
    int_values_1: Value,
    int_values_2: Value,
    additional_string_values: Value,
    value_format: &ValueFormat,
    function_name: &str,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(String, i32, i32, String) -> Result<String, Box<dyn Error + Send + Sync>>,
{
    if [
        &string_values,
        &int_values_1,
        &int_values_2,
        &additional_string_values,
    ]
    .into_iter()
    .any(is_array)
    {
        let one_by_one: &dyn Fn(String, i32, i32, String) -> Calculated<String> = &operation;
        return map_args(
            [
                as_row(string_values),
                as_row(int_values_1),
                as_row(int_values_2),
                as_row(additional_string_values),
            ],
            |[string_values, int_values_1, int_values_2, additional_string_values]| {
                process_area_string_int_int_string_to_string(
                    string_values,
                    int_values_1,
                    int_values_2,
                    additional_string_values,
                    value_format,
                    function_name,
                    one_by_one,
                )
                .and_then(cell_of)
            },
        );
    }

    // Convert the inputs into appropriate matrices
    let string_area = string_values.area_of_string(value_format)?;
    let int_area_1 = int_values_1.area_of_i32(value_format)?;
    let int_area_2 = int_values_2.area_of_i32(value_format)?;
    let additional_string_area = additional_string_values.area_of_string(value_format)?;

    // Determine the maximum dimensions across inputs
    let max_rows = string_area
        .len()
        .max(int_area_1.len())
        .max(int_area_2.len())
        .max(additional_string_area.len());
    let max_cols = string_area
        .first()
        .map_or(0, |row| row.len())
        .max(int_area_1.first().map_or(0, |row| row.len()))
        .max(int_area_2.first().map_or(0, |row| row.len()))
        .max(additional_string_area.first().map_or(0, |row| row.len()));

    // Compute the result matrix
    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = (0..max_rows)
        .map(|i| {
            (0..max_cols)
                .map(|j| {
                    let string_value = string_area
                        .get(i % string_area.len())
                        .and_then(|row| row.get(j % row.len()))
                        .cloned()
                        .unwrap_or_default();

                    let int_value_1 = int_area_1
                        .get(i % int_area_1.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or(0);

                    let int_value_2 = int_area_2
                        .get(i % int_area_2.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or(0);

                    let additional_string_value = additional_string_area
                        .get(i % additional_string_area.len())
                        .and_then(|row| row.get(j % row.len()))
                        .cloned()
                        .unwrap_or_default();

                    // Apply the operation
                    operation(
                        string_value,
                        int_value_1,
                        int_value_2,
                        additional_string_value,
                    )
                    .map(Value::String)
                    .map_err(|e| format!("{function_name}: {e}").into())
                })
                .collect::<Result<Vec<_>, _>>() // Specify the inner result type for the row
        })
        .collect::<Result<Vec<_>, _>>(); // Specify the outer result type for the matrix

    let result = result?;

    Ok(Value::AreaValue(result))
}

/// Process an area of float values with an optional second area, applying an operation to each pair
/// and returning a new area of float values.
///
/// # Arguments
/// * `values` - The primary area of float values
/// * `optional_values` - The optional secondary area of float values
/// * `value_format` - Format information for value conversion
/// * `default_optional_value` - Default value to use when optional value is missing
/// * `function_name` - Name of the function for error reporting
/// * `operation` - Function to apply to each pair of values
///
/// # Returns
/// A new area containing the results of applying the operation to each pair of values
pub(crate) fn process_area_float_op_float_to_float<F>(
    values: Value,
    optional_values: Value,
    value_format: &ValueFormat,
    default_optional_value: f64,
    function_name: &str,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(f64, Option<f64>) -> Result<f64, Box<dyn Error + Send + Sync>>,
{
    if [&values, &optional_values].into_iter().any(is_array) {
        let one_by_one: &dyn Fn(f64, Option<f64>) -> Calculated<f64> = &operation;
        return map_args(
            [as_row(values), as_row(optional_values)],
            |[values, optional_values]| {
                process_area_float_op_float_to_float(
                    values,
                    optional_values,
                    value_format,
                    default_optional_value,
                    function_name,
                    one_by_one,
                )
                .and_then(cell_of)
            },
        );
    }

    // Extract the primary and optional values
    let values = values.area_of_f64(value_format)?;
    let optional_values = optional_values.option_area_of_f64(value_format)?;

    // Create the secondary values array, using either the provided values or a default
    let secondary_values: Vec<Vec<f64>> = match optional_values {
        Some(op_values) if !op_values.is_empty() => op_values,
        _ => vec![vec![default_optional_value]],
    };

    // Calculate dimensions for the result
    let rows_a = values.len();
    let cols_a = values.first().map_or(0, |row| row.len());
    let rows_b = secondary_values.len();
    let cols_b = secondary_values.first().map_or(0, |row| row.len());

    let max_rows = rows_a.max(rows_b);
    let max_cols = cols_a.max(cols_b);

    // Process each cell in the result area
    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = (0..max_rows)
        .map(|i| {
            (0..max_cols)
                .map(|j| {
                    // Get the primary value, using modulo to handle different sized areas
                    let a_value = values
                        .get(i % rows_a)
                        .and_then(|row| row.get(j % cols_a))
                        .copied()
                        .unwrap_or(default_optional_value);

                    // Get the secondary value, using modulo to handle different sized areas
                    let b_value = secondary_values
                        .get(i % rows_b)
                        .and_then(|row| row.get(j % cols_b))
                        .copied()
                        .unwrap_or(default_optional_value);

                    // Apply the operation and convert the result to a Value
                    operation(a_value, Some(b_value))
                        .map(Value::F64)
                        .map_err(|e| format!("{function_name}: {e}").into())
                })
                .collect::<Result<Vec<_>, _>>()
        })
        .collect::<Result<Vec<_>, _>>();

    // Unwrap the result and return as an AreaValue
    result.map(Value::AreaValue)
}

/// Process an area of integer values with an optional second area, applying an operation to each pair
/// and returning a new area of string values.
///
/// # Arguments
/// * `values` - The primary area of integer values
/// * `optional_values` - The optional secondary area of integer values
/// * `value_format` - Format information for value conversion
/// * `default_optional_value` - Default value to use when optional value is missing
/// * `function_name` - Name of the function for error reporting
/// * `operation` - Function to apply to each pair of values
///
/// # Returns
/// A new area containing the string results of applying the operation to each pair of values
pub(crate) fn process_area_int_op_int_to_string<F>(
    values: Value,
    optional_values: Value,
    value_format: &ValueFormat,
    default_optional_value: i32,
    function_name: &str,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(i32, Option<i32>) -> Result<String, Box<dyn Error + Send + Sync>>,
{
    if [&values, &optional_values].into_iter().any(is_array) {
        let one_by_one: &dyn Fn(i32, Option<i32>) -> Calculated<String> = &operation;
        return map_args(
            [as_row(values), as_row(optional_values)],
            |[values, optional_values]| {
                process_area_int_op_int_to_string(
                    values,
                    optional_values,
                    value_format,
                    default_optional_value,
                    function_name,
                    one_by_one,
                )
                .and_then(cell_of)
            },
        );
    }

    // Extract the primary and optional values
    let values = values.area_of_i32(value_format)?;
    let optional_values = optional_values.option_area_of_i32(value_format)?;

    // Create the secondary values array, using either the provided values or a default
    let secondary_values: Vec<Vec<i32>> = match optional_values {
        Some(op_values) if !op_values.is_empty() => op_values,
        _ => vec![vec![default_optional_value]],
    };

    // Calculate dimensions for the result
    let rows_a = values.len();
    let cols_a = values.first().map_or(0, |row| row.len());
    let rows_b = secondary_values.len();
    let cols_b = secondary_values.first().map_or(0, |row| row.len());

    let max_rows = rows_a.max(rows_b);
    let max_cols = cols_a.max(cols_b);

    // Process each cell in the result area
    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = (0..max_rows)
        .map(|i| {
            (0..max_cols)
                .map(|j| {
                    // Get the primary value, using modulo to handle different sized areas
                    let a_value = values
                        .get(i % rows_a)
                        .and_then(|row| row.get(j % cols_a))
                        .copied()
                        .unwrap_or(default_optional_value);

                    // Get the secondary value, using modulo to handle different sized areas
                    let b_value = secondary_values
                        .get(i % rows_b)
                        .and_then(|row| row.get(j % cols_b))
                        .copied()
                        .unwrap_or(default_optional_value);

                    // Apply the operation and convert the result to a Value
                    operation(a_value, Some(b_value))
                        .map(Value::String)
                        .map_err(|e| format!("{function_name}: {e}").into())
                })
                .collect::<Result<Vec<_>, _>>()
        })
        .collect::<Result<Vec<_>, _>>();

    // Return the result as an AreaValue
    result.map(Value::AreaValue)
}

pub(crate) fn process_area_float_op_int_to_string_value_format<F>(
    values: Value,
    optional_values: Value,
    value_format: &ValueFormat,
    default_optional_value: i32,
    function_name: &str,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(f64, Option<i32>, &ValueFormat) -> Result<String, Box<dyn Error + Send + Sync>>,
{
    if [&values, &optional_values].into_iter().any(is_array) {
        type OneByOne<'a> = dyn Fn(f64, Option<i32>, &ValueFormat) -> Calculated<String> + 'a;
        let one_by_one: &OneByOne<'_> = &operation;
        return map_args(
            [as_row(values), as_row(optional_values)],
            |[values, optional_values]| {
                process_area_float_op_int_to_string_value_format(
                    values,
                    optional_values,
                    value_format,
                    default_optional_value,
                    function_name,
                    one_by_one,
                )
                .and_then(cell_of)
            },
        );
    }

    let values = values.area_of_f64(value_format)?;
    let optional_values = optional_values.option_area_of_i32(value_format)?;

    let secondary_values: Vec<Vec<i32>> = match optional_values {
        Some(op_values) if !op_values.is_empty() => op_values,
        _ => vec![vec![default_optional_value]],
    };

    let rows_a = values.len();
    let cols_a = values.first().map_or(0, |row| row.len());
    let rows_b = secondary_values.len();
    let cols_b = secondary_values.first().map_or(0, |row| row.len());

    let max_rows = rows_a.max(rows_b);
    let max_cols = cols_a.max(cols_b);

    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = (0..max_rows)
        .map(|i| {
            (0..max_cols)
                .map(|j| {
                    let a_value = values
                        .get(i % rows_a)
                        .and_then(|row| row.get(j % cols_a))
                        .copied()
                        .unwrap_or(0.0);
                    let b_value = secondary_values
                        .get(i % rows_b)
                        .and_then(|row| row.get(j % cols_b))
                        .copied()
                        .unwrap_or(default_optional_value);
                    operation(a_value, Some(b_value), value_format)
                        .map(Value::String)
                        .map_err(|e| format!("{function_name}: {e}").into())
                })
                .collect::<Result<Vec<_>, _>>() // Specify the inner result type for the row
        })
        .collect::<Result<Vec<_>, _>>(); // Specify the outer result type for the matrix

    let result = result?;

    Ok(Value::AreaValue(result))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn process_area_float_float_float_float_opt_float_to_float<F>(
    values_1: Value,
    values_2: Value,
    values_3: Value,
    values_4: Value,
    optional_values: Value,
    value_format: &ValueFormat,
    function_name: &str,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(f64, f64, f64, f64, Option<f64>) -> Result<f64, Box<dyn Error + Send + Sync>>,
{
    if [&values_1, &values_2, &values_3, &values_4, &optional_values]
        .into_iter()
        .any(is_array)
    {
        let one_by_one: &dyn Fn(f64, f64, f64, f64, Option<f64>) -> Calculated<f64> = &operation;
        return map_args(
            [
                as_row(values_1),
                as_row(values_2),
                as_row(values_3),
                as_row(values_4),
                as_row(optional_values),
            ],
            |[values_1, values_2, values_3, values_4, optional_values]| {
                process_area_float_float_float_float_opt_float_to_float(
                    values_1,
                    values_2,
                    values_3,
                    values_4,
                    optional_values,
                    value_format,
                    function_name,
                    one_by_one,
                )
                .and_then(cell_of)
            },
        );
    }

    // Convert the inputs into appropriate matrices
    let area_1 = values_1.area_of_f64(value_format)?;
    let area_2 = values_2.area_of_f64(value_format)?;
    let area_3 = values_3.area_of_f64(value_format)?;
    let area_4 = values_4.area_of_f64(value_format)?;
    let area_opt = optional_values.option_area_of_f64(value_format)?;

    // Determine the maximum dimensions across inputs
    let max_rows = area_1
        .len()
        .max(area_2.len())
        .max(area_3.len())
        .max(area_4.len())
        .max(area_opt.as_ref().map_or(0, |area| area.len()));

    let max_cols = area_1
        .first()
        .map_or(0, |row| row.len())
        .max(area_2.first().map_or(0, |row| row.len()))
        .max(area_3.first().map_or(0, |row| row.len()))
        .max(area_4.first().map_or(0, |row| row.len()))
        .max(
            area_opt
                .as_ref()
                .and_then(|area| area.first().map(|row| row.len()))
                .unwrap_or(0),
        );

    // Compute the result matrix
    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = (0..max_rows)
        .map(|i| {
            (0..max_cols)
                .map(|j| {
                    let value_1 = area_1
                        .get(i % area_1.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_2 = area_2
                        .get(i % area_2.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_3 = area_3
                        .get(i % area_3.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_4 = area_4
                        .get(i % area_4.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let opt = area_opt.as_ref().and_then(|area| {
                        area.get(i % area.len())
                            .and_then(|row| row.get(j % row.len()))
                            .copied()
                    });

                    // Apply the operation
                    operation(value_1, value_2, value_3, value_4, opt)
                        .map(Value::F64)
                        .map_err(|e| format!("{function_name}: {e}").into())
                })
                .collect::<Result<Vec<_>, _>>() // Specify the inner result type for the row
        })
        .collect::<Result<Vec<_>, _>>(); // Specify the outer result type for the matrix

    let result = result?;

    Ok(Value::AreaValue(result))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn process_area_float_float_float_float_float_opt_float_opt_bool_to_float<F>(
    values_1: Value,
    values_2: Value,
    values_3: Value,
    values_4: Value,
    values_5: Value,
    optional_values_1: Value,
    optional_values_2: Value,
    value_format: &ValueFormat,
    function_name: &str,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(
        f64,
        f64,
        f64,
        f64,
        f64,
        Option<f64>,
        Option<bool>,
    ) -> Result<f64, Box<dyn Error + Send + Sync>>,
{
    if [
        &values_1,
        &values_2,
        &values_3,
        &values_4,
        &values_5,
        &optional_values_1,
        &optional_values_2,
    ]
    .into_iter()
    .any(is_array)
    {
        type OneByOne<'a> =
            dyn Fn(f64, f64, f64, f64, f64, Option<f64>, Option<bool>) -> Calculated<f64> + 'a;
        let one_by_one: &OneByOne<'_> = &operation;
        return map_args([as_row(values_1), as_row(values_2), as_row(values_3), as_row(values_4), as_row(values_5), as_row(optional_values_1), as_row(optional_values_2)], |[values_1, values_2, values_3, values_4, values_5, optional_values_1, optional_values_2]| {
            process_area_float_float_float_float_float_opt_float_opt_bool_to_float(values_1, values_2, values_3, values_4, values_5, optional_values_1, optional_values_2, value_format, function_name, one_by_one).and_then(cell_of)
        });
    }

    // Convert inputs into appropriate matrices
    let area_1 = values_1.area_of_f64(value_format)?;
    let area_2 = values_2.area_of_f64(value_format)?;
    let area_3 = values_3.area_of_f64(value_format)?;
    let area_4 = values_4.area_of_f64(value_format)?;
    let area_5 = values_5.area_of_f64(value_format)?;
    let area_opt_1 = optional_values_1.option_area_of_f64(value_format)?;
    let area_opt_2 = optional_values_2.option_area_of_bool(value_format)?;

    // Determine maximum dimensions across inputs
    let max_rows = area_1
        .len()
        .max(area_2.len())
        .max(area_3.len())
        .max(area_4.len())
        .max(area_5.len())
        .max(area_opt_1.as_ref().map_or(0, |area| area.len()))
        .max(area_opt_2.as_ref().map_or(0, |area| area.len()));

    let max_cols = area_1
        .first()
        .map_or(0, |row| row.len())
        .max(area_2.first().map_or(0, |row| row.len()))
        .max(area_3.first().map_or(0, |row| row.len()))
        .max(area_4.first().map_or(0, |row| row.len()))
        .max(area_5.first().map_or(0, |row| row.len()))
        .max(
            area_opt_1
                .as_ref()
                .and_then(|area| area.first().map(|row| row.len()))
                .unwrap_or(0),
        )
        .max(
            area_opt_2
                .as_ref()
                .and_then(|area| area.first().map(|row| row.len()))
                .unwrap_or(0),
        );

    // Compute the result matrix
    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = (0..max_rows)
        .map(|i| {
            (0..max_cols)
                .map(|j| {
                    let value_1 = area_1
                        .get(i % area_1.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_2 = area_2
                        .get(i % area_2.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_3 = area_3
                        .get(i % area_3.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_4 = area_4
                        .get(i % area_4.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_5 = area_5
                        .get(i % area_5.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let opt_1 = area_opt_1.as_ref().and_then(|area| {
                        area.get(i % area.len())
                            .and_then(|row| row.get(j % row.len()))
                            .copied()
                    });

                    let opt_2 = area_opt_2.as_ref().and_then(|area| {
                        area.get(i % area.len())
                            .and_then(|row| row.get(j % row.len()))
                            .copied()
                    });

                    // Apply the operation
                    operation(value_1, value_2, value_3, value_4, value_5, opt_1, opt_2)
                        .map(Value::F64)
                        .map_err(|e| format!("{function_name}: {e}").into())
                })
                .collect::<Result<Vec<_>, _>>() // Specify the inner result type for the row
        })
        .collect::<Result<Vec<_>, _>>(); // Specify the outer result type for the matrix

    let result = result?;

    Ok(Value::AreaValue(result))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn process_area_float_float_float_opt_float_opt_int_opt_float_to_float<F>(
    values_1: Value,
    values_2: Value,
    values_3: Value,
    optional_values_1: Value,
    optional_values_2: Value,
    optional_values_3: Value,
    value_format: &ValueFormat,
    function_name: &str,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(
        f64,
        f64,
        f64,
        Option<f64>,
        Option<i32>,
        Option<f64>,
    ) -> Result<f64, Box<dyn Error + Send + Sync>>,
{
    if [
        &values_1,
        &values_2,
        &values_3,
        &optional_values_1,
        &optional_values_2,
        &optional_values_3,
    ]
    .into_iter()
    .any(is_array)
    {
        type OneByOne<'a> =
            dyn Fn(f64, f64, f64, Option<f64>, Option<i32>, Option<f64>) -> Calculated<f64> + 'a;
        let one_by_one: &OneByOne<'_> = &operation;
        return map_args([as_row(values_1), as_row(values_2), as_row(values_3), as_row(optional_values_1), as_row(optional_values_2), as_row(optional_values_3)], |[values_1, values_2, values_3, optional_values_1, optional_values_2, optional_values_3]| {
            process_area_float_float_float_opt_float_opt_int_opt_float_to_float(values_1, values_2, values_3, optional_values_1, optional_values_2, optional_values_3, value_format, function_name, one_by_one).and_then(cell_of)
        });
    }

    // Convert inputs into appropriate matrices
    let area_1 = values_1.area_of_f64(value_format)?;
    let area_2 = values_2.area_of_f64(value_format)?;
    let area_3 = values_3.area_of_f64(value_format)?;
    let area_opt_1 = optional_values_1.option_area_of_f64(value_format)?;
    let area_opt_2 = optional_values_2.option_area_of_i32(value_format)?;
    let area_opt_3 = optional_values_3.option_area_of_f64(value_format)?;

    // Determine maximum dimensions across inputs
    let max_rows = area_1
        .len()
        .max(area_2.len())
        .max(area_3.len())
        .max(area_opt_1.as_ref().map_or(0, |area| area.len()))
        .max(area_opt_2.as_ref().map_or(0, |area| area.len()))
        .max(area_opt_3.as_ref().map_or(0, |area| area.len()));

    let max_cols = area_1
        .first()
        .map_or(0, |row| row.len())
        .max(area_2.first().map_or(0, |row| row.len()))
        .max(area_3.first().map_or(0, |row| row.len()))
        .max(
            area_opt_1
                .as_ref()
                .and_then(|area| area.first().map(|row| row.len()))
                .unwrap_or(0),
        )
        .max(
            area_opt_2
                .as_ref()
                .and_then(|area| area.first().map(|row| row.len()))
                .unwrap_or(0),
        )
        .max(
            area_opt_3
                .as_ref()
                .and_then(|area| area.first().map(|row| row.len()))
                .unwrap_or(0),
        );

    // Compute the result matrix
    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = (0..max_rows)
        .map(|i| {
            (0..max_cols)
                .map(|j| {
                    let value_1 = area_1
                        .get(i % area_1.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_2 = area_2
                        .get(i % area_2.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_3 = area_3
                        .get(i % area_3.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let opt_1 = area_opt_1.as_ref().and_then(|area| {
                        area.get(i % area.len())
                            .and_then(|row| row.get(j % row.len()))
                            .copied()
                    });

                    let opt_2 = area_opt_2.as_ref().and_then(|area| {
                        area.get(i % area.len())
                            .and_then(|row| row.get(j % row.len()))
                            .copied()
                    });

                    let opt_3 = area_opt_3.as_ref().and_then(|area| {
                        area.get(i % area.len())
                            .and_then(|row| row.get(j % row.len()))
                            .copied()
                    });

                    // Apply the operation
                    operation(value_1, value_2, value_3, opt_1, opt_2, opt_3)
                        .map(Value::F64)
                        .map_err(|e| format!("{function_name}: {e}").into())
                })
                .collect::<Result<Vec<_>, _>>() // Specify the inner result type for the row
        })
        .collect::<Result<Vec<_>, _>>(); // Specify the outer result type for the matrix

    let result = result?;

    Ok(Value::AreaValue(result))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn process_area_int_float_int_opt_int<F>(
    values_1: Value,
    values_2: Value,
    values_3: Value,
    optional_values_1: Value,
    value_format: &ValueFormat,
    function_name: &str,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(i32, f64, i32, Option<i32>) -> Result<f64, Box<dyn Error + Send + Sync>>,
{
    if [&values_1, &values_2, &values_3, &optional_values_1]
        .into_iter()
        .any(is_array)
    {
        let one_by_one: &dyn Fn(i32, f64, i32, Option<i32>) -> Calculated<f64> = &operation;
        return map_args(
            [
                as_row(values_1),
                as_row(values_2),
                as_row(values_3),
                as_row(optional_values_1),
            ],
            |[values_1, values_2, values_3, optional_values_1]| {
                process_area_int_float_int_opt_int(
                    values_1,
                    values_2,
                    values_3,
                    optional_values_1,
                    value_format,
                    function_name,
                    one_by_one,
                )
                .and_then(cell_of)
            },
        );
    }

    // Convert inputs into appropriate matrices
    let area_1 = values_1.area_of_i32(value_format)?;
    let area_2 = values_2.area_of_f64(value_format)?;
    let area_3 = values_3.area_of_i32(value_format)?;
    let area_opt_1 = optional_values_1.option_area_of_i32(value_format)?;

    // Determine maximum dimensions across inputs
    let max_rows = area_1
        .len()
        .max(area_2.len())
        .max(area_3.len())
        .max(area_opt_1.as_ref().map_or(0, |area| area.len()));

    let max_cols = area_1
        .first()
        .map_or(0, |row| row.len())
        .max(area_2.first().map_or(0, |row| row.len()))
        .max(area_3.first().map_or(0, |row| row.len()))
        .max(
            area_opt_1
                .as_ref()
                .and_then(|area| area.first().map(|row| row.len()))
                .unwrap_or(0),
        );

    // Compute the result matrix
    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = (0..max_rows)
        .map(|i| {
            (0..max_cols)
                .map(|j| {
                    let value_1 = area_1
                        .get(i % area_1.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_2 = area_2
                        .get(i % area_2.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_3 = area_3
                        .get(i % area_3.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let opt_1 = area_opt_1.as_ref().and_then(|area| {
                        area.get(i % area.len())
                            .and_then(|row| row.get(j % row.len()))
                            .copied()
                    });

                    // Apply the operation
                    operation(value_1, value_2, value_3, opt_1)
                        .map(Value::F64)
                        .map_err(|e| format!("{function_name}: {e}").into())
                })
                .collect::<Result<Vec<_>, _>>() // Specify the inner result type for the row
        })
        .collect::<Result<Vec<_>, _>>(); // Specify the outer result type for the matrix

    let result = result?;

    Ok(Value::AreaValue(result))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn process_area_float_float_float_opt_float_opt_float_to_float<F>(
    values_1: Value,
    values_2: Value,
    values_3: Value,
    optional_values_1: Value,
    optional_values_2: Value,
    value_format: &ValueFormat,
    function_name: &str,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(f64, f64, f64, Option<f64>, Option<f64>) -> Result<f64, Box<dyn Error + Send + Sync>>,
{
    if [
        &values_1,
        &values_2,
        &values_3,
        &optional_values_1,
        &optional_values_2,
    ]
    .into_iter()
    .any(is_array)
    {
        let one_by_one: &dyn Fn(f64, f64, f64, Option<f64>, Option<f64>) -> Calculated<f64> =
            &operation;
        return map_args(
            [
                as_row(values_1),
                as_row(values_2),
                as_row(values_3),
                as_row(optional_values_1),
                as_row(optional_values_2),
            ],
            |[values_1, values_2, values_3, optional_values_1, optional_values_2]| {
                process_area_float_float_float_opt_float_opt_float_to_float(
                    values_1,
                    values_2,
                    values_3,
                    optional_values_1,
                    optional_values_2,
                    value_format,
                    function_name,
                    one_by_one,
                )
                .and_then(cell_of)
            },
        );
    }

    // Convert the inputs into appropriate matrices
    let area_1 = values_1.area_of_f64(value_format)?;
    let area_2 = values_2.area_of_f64(value_format)?;
    let area_3 = values_3.area_of_f64(value_format)?;
    let area_opt_1 = optional_values_1.option_area_of_f64(value_format)?;
    let area_opt_2 = optional_values_2.option_area_of_f64(value_format)?;

    // Determine the maximum dimensions across inputs
    let max_rows = area_1
        .len()
        .max(area_2.len())
        .max(area_3.len())
        .max(area_opt_1.as_ref().map_or(0, |area| area.len()))
        .max(area_opt_2.as_ref().map_or(0, |area| area.len()));

    let max_cols = area_1
        .first()
        .map_or(0, |row| row.len())
        .max(area_2.first().map_or(0, |row| row.len()))
        .max(area_3.first().map_or(0, |row| row.len()))
        .max(
            area_opt_1
                .as_ref()
                .and_then(|area| area.first().map(|row| row.len()))
                .unwrap_or(0),
        )
        .max(
            area_opt_2
                .as_ref()
                .and_then(|area| area.first().map(|row| row.len()))
                .unwrap_or(0),
        );

    // Compute the result matrix
    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = (0..max_rows)
        .map(|i| {
            (0..max_cols)
                .map(|j| {
                    let value_1 = area_1
                        .get(i % area_1.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_2 = area_2
                        .get(i % area_2.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_3 = area_3
                        .get(i % area_3.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let opt_1 = area_opt_1.as_ref().and_then(|area| {
                        area.get(i % area.len())
                            .and_then(|row| row.get(j % row.len()))
                            .copied()
                    });

                    let opt_2 = area_opt_2.as_ref().and_then(|area| {
                        area.get(i % area.len())
                            .and_then(|row| row.get(j % row.len()))
                            .copied()
                    });

                    // Apply the operation
                    operation(value_1, value_2, value_3, opt_1, opt_2)
                        .map(Value::F64)
                        .map_err(|e| format!("{function_name}: {e}").into())
                })
                .collect::<Result<Vec<_>, _>>() // Specify the inner result type for the row
        })
        .collect::<Result<Vec<_>, _>>(); // Specify the outer result type for the matrix

    let result = result?;

    Ok(Value::AreaValue(result))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn process_area_float_float_float_float_to_float<F>(
    values_1: Value,
    values_2: Value,
    values_3: Value,
    values_4: Value,
    value_format: &ValueFormat,
    function_name: &str,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(f64, f64, f64, f64) -> Result<f64, Box<dyn Error + Send + Sync>>,
{
    if [&values_1, &values_2, &values_3, &values_4]
        .into_iter()
        .any(is_array)
    {
        let one_by_one: &dyn Fn(f64, f64, f64, f64) -> Calculated<f64> = &operation;
        return map_args(
            [
                as_row(values_1),
                as_row(values_2),
                as_row(values_3),
                as_row(values_4),
            ],
            |[values_1, values_2, values_3, values_4]| {
                process_area_float_float_float_float_to_float(
                    values_1,
                    values_2,
                    values_3,
                    values_4,
                    value_format,
                    function_name,
                    one_by_one,
                )
                .and_then(cell_of)
            },
        );
    }

    // Convert the inputs into appropriate matrices
    let area_1 = values_1.area_of_f64(value_format)?;
    let area_2 = values_2.area_of_f64(value_format)?;
    let area_3 = values_3.area_of_f64(value_format)?;
    let area_4 = values_4.area_of_f64(value_format)?;

    // Determine the maximum dimensions across inputs
    let max_rows = area_1
        .len()
        .max(area_2.len())
        .max(area_3.len())
        .max(area_4.len());

    let max_cols = area_1
        .first()
        .map_or(0, |row| row.len())
        .max(area_2.first().map_or(0, |row| row.len()))
        .max(area_3.first().map_or(0, |row| row.len()))
        .max(area_4.first().map_or(0, |row| row.len()));

    // Compute the result matrix
    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = (0..max_rows)
        .map(|i| {
            (0..max_cols)
                .map(|j| {
                    let value_1 = area_1
                        .get(i % area_1.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_2 = area_2
                        .get(i % area_2.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_3 = area_3
                        .get(i % area_3.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_4 = area_4
                        .get(i % area_4.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    // Apply the operation
                    operation(value_1, value_2, value_3, value_4)
                        .map(Value::F64)
                        .map_err(|e| format!("{function_name}: {e}").into())
                })
                .collect::<Result<Vec<_>, _>>() // Specify the inner result type for the row
        })
        .collect::<Result<Vec<_>, _>>(); // Specify the outer result type for the matrix

    let result = result?;

    Ok(Value::AreaValue(result))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn process_area_float_datetime_datetime_float_int_float_opt_int_to_int<F>(
    value_1: Value,
    datetime_1: Value,
    datetime_2: Value,
    value_2: Value,
    int_value: Value,
    value_3: Value,
    optional_int: Value,
    value_format: &ValueFormat,
    function_name: &str,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(
        f64,
        DateTime<Utc>,
        DateTime<Utc>,
        f64,
        i32,
        f64,
        Option<i32>,
    ) -> Result<i32, Box<dyn Error + Send + Sync>>,
{
    if [
        &value_1,
        &datetime_1,
        &datetime_2,
        &value_2,
        &int_value,
        &value_3,
        &optional_int,
    ]
    .into_iter()
    .any(is_array)
    {
        type OneByOne<'a> = dyn Fn(f64, DateTime<Utc>, DateTime<Utc>, f64, i32, f64, Option<i32>) -> Calculated<i32>
            + 'a;
        let one_by_one: &OneByOne<'_> = &operation;
        return map_args(
            [
                as_row(value_1),
                as_row(datetime_1),
                as_row(datetime_2),
                as_row(value_2),
                as_row(int_value),
                as_row(value_3),
                as_row(optional_int),
            ],
            |[value_1, datetime_1, datetime_2, value_2, int_value, value_3, optional_int]| {
                process_area_float_datetime_datetime_float_int_float_opt_int_to_int(
                    value_1,
                    datetime_1,
                    datetime_2,
                    value_2,
                    int_value,
                    value_3,
                    optional_int,
                    value_format,
                    function_name,
                    one_by_one,
                )
                .and_then(cell_of)
            },
        );
    }

    let area_1 = value_1.area_of_f64(value_format)?;
    let area_dt_1 = datetime_1.area_of_date_time(value_format)?;
    let area_dt_2 = datetime_2.area_of_date_time(value_format)?;
    let area_2 = value_2.area_of_f64(value_format)?;
    let area_int = int_value.area_of_i32(value_format)?;
    let area_3 = value_3.area_of_f64(value_format)?;
    let area_opt_int = optional_int.option_area_of_i32(value_format)?;

    let max_rows = *[
        area_1.len(),
        area_dt_1.len(),
        area_dt_2.len(),
        area_2.len(),
        area_int.len(),
        area_3.len(),
        area_opt_int.as_ref().map_or(0, |a| a.len()),
    ]
    .iter()
    .max()
    .unwrap_or(&0);

    let max_cols = *[
        area_1.first().map_or(0, |r| r.len()),
        area_dt_1.first().map_or(0, |r| r.len()),
        area_dt_2.first().map_or(0, |r| r.len()),
        area_2.first().map_or(0, |r| r.len()),
        area_int.first().map_or(0, |r| r.len()),
        area_3.first().map_or(0, |r| r.len()),
        area_opt_int
            .as_ref()
            .and_then(|a| a.first().map(|r| r.len()))
            .unwrap_or(0),
    ]
    .iter()
    .max()
    .unwrap_or(&0);

    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = (0..max_rows)
        .map(|i| {
            (0..max_cols)
                .map(|j| {
                    let v1 = area_1
                        .get(i % area_1.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let dt1 = area_dt_1
                        .get(i % area_dt_1.len())
                        .and_then(|row| row.get(j % row.len()))
                        .cloned()
                        .unwrap_or_else(Utc::now);

                    let dt2 = area_dt_2
                        .get(i % area_dt_2.len())
                        .and_then(|row| row.get(j % row.len()))
                        .cloned()
                        .unwrap_or_else(Utc::now);

                    let v2 = area_2
                        .get(i % area_2.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let int_val = area_int
                        .get(i % area_int.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or(0);

                    let v3 = area_3
                        .get(i % area_3.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let opt_int = area_opt_int.as_ref().and_then(|a| {
                        a.get(i % a.len())
                            .and_then(|row| row.get(j % row.len()).copied())
                    });

                    operation(v1, dt1, dt2, v2, int_val, v3, opt_int)
                        .map(Value::I32)
                        .map_err(|e| -> Box<dyn Error + Send + Sync> {
                            format!("{function_name}: {e}").into()
                        })
                })
                .collect::<Result<Vec<_>, Box<dyn Error + Send + Sync>>>()
        })
        .collect();

    Ok(Value::AreaValue(result?))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn process_area_datetime_datetime_float_float_opt_int_to_float<F>(
    datetime_1: Value,
    datetime_2: Value,
    values_1: Value,
    values_2: Value,
    optional_int: Value,
    value_format: &ValueFormat,
    function_name: &str,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(
        DateTime<Utc>,
        DateTime<Utc>,
        f64,
        f64,
        Option<i32>,
    ) -> Result<f64, Box<dyn Error + Send + Sync>>,
{
    if [
        &datetime_1,
        &datetime_2,
        &values_1,
        &values_2,
        &optional_int,
    ]
    .into_iter()
    .any(is_array)
    {
        type OneByOne<'a> =
            dyn Fn(DateTime<Utc>, DateTime<Utc>, f64, f64, Option<i32>) -> Calculated<f64> + 'a;
        let one_by_one: &OneByOne<'_> = &operation;
        return map_args(
            [
                as_row(datetime_1),
                as_row(datetime_2),
                as_row(values_1),
                as_row(values_2),
                as_row(optional_int),
            ],
            |[datetime_1, datetime_2, values_1, values_2, optional_int]| {
                process_area_datetime_datetime_float_float_opt_int_to_float(
                    datetime_1,
                    datetime_2,
                    values_1,
                    values_2,
                    optional_int,
                    value_format,
                    function_name,
                    one_by_one,
                )
                .and_then(cell_of)
            },
        );
    }

    let area_dt_1 = datetime_1.area_of_date_time(value_format)?;
    let area_dt_2 = datetime_2.area_of_date_time(value_format)?;
    let area_1 = values_1.area_of_f64(value_format)?;
    let area_2 = values_2.area_of_f64(value_format)?;
    let area_opt_int = optional_int.option_area_of_i32(value_format)?;

    let max_rows = *[
        area_dt_1.len(),
        area_dt_2.len(),
        area_1.len(),
        area_2.len(),
        area_opt_int.as_ref().map_or(0, |a| a.len()),
    ]
    .iter()
    .max()
    .unwrap_or(&0);

    let max_cols = *[
        area_dt_1.first().map_or(0, |r| r.len()),
        area_dt_2.first().map_or(0, |r| r.len()),
        area_1.first().map_or(0, |r| r.len()),
        area_2.first().map_or(0, |r| r.len()),
        area_opt_int
            .as_ref()
            .and_then(|a| a.first().map(|r| r.len()))
            .unwrap_or(0),
    ]
    .iter()
    .max()
    .unwrap_or(&0);

    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = (0..max_rows)
        .map(|i| {
            (0..max_cols)
                .map(|j| {
                    let dt1 = area_dt_1
                        .get(i % area_dt_1.len())
                        .and_then(|row| row.get(j % row.len()))
                        .cloned()
                        .unwrap_or_else(Utc::now);

                    let dt2 = area_dt_2
                        .get(i % area_dt_2.len())
                        .and_then(|row| row.get(j % row.len()))
                        .cloned()
                        .unwrap_or_else(Utc::now);

                    let v1 = area_1
                        .get(i % area_1.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let v2 = area_2
                        .get(i % area_2.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let opt_int = area_opt_int.as_ref().and_then(|a| {
                        a.get(i % a.len())
                            .and_then(|row| row.get(j % row.len()).copied())
                    });

                    operation(dt1, dt2, v1, v2, opt_int)
                        .map(Value::F64)
                        .map_err(|e| -> Box<dyn Error + Send + Sync> {
                            format!("{function_name}: {e}").into()
                        })
                })
                .collect::<Result<Vec<_>, Box<dyn Error + Send + Sync>>>()
        })
        .collect();

    Ok(Value::AreaValue(result?))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn process_area_datetime_datetime_datetime_float_float_float_int_opt_int_to_float<F>(
    datetime_1: Value,
    datetime_2: Value,
    datetime_3: Value,
    values_1: Value,
    values_2: Value,
    values_3: Value,
    int_value: Value,
    optional_int: Value,
    value_format: &ValueFormat,
    function_name: &str,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(
        DateTime<Utc>,
        DateTime<Utc>,
        DateTime<Utc>,
        f64,
        f64,
        f64,
        i32,
        Option<i32>,
    ) -> Result<f64, Box<dyn Error + Send + Sync>>,
{
    if [
        &datetime_1,
        &datetime_2,
        &datetime_3,
        &values_1,
        &values_2,
        &values_3,
        &int_value,
        &optional_int,
    ]
    .into_iter()
    .any(is_array)
    {
        type OneByOne<'a> = dyn Fn(
                DateTime<Utc>,
                DateTime<Utc>,
                DateTime<Utc>,
                f64,
                f64,
                f64,
                i32,
                Option<i32>,
            ) -> Calculated<f64>
            + 'a;
        let one_by_one: &OneByOne<'_> = &operation;
        return map_args([as_row(datetime_1), as_row(datetime_2), as_row(datetime_3), as_row(values_1), as_row(values_2), as_row(values_3), as_row(int_value), as_row(optional_int)], |[datetime_1, datetime_2, datetime_3, values_1, values_2, values_3, int_value, optional_int]| {
            process_area_datetime_datetime_datetime_float_float_float_int_opt_int_to_float(datetime_1, datetime_2, datetime_3, values_1, values_2, values_3, int_value, optional_int, value_format, function_name, one_by_one).and_then(cell_of)
        });
    }

    let area_dt_1 = datetime_1.area_of_date_time(value_format)?;
    let area_dt_2 = datetime_2.area_of_date_time(value_format)?;
    let area_dt_3 = datetime_3.area_of_date_time(value_format)?;
    let area_1 = values_1.area_of_f64(value_format)?;
    let area_2 = values_2.area_of_f64(value_format)?;
    let area_3 = values_3.area_of_f64(value_format)?;
    let area_int = int_value.area_of_i32(value_format)?;
    let area_opt_int = optional_int.option_area_of_i32(value_format)?;

    let max_rows = area_dt_1
        .len()
        .max(area_dt_2.len())
        .max(area_dt_3.len())
        .max(area_1.len())
        .max(area_2.len())
        .max(area_3.len())
        .max(area_int.len())
        .max(area_opt_int.as_ref().map_or(0, |area| area.len()));

    let max_cols = area_dt_1
        .first()
        .map_or(0, |row| row.len())
        .max(area_dt_2.first().map_or(0, |row| row.len()))
        .max(area_dt_3.first().map_or(0, |row| row.len()))
        .max(area_1.first().map_or(0, |row| row.len()))
        .max(area_2.first().map_or(0, |row| row.len()))
        .max(area_3.first().map_or(0, |row| row.len()))
        .max(area_int.first().map_or(0, |row| row.len()))
        .max(
            area_opt_int
                .as_ref()
                .and_then(|area| area.first().map(|row| row.len()))
                .unwrap_or(0),
        );

    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = (0..max_rows)
        .map(|i| {
            (0..max_cols)
                .map(|j| {
                    let dt_1 = area_dt_1
                        .get(i % area_dt_1.len())
                        .and_then(|row| row.get(j % row.len()))
                        .cloned()
                        .unwrap_or_else(Utc::now);
                    let dt_2 = area_dt_2
                        .get(i % area_dt_2.len())
                        .and_then(|row| row.get(j % row.len()))
                        .cloned()
                        .unwrap_or_else(Utc::now);
                    let dt_3 = area_dt_3
                        .get(i % area_dt_3.len())
                        .and_then(|row| row.get(j % row.len()))
                        .cloned()
                        .unwrap_or_else(Utc::now);

                    let value_1 = area_1
                        .get(i % area_1.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();
                    let value_2 = area_2
                        .get(i % area_2.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();
                    let value_3 = area_3
                        .get(i % area_3.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let int_value = area_int
                        .get(i % area_int.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or(0);

                    let opt_int = area_opt_int.as_ref().and_then(|area| {
                        area.get(i % area.len())
                            .and_then(|row| row.get(j % row.len()))
                            .copied()
                    });

                    operation(
                        dt_1, dt_2, dt_3, value_1, value_2, value_3, int_value, opt_int,
                    )
                    .map(Value::F64)
                    .map_err(|e| format!("{function_name}: {e}").into())
                })
                .collect::<Result<Vec<_>, _>>()
        })
        .collect::<Result<Vec<_>, _>>();

    let result = result?;
    Ok(Value::AreaValue(result))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn process_area_datetime_datetime_datetime_float_float_int_opt_int_opt_bool_to_float<F>(
    datetime_1: Value,
    datetime_2: Value,
    datetime_3: Value,
    values_1: Value,
    values_2: Value,
    int_value: Value,
    optional_int: Value,
    optional_bool: Value,
    value_format: &ValueFormat,
    function_name: &str,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(
        DateTime<Utc>,
        DateTime<Utc>,
        DateTime<Utc>,
        f64,
        f64,
        i32,
        Option<i32>,
        Option<bool>,
    ) -> Result<f64, Box<dyn Error + Send + Sync>>,
{
    if [
        &datetime_1,
        &datetime_2,
        &datetime_3,
        &values_1,
        &values_2,
        &int_value,
        &optional_int,
        &optional_bool,
    ]
    .into_iter()
    .any(is_array)
    {
        type OneByOne<'a> = dyn Fn(
                DateTime<Utc>,
                DateTime<Utc>,
                DateTime<Utc>,
                f64,
                f64,
                i32,
                Option<i32>,
                Option<bool>,
            ) -> Calculated<f64>
            + 'a;
        let one_by_one: &OneByOne<'_> = &operation;
        return map_args([as_row(datetime_1), as_row(datetime_2), as_row(datetime_3), as_row(values_1), as_row(values_2), as_row(int_value), as_row(optional_int), as_row(optional_bool)], |[datetime_1, datetime_2, datetime_3, values_1, values_2, int_value, optional_int, optional_bool]| {
            process_area_datetime_datetime_datetime_float_float_int_opt_int_opt_bool_to_float(datetime_1, datetime_2, datetime_3, values_1, values_2, int_value, optional_int, optional_bool, value_format, function_name, one_by_one).and_then(cell_of)
        });
    }

    // Convert the inputs into appropriate matrices
    let area_dt_1 = datetime_1.area_of_date_time(value_format)?;
    let area_dt_2 = datetime_2.area_of_date_time(value_format)?;
    let area_dt_3 = datetime_3.area_of_date_time(value_format)?;
    let area_1 = values_1.area_of_f64(value_format)?;
    let area_2 = values_2.area_of_f64(value_format)?;
    let area_int = int_value.area_of_i32(value_format)?;
    let area_opt_int = optional_int.option_area_of_i32(value_format)?;
    let area_opt_bool = optional_bool.option_area_of_bool(value_format)?;

    // Determine the maximum dimensions across inputs
    let max_rows = area_dt_1
        .len()
        .max(area_dt_2.len())
        .max(area_dt_3.len())
        .max(area_1.len())
        .max(area_2.len())
        .max(area_int.len())
        .max(area_opt_int.as_ref().map_or(0, |area| area.len()))
        .max(area_opt_bool.as_ref().map_or(0, |area| area.len()));

    let max_cols = area_dt_1
        .first()
        .map_or(0, |row| row.len())
        .max(area_dt_2.first().map_or(0, |row| row.len()))
        .max(area_dt_3.first().map_or(0, |row| row.len()))
        .max(area_1.first().map_or(0, |row| row.len()))
        .max(area_2.first().map_or(0, |row| row.len()))
        .max(area_int.first().map_or(0, |row| row.len()))
        .max(
            area_opt_int
                .as_ref()
                .and_then(|area| area.first().map(|row| row.len()))
                .unwrap_or(0),
        )
        .max(
            area_opt_bool
                .as_ref()
                .and_then(|area| area.first().map(|row| row.len()))
                .unwrap_or(0),
        );

    // Compute the result matrix
    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = (0..max_rows)
        .map(|i| {
            (0..max_cols)
                .map(|j| {
                    let dt_1 = area_dt_1
                        .get(i % area_dt_1.len())
                        .and_then(|row| row.get(j % row.len()))
                        .cloned()
                        .unwrap_or_else(Utc::now);
                    let dt_2 = area_dt_2
                        .get(i % area_dt_2.len())
                        .and_then(|row| row.get(j % row.len()))
                        .cloned()
                        .unwrap_or_else(Utc::now);
                    let dt_3 = area_dt_3
                        .get(i % area_dt_3.len())
                        .and_then(|row| row.get(j % row.len()))
                        .cloned()
                        .unwrap_or_else(Utc::now);

                    let value_1 = area_1
                        .get(i % area_1.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();
                    let value_2 = area_2
                        .get(i % area_2.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let int_value = area_int
                        .get(i % area_int.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or(0);

                    let opt_int = area_opt_int.as_ref().and_then(|area| {
                        area.get(i % area.len())
                            .and_then(|row| row.get(j % row.len()))
                            .copied()
                    });

                    let opt_bool = area_opt_bool.as_ref().and_then(|area| {
                        area.get(i % area.len())
                            .and_then(|row| row.get(j % row.len()))
                            .copied()
                    });

                    // Apply the operation
                    operation(
                        dt_1, dt_2, dt_3, value_1, value_2, int_value, opt_int, opt_bool,
                    )
                    .map(Value::F64)
                    .map_err(|e| format!("{function_name}: {e}").into())
                })
                .collect::<Result<Vec<_>, _>>() // Specify the inner result type for the row
        })
        .collect::<Result<Vec<_>, _>>(); // Specify the outer result type for the matrix

    let result = result?;

    Ok(Value::AreaValue(result))
}

pub(crate) fn process_area_value_to_string<F>(
    string_value: Value,
    function_name: &str,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(Value) -> Result<String, Box<dyn Error + Send + Sync>>,
{
    // Convert the input into an appropriate matrix
    let area_value = string_value.into_area_of_value()?;

    let max_rows = area_value.len();
    let max_cols = area_value.first().map_or(0, |row| row.len());

    // Compute the result matrix
    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = (0..max_rows)
        .map(|i| {
            (0..max_cols)
                .map(|j| {
                    let val = area_value
                        .get(i)
                        .and_then(|row| row.get(j))
                        .cloned()
                        .unwrap_or(Value::None);

                    operation(val)
                        .map(Value::String)
                        .map_err(|e| format!("{function_name}: {e}").into())
                })
                .collect::<Result<Vec<_>, _>>()
        })
        .collect::<Result<Vec<_>, _>>();

    let result = result?;

    Ok(Value::AreaValue(result))
}

/// Generic function to process a single area with a single input type and single output type
///
/// This function handles the common pattern of:
/// 1. Extracting a 2D array of values from the input
/// 2. Converting each value to the input type
/// 3. Applying an operation to each value
/// 4. Converting the result to a Value
/// 5. Returning the result as an AreaValue
pub(crate) fn process_area_generic<F, T, U, ExtractFn, ConvertFn>(
    area: Value,
    value_format: &ValueFormat,
    operation: F,
    function_name: &str,
    extract_fn: ExtractFn,
    convert_fn: ConvertFn,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(T) -> Result<U, Box<dyn Error + Send + Sync>>,
    ExtractFn: Fn(&Value, &ValueFormat) -> Result<T, Box<dyn Error + Send + Sync>>,
    ConvertFn: Fn(U) -> Value,
    T: Copy,
{
    process_area_impl(
        area,
        value_format,
        operation,
        function_name,
        extract_fn,
        convert_fn,
    )
}

/// Implementation of process_area_generic without the Copy constraint
/// This allows handling of non-Copy types like String
fn process_area_impl<F, T, U, ExtractFn, ConvertFn>(
    area: Value,
    value_format: &ValueFormat,
    operation: F,
    function_name: &str,
    extract_fn: ExtractFn,
    convert_fn: ConvertFn,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(T) -> Result<U, Box<dyn Error + Send + Sync>>,
    ExtractFn: Fn(&Value, &ValueFormat) -> Result<T, Box<dyn Error + Send + Sync>>,
    ConvertFn: Fn(U) -> Value,
{
    // Given a range, each cell gets its own result or error, as in Excel
    // (`=SINH(A1:A3)` with text in A2 is #VALUE! only in the second cell).
    if is_array(&area) {
        return map_cells(vec![area], |args| {
            let input =
                extract_fn(&args[0], value_format).map_err(|e| format!("{function_name}: {e}"))?;
            Ok(convert_fn(operation(input)?))
        });
    }

    // Extract the 2D array of values
    let values = area.into_area_of_value()?;

    // Use iterators to transform rows
    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = values
        .iter()
        .map(|row| {
            row.iter()
                .map(|value| {
                    // Process each value in the row
                    let input = extract_fn(value, value_format)
                        .map_err(|e| format!("{function_name}: {e}"))?;

                    let computed_result = operation(input)?;

                    Ok(convert_fn(computed_result))
                })
                .collect() // Collect processed row into a Vec<Value>
        })
        .collect(); // Collect rows into a Vec<Vec<Value>>

    // Map the result into the final `Value` type
    result.map(Value::AreaValue)
}

/// Generic function for string inputs (non-Copy types)
pub(crate) fn process_area_generic_string<F, U, ExtractFn, ConvertFn>(
    area: Value,
    value_format: &ValueFormat,
    operation: F,
    function_name: &str,
    extract_fn: ExtractFn,
    convert_fn: ConvertFn,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(String) -> Result<U, Box<dyn Error + Send + Sync>>,
    ExtractFn: Fn(&Value, &ValueFormat) -> Result<String, Box<dyn Error + Send + Sync>>,
    ConvertFn: Fn(U) -> Value,
{
    process_area_impl(
        area,
        value_format,
        operation,
        function_name,
        extract_fn,
        convert_fn,
    )
}

pub(crate) fn process_area_float_to_float<F>(
    area: Value,
    value_format: &ValueFormat,
    operation: F,
    function_name: &str,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(f64) -> Result<f64, Box<dyn Error + Send + Sync>>,
{
    process_area_generic(
        area,
        value_format,
        operation,
        function_name,
        |value, value_format| value.f64(value_format),
        Value::F64,
    )
}

pub(crate) fn process_area_float_to_integer<F>(
    area: Value,
    value_format: &ValueFormat,
    operation: F,
    function_name: &str,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(f64) -> Result<i32, Box<dyn Error + Send + Sync>>,
{
    process_area_generic(
        area,
        value_format,
        operation,
        function_name,
        |value, value_format| value.f64(value_format),
        Value::I32,
    )
}

pub(crate) fn process_area_string_to_float<F>(
    area: Value,
    value_format: &ValueFormat,
    operation: F,
    function_name: &str,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(&str) -> Result<f64, Box<dyn Error + Send + Sync>> + Copy,
{
    // Create a wrapper that takes ownership of the String and passes a reference to the original function
    let operation_wrapper = move |s: String| operation(&s);

    process_area_generic_string(
        area,
        value_format,
        operation_wrapper,
        function_name,
        |value, value_format| value.string(value_format),
        Value::F64,
    )
}

pub(crate) fn process_area_int_to_string<F>(
    area: Value,
    value_format: &ValueFormat,
    operation: F,
    function_name: &str,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(i32) -> Result<String, Box<dyn Error + Send + Sync>>,
{
    process_area_generic(
        area,
        value_format,
        operation,
        function_name,
        |value, value_format| value.i32(value_format),
        Value::String,
    )
}

pub(crate) fn process_area_string_to_int<F>(
    area: Value,
    value_format: &ValueFormat,
    operation: F,
    function_name: &str,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(String) -> Result<i32, Box<dyn Error + Send + Sync>>,
{
    process_area_generic_string(
        area,
        value_format,
        operation,
        function_name,
        |value, value_format| value.string(value_format),
        Value::I32,
    )
}

pub(crate) fn process_area_value_to_float<F>(
    area: Value,
    value_format: &ValueFormat,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(&Value, &ValueFormat) -> Result<f64, Box<dyn Error + Send + Sync>>,
{
    // One value gives one result (ISERROR(x) is TRUE or FALSE, not a 1x1 array); a list or
    // area gives a result for each cell.
    if !crate::aggregate_args::is_reference(&area) {
        return Ok(Value::F64(operation(&area, value_format)?));
    }

    // Extract the 2D array of values
    let values = area.into_area_of_value()?;

    // Use iterators to transform rows
    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = values
        .iter()
        .map(|row| {
            row.iter()
                .map(|value| {
                    // Process each value in the row
                    let computed_result = operation(value, value_format)?;
                    Ok(Value::F64(computed_result))
                })
                .collect() // Collect processed row into a Vec<Value>
        })
        .collect(); // Collect rows into a Vec<Vec<Value>>

    // Map the result into the final `Value` type
    result.map(Value::AreaValue)
}

pub(crate) fn process_area_value_to_bool<F>(
    area: Value,
    value_format: &ValueFormat,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(&Value, &ValueFormat) -> Result<bool, Box<dyn Error + Send + Sync>>,
{
    // One value gives one result (ISERROR(x) is TRUE or FALSE, not a 1x1 array); a list or
    // area gives a result for each cell.
    if !crate::aggregate_args::is_reference(&area) {
        return Ok(Value::Bool(operation(&area, value_format)?));
    }

    // Extract the 2D array of values
    let values = area.into_area_of_value()?;

    // Use iterators to transform rows
    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = values
        .iter()
        .map(|row| {
            row.iter()
                .map(|value| {
                    // Process each value in the row
                    let computed_result = operation(value, value_format)?;
                    Ok(Value::Bool(computed_result))
                })
                .collect() // Collect processed row into a Vec<Value>
        })
        .collect(); // Collect rows into a Vec<Vec<Value>>

    // Map the result into the final `Value` type
    result.map(Value::AreaValue)
}

pub(crate) fn process_area_string_to_string<F>(
    area: Value,
    value_format: &ValueFormat,
    operation: F,
    function_name: &str,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(String) -> Result<String, Box<dyn Error + Send + Sync>>,
{
    process_area_generic_string(
        area,
        value_format,
        operation,
        function_name,
        |value, value_format| value.string(value_format),
        Value::String,
    )
}

pub(crate) fn process_area_int_float_float_to_int<F>(
    values_1: Value,
    values_2: Value,
    values_3: Value,
    value_format: &ValueFormat,
    function_name: &str,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(i32, f64, f64) -> Result<i32, Box<dyn Error + Send + Sync>>,
{
    if [&values_1, &values_2, &values_3].into_iter().any(is_array) {
        let one_by_one: &dyn Fn(i32, f64, f64) -> Calculated<i32> = &operation;
        return map_args(
            [as_row(values_1), as_row(values_2), as_row(values_3)],
            |[values_1, values_2, values_3]| {
                process_area_int_float_float_to_int(
                    values_1,
                    values_2,
                    values_3,
                    value_format,
                    function_name,
                    one_by_one,
                )
                .and_then(cell_of)
            },
        );
    }

    // Convert the inputs into appropriate matrices
    let area_1 = values_1.area_of_i32(value_format)?;
    let area_2 = values_2.area_of_f64(value_format)?;
    let area_3 = values_3.area_of_f64(value_format)?;

    // Determine the maximum dimensions across inputs
    let max_rows = area_1.len().max(area_2.len()).max(area_3.len());

    let max_cols = area_1
        .first()
        .map_or(0, |row| row.len())
        .max(area_2.first().map_or(0, |row| row.len()))
        .max(area_3.first().map_or(0, |row| row.len()));

    // Compute the result matrix
    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = (0..max_rows)
        .map(|i| {
            (0..max_cols)
                .map(|j| {
                    let value_1 = area_1
                        .get(i % area_1.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_2 = area_2
                        .get(i % area_2.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_3 = area_3
                        .get(i % area_3.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    // Apply the operation
                    operation(value_1, value_2, value_3)
                        .map(Value::I32)
                        .map_err(|e| format!("{function_name}: {e}").into())
                })
                .collect::<Result<Vec<_>, _>>() // Specify the inner result type for the row
        })
        .collect::<Result<Vec<_>, _>>(); // Specify the outer result type for the matrix

    let result = result?;

    Ok(Value::AreaValue(result))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn process_area_float_float_float_bool_to_float<F>(
    values_1: Value,
    values_2: Value,
    values_3: Value,
    values_4: Value,
    value_format: &ValueFormat,
    function_name: &str,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(f64, f64, f64, bool) -> Result<f64, Box<dyn Error + Send + Sync>>,
{
    if [&values_1, &values_2, &values_3, &values_4]
        .into_iter()
        .any(is_array)
    {
        let one_by_one: &dyn Fn(f64, f64, f64, bool) -> Calculated<f64> = &operation;
        return map_args(
            [
                as_row(values_1),
                as_row(values_2),
                as_row(values_3),
                as_row(values_4),
            ],
            |[values_1, values_2, values_3, values_4]| {
                process_area_float_float_float_bool_to_float(
                    values_1,
                    values_2,
                    values_3,
                    values_4,
                    value_format,
                    function_name,
                    one_by_one,
                )
                .and_then(cell_of)
            },
        );
    }

    // Convert the inputs into appropriate matrices
    let area_1 = values_1.area_of_f64(value_format)?;
    let area_2 = values_2.area_of_f64(value_format)?;
    let area_3 = values_3.area_of_f64(value_format)?;
    let area_4 = values_4.area_of_bool(value_format)?;

    // Determine the maximum dimensions across inputs
    let max_rows = area_1
        .len()
        .max(area_2.len())
        .max(area_3.len())
        .max(area_4.len());

    let max_cols = area_1
        .first()
        .map_or(0, |row| row.len())
        .max(area_2.first().map_or(0, |row| row.len()))
        .max(area_3.first().map_or(0, |row| row.len()))
        .max(area_4.first().map_or(0, |row| row.len()));

    // Compute the result matrix
    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = (0..max_rows)
        .map(|i| {
            (0..max_cols)
                .map(|j| {
                    let value_1 = area_1
                        .get(i % area_1.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_2 = area_2
                        .get(i % area_2.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_3 = area_3
                        .get(i % area_3.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_4 = area_4
                        .get(i % area_4.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or(false);

                    // Apply the operation
                    operation(value_1, value_2, value_3, value_4)
                        .map(Value::F64)
                        .map_err(|e| format!("{function_name}: {e}").into())
                })
                .collect::<Result<Vec<_>, _>>() // Specify the inner result type for the row
        })
        .collect::<Result<Vec<_>, _>>(); // Specify the outer result type for the matrix

    let result = result?;

    Ok(Value::AreaValue(result))
}

pub(crate) fn process_area_float_float_bool_to_float<F>(
    values_1: Value,
    values_2: Value,
    values_3: Value,
    value_format: &ValueFormat,
    function_name: &str,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(f64, f64, bool) -> Result<f64, Box<dyn Error + Send + Sync>>,
{
    if [&values_1, &values_2, &values_3].into_iter().any(is_array) {
        let one_by_one: &dyn Fn(f64, f64, bool) -> Calculated<f64> = &operation;
        return map_args(
            [as_row(values_1), as_row(values_2), as_row(values_3)],
            |[values_1, values_2, values_3]| {
                process_area_float_float_bool_to_float(
                    values_1,
                    values_2,
                    values_3,
                    value_format,
                    function_name,
                    one_by_one,
                )
                .and_then(cell_of)
            },
        );
    }

    // Convert the inputs into appropriate matrices
    let area_1 = values_1.area_of_f64(value_format)?;
    let area_2 = values_2.area_of_f64(value_format)?;
    let area_3 = values_3.area_of_bool(value_format)?;

    // Determine the maximum dimensions across inputs
    let max_rows = area_1.len().max(area_2.len()).max(area_3.len());

    let max_cols = area_1
        .first()
        .map_or(0, |row| row.len())
        .max(area_2.first().map_or(0, |row| row.len()))
        .max(area_3.first().map_or(0, |row| row.len()));

    // Compute the result matrix
    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = (0..max_rows)
        .map(|i| {
            (0..max_cols)
                .map(|j| {
                    let value_1 = area_1
                        .get(i % area_1.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_2 = area_2
                        .get(i % area_2.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_3 = area_3
                        .get(i % area_3.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or(false);

                    // Apply the operation
                    operation(value_1, value_2, value_3)
                        .map(Value::F64)
                        .map_err(|e| format!("{function_name}: {e}").into())
                })
                .collect::<Result<Vec<_>, _>>() // Specify the inner result type for the row
        })
        .collect::<Result<Vec<_>, _>>(); // Specify the outer result type for the matrix

    let result = result?;

    Ok(Value::AreaValue(result))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn process_area_float_float_float_float_bool_to_float<F>(
    values_1: Value,
    values_2: Value,
    values_3: Value,
    values_4: Value,
    values_5: Value,
    value_format: &ValueFormat,
    function_name: &str,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(f64, f64, f64, f64, bool) -> Result<f64, Box<dyn Error + Send + Sync>>,
{
    if [&values_1, &values_2, &values_3, &values_4, &values_5]
        .into_iter()
        .any(is_array)
    {
        let one_by_one: &dyn Fn(f64, f64, f64, f64, bool) -> Calculated<f64> = &operation;
        return map_args(
            [
                as_row(values_1),
                as_row(values_2),
                as_row(values_3),
                as_row(values_4),
                as_row(values_5),
            ],
            |[values_1, values_2, values_3, values_4, values_5]| {
                process_area_float_float_float_float_bool_to_float(
                    values_1,
                    values_2,
                    values_3,
                    values_4,
                    values_5,
                    value_format,
                    function_name,
                    one_by_one,
                )
                .and_then(cell_of)
            },
        );
    }

    // Convert the inputs into appropriate matrices
    let area_1 = values_1.area_of_f64(value_format)?;
    let area_2 = values_2.area_of_f64(value_format)?;
    let area_3 = values_3.area_of_f64(value_format)?;
    let area_4 = values_4.area_of_f64(value_format)?;
    let area_5 = values_5.area_of_bool(value_format)?;

    // Determine the maximum dimensions across inputs
    let max_rows = area_1
        .len()
        .max(area_2.len())
        .max(area_3.len())
        .max(area_4.len())
        .max(area_5.len());

    let max_cols = area_1
        .first()
        .map_or(0, |row| row.len())
        .max(area_2.first().map_or(0, |row| row.len()))
        .max(area_3.first().map_or(0, |row| row.len()))
        .max(area_4.first().map_or(0, |row| row.len()))
        .max(area_5.first().map_or(0, |row| row.len()));

    // Compute the result matrix
    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = (0..max_rows)
        .map(|i| {
            (0..max_cols)
                .map(|j| {
                    let value_1 = area_1
                        .get(i % area_1.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_2 = area_2
                        .get(i % area_2.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_3 = area_3
                        .get(i % area_3.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_4 = area_4
                        .get(i % area_4.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_5 = area_5
                        .get(i % area_5.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or(false);

                    // Apply the operation
                    operation(value_1, value_2, value_3, value_4, value_5)
                        .map(Value::F64)
                        .map_err(|e| format!("{function_name}: {e}").into())
                })
                .collect::<Result<Vec<_>, _>>() // Specify the inner result type for the row
        })
        .collect::<Result<Vec<_>, _>>(); // Specify the outer result type for the matrix

    let result = result?;

    Ok(Value::AreaValue(result))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn process_area_int_int_float_bool_to_float<F>(
    values_1: Value,
    values_2: Value,
    values_3: Value,
    values_4: Value,
    value_format: &ValueFormat,
    function_name: &str,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(i32, i32, f64, bool) -> Result<f64, Box<dyn Error + Send + Sync>>,
{
    if [&values_1, &values_2, &values_3, &values_4]
        .into_iter()
        .any(is_array)
    {
        let one_by_one: &dyn Fn(i32, i32, f64, bool) -> Calculated<f64> = &operation;
        return map_args(
            [
                as_row(values_1),
                as_row(values_2),
                as_row(values_3),
                as_row(values_4),
            ],
            |[values_1, values_2, values_3, values_4]| {
                process_area_int_int_float_bool_to_float(
                    values_1,
                    values_2,
                    values_3,
                    values_4,
                    value_format,
                    function_name,
                    one_by_one,
                )
                .and_then(cell_of)
            },
        );
    }

    // Convert the inputs into appropriate matrices
    let area_1 = values_1.area_of_i32(value_format)?;
    let area_2 = values_2.area_of_i32(value_format)?;
    let area_3 = values_3.area_of_f64(value_format)?;
    let area_4 = values_4.area_of_bool(value_format)?;

    // Determine the maximum dimensions across inputs
    let max_rows = area_1
        .len()
        .max(area_2.len())
        .max(area_3.len())
        .max(area_4.len());

    let max_cols = area_1
        .first()
        .map_or(0, |row| row.len())
        .max(area_2.first().map_or(0, |row| row.len()))
        .max(area_3.first().map_or(0, |row| row.len()))
        .max(area_4.first().map_or(0, |row| row.len()));

    // Compute the result matrix
    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = (0..max_rows)
        .map(|i| {
            (0..max_cols)
                .map(|j| {
                    let value_1 = area_1
                        .get(i % area_1.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_2 = area_2
                        .get(i % area_2.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_3 = area_3
                        .get(i % area_3.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_4 = area_4
                        .get(i % area_4.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or(false);

                    // Apply the operation
                    operation(value_1, value_2, value_3, value_4)
                        .map(Value::F64)
                        .map_err(|e| format!("{function_name}: {e}").into())
                })
                .collect::<Result<Vec<_>, _>>() // Specify the inner result type for the row
        })
        .collect::<Result<Vec<_>, _>>(); // Specify the outer result type for the matrix

    let result = result?;

    Ok(Value::AreaValue(result))
}

pub(crate) fn process_area_int_float_bool_to_float<F>(
    values_1: Value,
    values_2: Value,
    values_3: Value,
    value_format: &ValueFormat,
    function_name: &str,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(i32, f64, bool) -> Result<f64, Box<dyn Error + Send + Sync>>,
{
    if [&values_1, &values_2, &values_3].into_iter().any(is_array) {
        let one_by_one: &dyn Fn(i32, f64, bool) -> Calculated<f64> = &operation;
        return map_args(
            [as_row(values_1), as_row(values_2), as_row(values_3)],
            |[values_1, values_2, values_3]| {
                process_area_int_float_bool_to_float(
                    values_1,
                    values_2,
                    values_3,
                    value_format,
                    function_name,
                    one_by_one,
                )
                .and_then(cell_of)
            },
        );
    }

    // Convert the inputs into appropriate matrices
    let area_1 = values_1.area_of_i32(value_format)?;
    let area_2 = values_2.area_of_f64(value_format)?;
    let area_3 = values_3.area_of_bool(value_format)?;

    // Determine the maximum dimensions across inputs
    let max_rows = area_1.len().max(area_2.len()).max(area_3.len());

    let max_cols = area_1
        .first()
        .map_or(0, |row| row.len())
        .max(area_2.first().map_or(0, |row| row.len()))
        .max(area_3.first().map_or(0, |row| row.len()));

    // Compute the result matrix
    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = (0..max_rows)
        .map(|i| {
            (0..max_cols)
                .map(|j| {
                    let value_1 = area_1
                        .get(i % area_1.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_2 = area_2
                        .get(i % area_2.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_3 = area_3
                        .get(i % area_3.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or(false);

                    // Apply the operation
                    operation(value_1, value_2, value_3)
                        .map(Value::F64)
                        .map_err(|e| format!("{function_name}: {e}").into())
                })
                .collect::<Result<Vec<_>, _>>() // Specify the inner result type for the row
        })
        .collect::<Result<Vec<_>, _>>(); // Specify the outer result type for the matrix

    let result = result?;

    Ok(Value::AreaValue(result))
}

pub(crate) fn process_area_int_int_float_to_float<F>(
    values_1: Value,
    values_2: Value,
    values_3: Value,
    value_format: &ValueFormat,
    function_name: &str,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(i32, i32, f64) -> Result<f64, Box<dyn Error + Send + Sync>>,
{
    if [&values_1, &values_2, &values_3].into_iter().any(is_array) {
        let one_by_one: &dyn Fn(i32, i32, f64) -> Calculated<f64> = &operation;
        return map_args(
            [as_row(values_1), as_row(values_2), as_row(values_3)],
            |[values_1, values_2, values_3]| {
                process_area_int_int_float_to_float(
                    values_1,
                    values_2,
                    values_3,
                    value_format,
                    function_name,
                    one_by_one,
                )
                .and_then(cell_of)
            },
        );
    }

    // Convert the inputs into appropriate matrices
    let area_1 = values_1.area_of_i32(value_format)?;
    let area_2 = values_2.area_of_i32(value_format)?;
    let area_3 = values_3.area_of_f64(value_format)?;

    // Determine the maximum dimensions across inputs
    let max_rows = area_1.len().max(area_2.len()).max(area_3.len());

    let max_cols = area_1
        .first()
        .map_or(0, |row| row.len())
        .max(area_2.first().map_or(0, |row| row.len()))
        .max(area_3.first().map_or(0, |row| row.len()));

    // Compute the result matrix
    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = (0..max_rows)
        .map(|i| {
            (0..max_cols)
                .map(|j| {
                    let value_1 = area_1
                        .get(i % area_1.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_2 = area_2
                        .get(i % area_2.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_3 = area_3
                        .get(i % area_3.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    // Apply the operation
                    operation(value_1, value_2, value_3)
                        .map(Value::F64)
                        .map_err(|e| format!("{function_name}: {e}").into())
                })
                .collect::<Result<Vec<_>, _>>() // Specify the inner result type for the row
        })
        .collect::<Result<Vec<_>, _>>(); // Specify the outer result type for the matrix

    let result = result?;

    Ok(Value::AreaValue(result))
}

pub(crate) fn process_area_float_bool_to_float<F>(
    values_1: Value,
    values_2: Value,
    value_format: &ValueFormat,
    function_name: &str,
    operation: F,
) -> Result<Value, Box<dyn Error + Send + Sync>>
where
    F: Fn(f64, bool) -> Result<f64, Box<dyn Error + Send + Sync>>,
{
    if [&values_1, &values_2].into_iter().any(is_array) {
        let one_by_one: &dyn Fn(f64, bool) -> Calculated<f64> = &operation;
        return map_args(
            [as_row(values_1), as_row(values_2)],
            |[values_1, values_2]| {
                process_area_float_bool_to_float(
                    values_1,
                    values_2,
                    value_format,
                    function_name,
                    one_by_one,
                )
                .and_then(cell_of)
            },
        );
    }

    // Convert the inputs into appropriate matrices
    let area_1 = values_1.area_of_f64(value_format)?;
    let area_2 = values_2.area_of_bool(value_format)?;

    // Determine the maximum dimensions across inputs
    let max_rows = area_1.len().max(area_2.len());

    let max_cols = area_1
        .first()
        .map_or(0, |row| row.len())
        .max(area_2.first().map_or(0, |row| row.len()));

    // Compute the result matrix
    let result: Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> = (0..max_rows)
        .map(|i| {
            (0..max_cols)
                .map(|j| {
                    let value_1 = area_1
                        .get(i % area_1.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or_default();

                    let value_2 = area_2
                        .get(i % area_2.len())
                        .and_then(|row| row.get(j % row.len()))
                        .copied()
                        .unwrap_or(false);

                    // Apply the operation
                    operation(value_1, value_2)
                        .map(Value::F64)
                        .map_err(|e| format!("{function_name}: {e}").into())
                })
                .collect::<Result<Vec<_>, _>>() // Specify the inner result type for the row
        })
        .collect::<Result<Vec<_>, _>>(); // Specify the outer result type for the matrix

    let result = result?;

    Ok(Value::AreaValue(result))
}

#[cfg(test)]
mod map_cells_tests {
    use super::*;
    use crate::arithmetic_base::{mround, round, round_down, round_up};
    use crate::excel_error::ExcelError;

    fn f(values: &[f64]) -> Vec<Value> {
        values.iter().map(|v| Value::F64(*v)).collect()
    }

    #[test]
    fn single_values_are_unchanged() {
        let format = ValueFormat::default();
        assert_eq!(
            round(Value::F64(2.345), Value::I32(2), &format).unwrap(),
            Value::F64(2.35)
        );
        assert!(round(Value::String("x".into()), Value::I32(2), &format).is_err());
    }

    #[test]
    fn a_column_area_keeps_its_shape() {
        let format = ValueFormat::default();
        let column = Value::AreaValue(vec![f(&[0.2051]), f(&[0.8349])]);
        assert_eq!(
            round(column, Value::I32(2), &format).unwrap(),
            Value::AreaValue(vec![f(&[0.21]), f(&[0.83])])
        );
    }

    #[test]
    fn lists_stay_lists_and_pair_up() {
        let format = ValueFormat::default();
        assert_eq!(
            round(
                Value::VecValue(f(&[1.234, 5.678])),
                Value::VecValue(vec![Value::I32(1), Value::I32(2)]),
                &format
            )
            .unwrap(),
            Value::VecValue(f(&[1.2, 5.68]))
        );
        assert_eq!(
            round_up(Value::VecValue(f(&[1.21])), Value::I32(1), &format).unwrap(),
            Value::VecValue(f(&[1.3]))
        );
        assert_eq!(
            round_down(Value::VecValue(f(&[1.29])), Value::I32(1), &format).unwrap(),
            Value::VecValue(f(&[1.2]))
        );
        assert_eq!(
            mround(Value::VecValue(f(&[7.0])), Value::F64(5.0), &format).unwrap(),
            Value::VecValue(f(&[5.0]))
        );
    }

    #[test]
    fn a_bad_cell_gives_an_error_in_that_cell_only() {
        let format = ValueFormat::default();
        let values = Value::VecValue(vec![
            Value::Error(ExcelError::Div0),
            Value::String("x".into()),
            Value::F64(1.26),
        ]);
        assert_eq!(
            round(values, Value::I32(1), &format).unwrap(),
            Value::VecValue(vec![
                Value::Error(ExcelError::Div0),
                Value::Error(ExcelError::Value),
                Value::F64(1.3)
            ])
        );
    }

    #[test]
    fn a_row_and_a_column_spread_to_a_grid_and_past_the_end_is_na() {
        let column = Value::AreaValue(vec![f(&[1.0]), f(&[2.0])]);
        let row = Value::AreaValue(vec![f(&[10.0, 20.0])]);
        let add = |args: Vec<Value>| -> Result<Value, Box<dyn Error + Send + Sync>> {
            Ok(Value::F64(
                args[0].f64(&ValueFormat::default())? + args[1].f64(&ValueFormat::default())?,
            ))
        };
        assert_eq!(
            map_cells(vec![column, row], add).unwrap(),
            Value::AreaValue(vec![f(&[11.0, 21.0]), f(&[12.0, 22.0])])
        );
        let two = Value::AreaValue(vec![f(&[1.0]), f(&[2.0])]);
        let three = Value::AreaValue(vec![f(&[1.0]), f(&[2.0]), f(&[3.0])]);
        assert_eq!(
            map_cells(vec![two, three], add).unwrap(),
            Value::AreaValue(vec![
                f(&[2.0]),
                f(&[4.0]),
                vec![Value::Error(ExcelError::Na)]
            ])
        );
    }

    /// Excel's results for `{5,3,9}` in A1:A3.
    #[test]
    fn an_array_where_one_value_is_taken_gives_a_result_for_each() {
        use crate::{condition_base::*, lookup_reference_base::*, statistical_base::*};
        let format = crate::value_format::ValueFormat::default();
        let row = |cells: Vec<Value>| Value::AreaValue(vec![cells]);
        let ints = |values: &[i32]| row(values.iter().map(|v| Value::I32(*v)).collect());
        let floats = |values: &[f64]| row(values.iter().map(|v| Value::F64(*v)).collect());
        let list = || Value::VecValue([5.0, 3.0, 9.0].map(Value::F64).to_vec());
        let none = || Value::None;

        assert_eq!(
            large(list(), ints(&[1, 2]), false, &format).unwrap(),
            floats(&[9.0, 5.0])
        );
        assert_eq!(
            small(list(), ints(&[1, 2]), false, &format).unwrap(),
            floats(&[3.0, 5.0])
        );
        // One cell is one value, whatever holds it.
        assert_eq!(
            large(list(), ints(&[2]), false, &format).unwrap(),
            Value::F64(5.0)
        );
        assert_eq!(
            rank_eq(ints(&[5, 9]), list(), none(), false, &format).unwrap(),
            ints(&[2, 1])
        );
        assert_eq!(
            match_array(ints(&[9, 5]), list(), Value::I32(0), &format).unwrap(),
            ints(&[3, 1])
        );
        assert_eq!(
            index_array(list(), ints(&[1, 3]), none(), &format).unwrap(),
            floats(&[5.0, 9.0])
        );
        let find = crate::text_base::find(
            row(["b", "x"].map(|t| Value::String(t.to_string())).to_vec()),
            Value::String("abc".to_string()),
            none(),
            &format,
        );
        assert_eq!(
            find.unwrap(),
            row(vec![Value::I32(2), Value::Error(ExcelError::Value)])
        );
        // =MOD({5,6},{3;4})
        let column = Value::AreaValue(vec![vec![Value::I32(3)], vec![Value::I32(4)]]);
        let Value::AreaValue(left) =
            crate::array_base::excel_mod(ints(&[5, 6]), column, &format).unwrap()
        else {
            panic!("not an area")
        };
        let left: Vec<f64> = left
            .iter()
            .flatten()
            .map(|v| v.f64(&format).unwrap())
            .collect();
        assert_eq!(left, [2.0, 0.0, 1.0, 2.0]);

        // =SUMIFS(A1:A3,A1:A3,{5,9}) and with a second condition in a column.
        let pairs = |condition: Value| Value::VecValue(vec![list(), condition]);
        assert_eq!(
            sum_ifs(list(), pairs(ints(&[5, 9])), false, &format).unwrap(),
            floats(&[5.0, 9.0])
        );
        assert_eq!(
            max_ifs(list(), pairs(ints(&[5, 9])), false, &format).unwrap(),
            floats(&[5.0, 9.0])
        );
        assert_eq!(
            count_ifs(pairs(ints(&[5, 7])), &format).unwrap(),
            ints(&[1, 0])
        );
        let below = |text: &str| vec![Value::String(text.to_string())];
        let both = vec![
            list(),
            ints(&[5, 9]),
            list(),
            Value::AreaValue(vec![below(">0"), below("<6")]),
        ];
        let sums = sum_ifs(list(), Value::VecValue(both), false, &format).unwrap();
        assert_eq!(
            sums,
            Value::AreaValue(vec![
                vec![Value::F64(5.0), Value::F64(9.0)],
                vec![Value::F64(5.0), Value::F64(0.0)]
            ])
        );
    }

    #[test]
    fn map_args_gives_a_result_for_each_cell_and_keeps_errors_in_their_cells() {
        let format = crate::value_format::ValueFormat::default();
        let list =
            |values: &[f64]| Value::VecValue(values.iter().map(|v| Value::F64(*v)).collect());
        // =CEILING({2,3,5},2)
        let up = crate::arithmetic_base::ceiling(list(&[2.0, 3.0, 5.0]), Value::I32(2), &format);
        assert_eq!(up.unwrap(), list(&[2.0, 4.0, 6.0]));
        // =COMBIN(6,{2,7}): the second is #NUM!, the first is not lost.
        let Value::VecValue(ways) =
            crate::arithmetic_base::combin(Value::I32(6), list(&[2.0, 7.0]), &format).unwrap()
        else {
            panic!("not a list")
        };
        assert_eq!(ways[0], Value::F64(15.0));
        assert!(matches!(ways[1], Value::Error(_)));
        // =COUNTIF({2,3,5},{2,4}) counts for each condition, over the whole range.
        let counts =
            crate::condition_base::count_if(list(&[2.0, 3.0, 5.0]), list(&[2.0, 4.0]), &format);
        assert_eq!(
            counts.unwrap(),
            Value::VecValue(vec![Value::I32(1), Value::I32(0)])
        );
        // One value is one result, and its error is the call's.
        assert_eq!(
            crate::arithmetic_base::combin(Value::I32(6), Value::I32(2), &format).unwrap(),
            Value::F64(15.0)
        );
        assert!(crate::arithmetic_base::combin(Value::I32(6), Value::I32(7), &format).is_err());
    }
}
