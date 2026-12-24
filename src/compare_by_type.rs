// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

//! Comparisons that do not convert a value to the type of the other, for cells of different types.
//!
//! The comparisons of [`condition_base`](crate::condition_base) convert, so there `TRUE=7` is true. As
//! in Excel, these order any number before any text and any text before `FALSE` and `TRUE`, ignore the
//! case of text, and read a blank cell as 0, `""` or `FALSE`, whichever the other value is.

use crate::excel_error::{err_to_box, ExcelError};
use crate::lookup_and_reference::codcel_x_match::{lookup_order, rank};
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

/// Compares two values, a range with a value cell by cell, or two ranges of one size.
fn compare(
    lhs: &Value,
    rhs: &Value,
    holds: fn(Ordering) -> bool,
    format: &ValueFormat,
) -> Compared {
    match (cells(lhs), cells(rhs)) {
        (Some(lhs), Some(rhs)) => {
            if lhs.len() != rhs.len() {
                return Err(err_to_box(ExcelError::Value));
            }
            let rows = lhs.iter().zip(&rhs).map(|(lhs, rhs)| {
                if lhs.len() != rhs.len() {
                    return Err(err_to_box(ExcelError::Value));
                }
                let row = lhs.iter().zip(*rhs);
                row.map(|(lhs, rhs)| compare(lhs, rhs, holds, format))
                    .collect()
            });
            Ok(Value::AreaValue(rows.collect::<Result<_, _>>()?))
        }
        (Some(lhs), None) => each(&lhs, |cell| compare(cell, rhs, holds, format)),
        (None, Some(rhs)) => each(&rhs, |cell| compare(lhs, cell, holds, format)),
        (None, None) => Ok(Value::Bool(holds(order(lhs, rhs, format)?))),
    }
}

fn each(rows: &[&[Value]], compared: impl Fn(&Value) -> Compared) -> Compared {
    let rows = rows.iter().map(|row| row.iter().map(&compared).collect());
    Ok(Value::AreaValue(rows.collect::<Result<_, _>>()?))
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
    lookup_order(&lhs, &rhs).ok_or_else(|| err_to_box(ExcelError::Value))
}

/// The value of one cell, a date or a time as its number. An error in it is the result.
fn cell(value: &Value, format: &ValueFormat) -> Compared {
    match value.to_single_value() {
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
    fn two_ranges_are_compared_cell_by_cell() {
        let f = ValueFormat::default();
        let numbers = column([3.0, 6.0, 9.0, 0.0, 15.0].map(Value::F64).to_vec());
        let over = greater_than_by_type(mixed(), numbers, &f);
        assert_eq!(booleans(over), [true, true, true, false, true]);
        assert!(equals_by_type(mixed(), column(vec![Value::None; 2]), &f).is_err());
    }

    #[test]
    fn an_error_is_the_result() {
        let f = ValueFormat::default();
        let error = equals_by_type(Value::Error(ExcelError::Div0), Value::I32(1), &f).unwrap_err();
        assert_eq!(ExcelError::from_err(error.as_ref()), ExcelError::Div0);
    }
}
