// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

//! The comparison operators of Excel, which do not convert a value to the type of the other.
//!
//! The comparisons of [`condition_base`](crate::condition_base) convert, so there `TRUE=7` is true. As
//! in Excel, these order any number before any text and any text before `FALSE` and `TRUE`, ignore the
//! case of text, compare numbers to 15 digits (`0.1+0.2=0.3`), have no wildcards, and read a blank
//! cell as 0, `""` or `FALSE`, whichever the other value is.
//!
//! Arrays are compared as [`map_cells`](crate::area) pairs them: `{1;2}={1,2}` is two rows of two.
//! An error in one cell is the result of that cell only.

use crate::area::{is_several, map_args};
use crate::excel_error::{err_to_box, ExcelError};
use crate::lookup_and_reference::codcel_x_match::{lookup_order, rank};
use crate::to_f64::number_in;
use crate::value::Value;
use crate::value_format::ValueFormat;
use std::cmp::Ordering;
use std::error::Error;

type Compared = Result<Value, Box<dyn Error + Send + Sync>>;

pub fn equals_by_type(lhs: Value, rhs: Value, value_format: &ValueFormat) -> Compared {
    compare(&lhs, &rhs, Ordering::is_eq, value_format)
}

pub fn not_equal_by_type(lhs: Value, rhs: Value, value_format: &ValueFormat) -> Compared {
    compare(&lhs, &rhs, Ordering::is_ne, value_format)
}

pub fn greater_than_by_type(lhs: Value, rhs: Value, value_format: &ValueFormat) -> Compared {
    compare(&lhs, &rhs, Ordering::is_gt, value_format)
}

pub fn less_than_by_type(lhs: Value, rhs: Value, value_format: &ValueFormat) -> Compared {
    compare(&lhs, &rhs, Ordering::is_lt, value_format)
}

pub fn greater_than_or_equal_by_type(
    lhs: Value,
    rhs: Value,
    value_format: &ValueFormat,
) -> Compared {
    compare(&lhs, &rhs, Ordering::is_ge, value_format)
}

pub fn less_than_or_equal_by_type(lhs: Value, rhs: Value, value_format: &ValueFormat) -> Compared {
    compare(&lhs, &rhs, Ordering::is_le, value_format)
}

/// A comparison of ranges whose cells can change: `by_type` when a column of either has cells of
/// different types at that moment, and `converting` when none has. Either way the ranges are compared
/// cell by cell, and a blank cell is 0, `""` or `FALSE`, whichever the other value is.
pub fn as_columns_are(
    by_type: impl Fn(Value, Value, &ValueFormat) -> Compared,
    converting: impl Fn(Value, Value, &ValueFormat) -> Compared,
) -> impl Fn(Value, Value, &ValueFormat) -> Compared {
    move |lhs, rhs, value_format| {
        let is_mixed = has_mixed_column(&lhs) || has_mixed_column(&rhs);
        pairs(&lhs, &rhs, &|lhs, rhs| {
            let (lhs, rhs) = (lhs.to_single_value(), rhs.to_single_value());
            if is_mixed || lhs.is_none() || rhs.is_none() {
                by_type(lhs, rhs, value_format)
            } else {
                converting(lhs, rhs, value_format)
            }
        })
    }
}

/// Whether a column has numbers or booleans and also cells of another type. Text that is a number
/// counts as one, as it does where a column's type is found from its saved cells.
fn has_mixed_column(value: &Value) -> bool {
    let Some(rows) = cells(value) else {
        return false;
    };
    let columns = rows.iter().map(|row| row.len()).max().unwrap_or(0);
    (0..columns).any(|column| {
        let (mut typed, mut numbers, mut booleans, mut text) = (false, false, false, false);
        for cell in rows.iter().filter_map(|row| row.get(column)) {
            let cell = cell.to_single_value();
            match (rank(&cell), &cell) {
                (Some(0), _) => (typed, numbers) = (true, true),
                (Some(2), _) => (typed, booleans) = (true, true),
                (Some(1), Value::String(written)) => match written.to_lowercase().as_str() {
                    "" => {}
                    "true" | "false" => booleans = true,
                    written if number_in(written).is_ok() => numbers = true,
                    _ => text = true,
                },
                _ => {}
            }
        }
        typed && (text || (numbers && booleans))
    })
}

fn compare(
    lhs: &Value,
    rhs: &Value,
    holds: fn(Ordering) -> bool,
    format: &ValueFormat,
) -> Compared {
    pairs(lhs, rhs, &|lhs, rhs| {
        Ok(Value::Bool(holds(order(lhs, rhs, format)?)))
    })
}

/// `compared` of two values, or of each pair of cells where either is an array.
fn pairs(lhs: &Value, rhs: &Value, compared: &dyn Fn(&Value, &Value) -> Compared) -> Compared {
    if !is_several(lhs) && !is_several(rhs) {
        return compared(lhs, rhs);
    }
    // One cell is its value, not an array of one.
    let argument = |value: &Value| {
        if is_several(value) {
            value.clone()
        } else {
            value.to_single_value()
        }
    };
    map_args([argument(lhs), argument(rhs)], |[lhs, rhs]| {
        compared(&lhs, &rhs)
    })
}

/// The rows of a range of more than one cell.
fn cells(value: &Value) -> Option<Vec<&[Value]>> {
    match value {
        Value::AreaValue(rows) | Value::OptionAreaValue(Some(rows)) => match rows.as_slice() {
            [row] if row.len() == 1 => None,
            rows => Some(rows.iter().map(Vec::as_slice).collect()),
        },
        Value::VecValue(row) | Value::OptionVecValue(Some(row)) if row.len() != 1 => {
            Some(vec![row.as_slice()])
        }
        _ => None,
    }
}

fn order(
    lhs: &Value,
    rhs: &Value,
    format: &ValueFormat,
) -> Result<Ordering, Box<dyn Error + Send + Sync>> {
    let (lhs, rhs) = (cell(lhs, format)?, cell(rhs, format)?);
    let (lhs, rhs) = match (lhs.is_none(), rhs.is_none()) {
        (true, true) => return Ok(Ordering::Equal),
        (true, false) => (blank_next_to(&rhs), rhs),
        (false, true) => {
            let blank = blank_next_to(&lhs);
            (lhs, blank)
        }
        (false, false) => (lhs, rhs),
    };
    if let (Value::F64(lhs), Value::F64(rhs)) = (&lhs, &rhs) {
        if same_to_15_digits(*lhs, *rhs) {
            return Ok(Ordering::Equal);
        }
    }
    lookup_order(&lhs, &rhs).ok_or_else(|| err_to_box(ExcelError::Value))
}

/// Whether two numbers are the same to the 15 digits that Excel compares.
fn same_to_15_digits(lhs: f64, rhs: f64) -> bool {
    // Only near neighbours need to be written out.
    lhs == rhs
        || ((lhs - rhs).abs() <= lhs.abs() * 1e-14
            && format!("{lhs:.14e}") == format!("{rhs:.14e}"))
}

/// The value of one cell, a date or a time as its number. An error in it is the result.
fn cell(value: &Value, format: &ValueFormat) -> Compared {
    match value.to_single_value() {
        // `NA()`
        Value::F64(number) | Value::OptionF64(Some(number)) if number.is_nan() => {
            Err(err_to_box(ExcelError::Na))
        }
        Value::Error(error) => Err(err_to_box(error)),
        value if value.is_none() => Ok(Value::None),
        value if rank(&value) == Some(0) => value.f64(format).map(Value::F64),
        value => Ok(value),
    }
}

fn blank_next_to(other: &Value) -> Value {
    match rank(other) {
        Some(1) => Value::String(String::new()),
        Some(2) => Value::Bool(false),
        _ => Value::F64(0.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(text: &str) -> Value {
        Value::String(text.to_string())
    }

    fn column(cells: Vec<Value>) -> Value {
        Value::AreaValue(cells.into_iter().map(|cell| vec![cell]).collect())
    }

    fn mixed() -> Value {
        column(vec![
            Value::F64(7.0),
            text("x"),
            Value::Bool(true),
            Value::None,
            text("7"),
        ])
    }

    fn booleans(value: Compared) -> Vec<bool> {
        let cells = value.unwrap().into_flattened_vec_value().unwrap();
        cells
            .iter()
            .map(|cell| matches!(cell, Value::Bool(true)))
            .collect()
    }

    #[test]
    fn a_value_is_not_converted_to_the_type_of_the_other() {
        let f = ValueFormat::default();
        let seven = || Value::I32(7);
        let t = true;
        let n = false;
        assert_eq!(
            booleans(equals_by_type(mixed(), seven(), &f)),
            [t, n, n, n, n]
        );
        assert_eq!(
            booleans(not_equal_by_type(mixed(), seven(), &f)),
            [n, t, t, t, t]
        );
        assert_eq!(
            booleans(greater_than_by_type(mixed(), seven(), &f)),
            [n, t, t, n, t]
        );
        assert_eq!(
            booleans(less_than_or_equal_by_type(mixed(), seven(), &f)),
            [t, n, n, t, n]
        );
        // The value first
        assert_eq!(
            booleans(less_than_by_type(seven(), mixed(), &f)),
            [n, t, t, n, t]
        );
        assert_eq!(
            booleans(equals_by_type(mixed(), text("X"), &f)),
            [n, t, n, n, n]
        );
        assert_eq!(
            booleans(equals_by_type(mixed(), text(""), &f)),
            [n, n, n, t, n]
        );
        assert_eq!(
            booleans(equals_by_type(mixed(), Value::Bool(true), &f)),
            [n, n, t, n, n]
        );
        assert_eq!(
            booleans(greater_than_or_equal_by_type(
                mixed(),
                Value::Bool(false),
                &f
            )),
            [n, n, t, t, n]
        );
        // A whole number is not one of the same digits before the point.
        assert_eq!(
            booleans(less_than_by_type(seven(), Value::F64(7.5), &f)),
            [t]
        );
    }

    #[test]
    fn a_column_that_can_change_is_compared_as_its_cells_are_now() {
        let f = ValueFormat::default();
        let equals = as_columns_are(equals_by_type, crate::condition_base::equals);
        let seven = || Value::I32(7);
        assert_eq!(
            booleans(equals(mixed(), seven(), &f)),
            [true, false, false, false, false]
        );
        let numbers = || column(vec![Value::F64(7.0), text("7"), Value::None]);
        assert!(!has_mixed_column(&numbers()));
        assert_eq!(
            booleans(equals(numbers(), seven(), &f)),
            [true, true, false]
        );
        // A blank is 0, the value can come first, and two columns are compared row by row.
        assert_eq!(
            booleans(equals(numbers(), Value::I32(0), &f)),
            [false, false, true]
        );
        let under = as_columns_are(less_than_by_type, crate::condition_base::less_than);
        assert_eq!(
            booleans(under(Value::I32(1), numbers(), &f)),
            [true, true, false]
        );
        assert_eq!(booleans(equals(numbers(), numbers(), &f)), [true; 3]);
        for (cells, is_mixed) in [
            (vec![Value::F64(1.0), text("x")], true),
            (vec![Value::F64(1.0), Value::Bool(true)], true),
            (vec![Value::Bool(true), text("x")], true),
            (vec![Value::Bool(true), Value::None], false),
            (vec![text("1"), text("x")], false),
        ] {
            assert_eq!(
                has_mixed_column(&column(cells.clone())),
                is_mixed,
                "{cells:?}"
            );
        }
        assert!(!has_mixed_column(&seven()));
        // One type in each column
        let beside = Value::AreaValue(vec![vec![seven(), text("x")], vec![seven(), text("y")]]);
        assert!(!has_mixed_column(&beside));
    }

    #[test]
    fn two_ranges_are_compared_cell_by_cell() {
        let f = ValueFormat::default();
        let numbers = column([3.0, 6.0, 9.0, 0.0, 15.0].map(Value::F64).to_vec());
        let over = greater_than_by_type(mixed(), numbers, &f);
        assert_eq!(booleans(over), [true, true, true, false, true]);
        // A cell with none beside it is #N/A.
        let shorter = equals_by_type(
            column(vec![Value::I32(1); 3]),
            column(vec![Value::I32(1); 2]),
            &f,
        );
        let missing = Value::Error(ExcelError::Na);
        assert_eq!(
            shorter.unwrap(),
            column(vec![Value::Bool(true), Value::Bool(true), missing])
        );
        // ={1;2}={1,2}
        let across = Value::AreaValue(vec![vec![Value::I32(1), Value::I32(2)]]);
        let grid = equals_by_type(column(vec![Value::I32(1), Value::I32(2)]), across, &f);
        assert_eq!(booleans(grid), [true, false, false, true]);
    }

    #[test]
    fn an_error_is_the_result() {
        let f = ValueFormat::default();
        let error = equals_by_type(Value::Error(ExcelError::Div0), Value::I32(1), &f).unwrap_err();
        assert_eq!(ExcelError::from_err(error.as_ref()), ExcelError::Div0);
        let missing = equals_by_type(Value::F64(f64::NAN), Value::I32(1), &f).unwrap_err();
        assert_eq!(ExcelError::from_err(missing.as_ref()), ExcelError::Na);
        // In an array it is the result of its cell.
        let cells = column(vec![Value::Error(ExcelError::Div0), Value::I32(1)]);
        let compared = equals_by_type(cells, Value::I32(1), &f).unwrap();
        assert_eq!(
            compared,
            column(vec![Value::Error(ExcelError::Div0), Value::Bool(true)])
        );
    }

    #[test]
    fn numbers_are_compared_to_15_digits() {
        let f = ValueFormat::default();
        let sum = || Value::F64(0.1 + 0.2);
        assert_eq!(booleans(equals_by_type(sum(), Value::F64(0.3), &f)), [true]);
        assert_eq!(
            booleans(greater_than_by_type(sum(), Value::F64(0.3), &f)),
            [false]
        );
        let large = 123_456_789_012_345.0;
        assert_eq!(
            booleans(equals_by_type(
                Value::F64(large + 0.6),
                Value::F64(large),
                &f
            )),
            [false]
        );
        assert_eq!(
            booleans(equals_by_type(Value::F64(0.0), Value::F64(1e-300), &f)),
            [false]
        );
    }
}
