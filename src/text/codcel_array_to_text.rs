// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::text::codcel_value_to_text::codcel_value_to_text;
use crate::value::Value;
use crate::value_format::ValueFormat;
use std::error::Error;

/// Excel-compatible `ARRAYTOTEXT` that converts an array of values to a text string.
/// - `array`: the rows of the array.
/// - `strict`: `false` for the values one after another (`A, B, C, D`), and `true` for an array as a
///   formula has it (`{"A","B";"C","D"}`).
/// - `value_format`: locale settings. Where the comma is the decimal separator, values are parted by
///   `; ` and the columns of a strict array by `\`.
///
///   Returns the text representation of the array.
pub fn codcel_array_to_text(
    array: &[Vec<Value>],
    strict: bool,
    value_format: &ValueFormat,
) -> Result<String, Box<dyn Error + Send + Sync>> {
    let decimal_comma = value_format.decimal_separator == ",";
    let rows = array
        .iter()
        .map(|row| {
            row.iter()
                .map(|cell| codcel_value_to_text(cell, strict, value_format))
                .collect()
        })
        .collect::<Result<Vec<Vec<String>>, _>>()?;
    Ok(if strict {
        let rows: Vec<String> = rows
            .iter()
            .map(|row| row.join(if decimal_comma { "\\" } else { "," }))
            .collect();
        format!("{{{}}}", rows.join(";"))
    } else {
        rows.concat().join(if decimal_comma { "; " } else { ", " })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::excel_error::ExcelError;

    /// Excel: `=ARRAYTOTEXT(A1:C2)` and `=ARRAYTOTEXT(A1:C2,1)`.
    #[test]
    fn an_array_is_written_as_excel_does() {
        let text = |text: &str| Value::String(text.to_string());
        let array = [
            vec![Value::F64(1.5), text("a b"), Value::None],
            vec![Value::Error(ExcelError::Na), text(""), Value::Bool(true)],
        ];
        let format = ValueFormat::default();
        assert_eq!(
            codcel_array_to_text(&array, false, &format).unwrap(),
            "1.5, a b, , #N/A, , TRUE"
        );
        assert_eq!(
            codcel_array_to_text(&array, true, &format).unwrap(),
            "{1.5,\"a b\",;#N/A,\"\",TRUE}"
        );
    }

    #[test]
    fn a_decimal_comma_changes_the_separators() {
        let format = ValueFormat {
            decimal_separator: ",".to_string(),
            ..Default::default()
        };
        let array = [
            vec![Value::F64(1.5), Value::F64(2.0)],
            vec![Value::F64(3.0), Value::F64(4.0)],
        ];
        assert_eq!(
            codcel_array_to_text(&array, false, &format).unwrap(),
            "1,5; 2; 3; 4"
        );
        assert_eq!(
            codcel_array_to_text(&array, true, &format).unwrap(),
            "{1,5\\2;3\\4}"
        );
    }
}
