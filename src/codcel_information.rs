// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::area::{process_area_value_to_bool, process_area_value_to_float};
use crate::excel_error::{err_to_box, ExcelError};
use crate::information::codcel_error_type::codcel_error_type;
use crate::information::codcel_is_blank::codcel_is_blank;
use crate::information::codcel_is_even::codcel_is_even;
use crate::information::codcel_is_logical::codcel_is_logical;
use crate::information::codcel_is_non_text::codcel_is_non_text;
use crate::information::codcel_is_number::codcel_is_number;
use crate::information::codcel_is_odd::codcel_is_odd;
use crate::information::codcel_is_omitted::codcel_is_omitted;
use crate::information::codcel_is_text::codcel_is_text;
use crate::information::codcel_iserr::codcel_iserr;
use crate::information::codcel_iserror::codcel_iserror;
use crate::information::codcel_isna::codcel_isna;
use crate::information::codcel_n::codcel_n;
use crate::information::codcel_type::codcel_type;
use crate::value::Value;
use crate::value_format::ValueFormat;
use std::error::Error;

/// Raises the Excel error whose `ERROR.TYPE` number is `code` (1 `#NULL!`, 2 `#DIV/0!`,
/// 3 `#VALUE!`, 4 `#REF!`, 5 `#NAME?`, 6 `#NUM!`, 7 `#N/A`, 9 `#SPILL!`, 14 `#CALC!`).
///
/// Not an Excel function: it is the transpiler's `CODCEL.ERROR`, standing in for an error value
/// typed into a cell (`#NAME?`), which a formula cannot otherwise write. An unknown code is
/// `#VALUE!`.
pub fn codcel_error(
    code: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let code = code.f64(value_format)?;
    Err(err_to_box(
        ExcelError::from_type_code(code).unwrap_or(ExcelError::Value),
    ))
}

/// The place that an address in text stands for, in the style of `A1`: with `part` 1 and 2 the row and column of a
/// cell, with 3 to 6 the first row and column and the last ones of a range or a cell (`B:B` has every row), and with
/// 7 the number of a column's letters. `#REF!` for any other text.
///
/// Not an Excel function: it is the transpiler's `CODCEL.PLACE`, for an `INDIRECT` of text that is worked out.
pub fn codcel_place(
    text: Value,
    part: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let text = text.string(value_format)?;
    let place = match part.i32(value_format)? {
        part @ (1 | 2) => {
            cell_place(&text).and_then(|(row, column)| [row, column][part as usize - 1])
        }
        7 => cell_place(&text).and_then(|(row, column)| column.filter(|_| row.is_none())),
        part => range_place(&text).and_then(|places| places.get(part as usize - 3).copied()),
    };
    place
        .map(Value::I32)
        .ok_or_else(|| err_to_box(ExcelError::Ref))
}

const LAST_ROW: i32 = 1_048_576;
const LAST_COLUMN: i32 = 16_384;

/// The row and column of `$B$5`, or the one that `5` or `B` has.
fn cell_place(text: &str) -> Option<(Option<i32>, Option<i32>)> {
    let text = text.strip_prefix('$').unwrap_or(text);
    let digits = text.find(|c: char| !c.is_ascii_alphabetic());
    let (letters, row) = text.split_at(digits.unwrap_or(text.len()));
    let row = if letters.is_empty() {
        row
    } else {
        row.strip_prefix('$').unwrap_or(row)
    };
    let column = match letters.len() {
        0 => None,
        1..=3 => Some(letters.bytes().fold(0, |number, letter| {
            number * 26 + i32::from(letter.to_ascii_uppercase() - b'A') + 1
        }))
        .filter(|column| *column <= LAST_COLUMN),
        _ => return None,
    };
    if column.is_none() && !letters.is_empty() {
        return None;
    }
    if row.is_empty() {
        return (digits.is_none() && column.is_some()).then_some((None, column));
    }
    if !row.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let row = row
        .parse()
        .ok()
        .filter(|row| (1..=LAST_ROW).contains(row))?;
    Some((Some(row), column))
}

/// The first row and column and the last ones of `B2:C9`, `B:C`, `2:9` or `B2`.
fn range_place(text: &str) -> Option<[i32; 4]> {
    let (start, end) = text.split_once(':').unwrap_or((text, text));
    let (start, end) = (cell_place(start.trim())?, cell_place(end.trim())?);
    let is_one = !text.contains(':');
    let (rows, columns) = match (start, end) {
        ((Some(r1), Some(c1)), (Some(r2), Some(c2))) => ((r1, r2), (c1, c2)),
        ((Some(r1), None), (Some(r2), None)) if !is_one => ((r1, r2), (1, LAST_COLUMN)),
        ((None, Some(c1)), (None, Some(c2))) if !is_one => ((1, LAST_ROW), (c1, c2)),
        _ => return None,
    };
    Some([
        rows.0.min(rows.1),
        columns.0.min(columns.1),
        rows.0.max(rows.1),
        columns.0.max(columns.1),
    ])
}

pub fn n(value: Value, value_format: &ValueFormat) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_value_to_float(value, value_format, codcel_n)
}

pub fn is_odd(
    value: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    // A list or area gives the result for each cell, not for its first; one value is as before.
    crate::area::map_cells(vec![value], |args| {
        let value = args[0].clone();
        let value = value.f64(value_format)?;
        Ok(Value::Bool(codcel_is_odd(value)?))
    })
}

pub fn is_even(
    value: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    // A list or area gives the result for each cell, not for its first; one value is as before.
    crate::area::map_cells(vec![value], |args| {
        let value = args[0].clone();
        let value = value.f64(value_format)?;
        Ok(Value::Bool(codcel_is_even(value)?))
    })
}

pub fn is_number(
    value: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_value_to_bool(value, value_format, codcel_is_number)
}

pub fn is_logical(
    value: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_value_to_bool(value, value_format, codcel_is_logical)
}

pub fn is_text(
    value: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_value_to_bool(value, value_format, codcel_is_text)
}

pub fn is_non_text(
    value: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_value_to_bool(value, value_format, codcel_is_non_text)
}

pub fn is_blank(
    value: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_value_to_bool(value, value_format, codcel_is_blank)
}

pub fn iserr(
    value: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_value_to_bool(value, value_format, codcel_iserr)
}

pub fn iserror(
    value: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_value_to_bool(value, value_format, codcel_iserror)
}

pub fn is_omitted(
    value: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_value_to_bool(value, value_format, codcel_is_omitted)
}

pub fn excel_type(
    value: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    // An array is 64 in Excel, whatever it holds. A result of one cell is that cell.
    if crate::area::is_several(&value) {
        return Ok(Value::F64(64.0));
    }
    process_area_value_to_float(value, value_format, codcel_type)
}

pub fn isna(
    value: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_value_to_bool(value, value_format, codcel_isna)
}

pub fn error_type(
    value: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_value_to_float(value, value_format, codcel_error_type)
}

#[cfg(test)]
mod codcel_error_tests {
    use super::*;
    use crate::value_format::ValueFormat;

    #[test]
    fn a_place_is_that_of_the_address() {
        let format = ValueFormat::default();
        let place = |text: &str, part: i32| match codcel_place(
            Value::String(text.to_string()),
            Value::I32(part),
            &format,
        ) {
            Ok(value) => value.i32(&format).ok(),
            Err(error) => {
                assert_eq!(
                    ExcelError::from_err(error.as_ref()),
                    ExcelError::Ref,
                    "{text}"
                );
                None
            }
        };
        for (text, parts) in [
            (
                "B5",
                [Some(5), Some(2), Some(5), Some(2), Some(5), Some(2), None],
            ),
            (
                "$xfd$1048576",
                [
                    Some(1_048_576),
                    Some(16_384),
                    Some(1_048_576),
                    Some(16_384),
                    Some(1_048_576),
                    Some(16_384),
                    None,
                ],
            ),
            (
                "C9:$B$2",
                [None, None, Some(2), Some(2), Some(9), Some(3), None],
            ),
            (
                "B:c",
                [None, None, Some(1), Some(2), Some(1_048_576), Some(3), None],
            ),
            (
                "2:$9",
                [None, None, Some(2), Some(1), Some(9), Some(16_384), None],
            ),
            ("aa", [None, Some(27), None, None, None, None, Some(27)]),
        ] {
            let expected = parts.to_vec();
            let found: Vec<_> = (1..=7).map(|part| place(text, part)).collect();
            assert_eq!(found, expected, "{text}");
        }
        for text in [
            "", "5B", "B0", "B1048577", "XFE1", "ABCD1", "B-5", "B5 x", "Jan!B5", "é5", "$", "B$",
            "B2:",
        ] {
            assert_eq!(place(text, 1).or(place(text, 3)), None, "{text}");
        }
    }

    #[test]
    fn codcel_error_raises_the_error_of_its_type_code() {
        let format = ValueFormat::default();
        for (code, expected) in [
            (1.0, ExcelError::Null),
            (5.0, ExcelError::Name),
            (7.0, ExcelError::Na),
            (9.0, ExcelError::Spill),
            (14.0, ExcelError::Calc),
        ] {
            let error = codcel_error(Value::F64(code), &format).unwrap_err();
            assert_eq!(ExcelError::from_err(error.as_ref()), expected);
        }
        let unknown = codcel_error(Value::F64(42.0), &format).unwrap_err();
        assert_eq!(ExcelError::from_err(unknown.as_ref()), ExcelError::Value);
    }
}

#[cfg(test)]
mod is_function_shape_tests {
    use super::*;
    use crate::value_format::ValueFormat;

    #[test]
    fn an_is_function_of_one_value_is_one_value_and_of_an_area_an_area() {
        let format = ValueFormat::default();
        assert_eq!(
            iserror(Value::F64(1.0), &format).unwrap(),
            Value::Bool(false)
        );
        assert_eq!(
            isna(Value::String("x".into()), &format).unwrap(),
            Value::Bool(false)
        );
        let area = Value::AreaValue(vec![vec![
            Value::F64(1.0),
            Value::Error(crate::excel_error::ExcelError::Na),
        ]]);
        assert_eq!(
            iserror(area, &format).unwrap(),
            Value::AreaValue(vec![vec![Value::Bool(false), Value::Bool(true)]])
        );
    }
}
