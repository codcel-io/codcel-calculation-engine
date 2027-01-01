// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::excel_error::error_type;
use crate::number_text::number_to_text;
use crate::value::Value;
use crate::value_format::ValueFormat;
use std::error::Error;

/// Excel-compatible `VALUETOTEXT` that converts a value to text.
/// - `value`: the value to convert to text. An error is written too: `#N/A`.
/// - `strict`: whether text is written in quotes, with those in it doubled (`"Hello"`).
/// - `value_format`: locale settings for formatting the value.
///   Returns the text representation of the value.
pub fn codcel_value_to_text(
    value: &Value,
    strict: bool,
    value_format: &ValueFormat,
) -> Result<String, Box<dyn Error + Send + Sync>> {
    if let Some(error) = error_type(value) {
        return Ok(error.display().to_string());
    }
    if value.is_none() {
        return Ok(String::new());
    }
    if value.is_datetime() || value.is_time() {
        let text = number_to_text(value.f64(value_format)?);
        return Ok(text.replace('.', &value_format.decimal_separator));
    }
    let text = value.string(value_format)?;
    Ok(if strict && value.is_string() {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text
    })
}

/// The `format` argument of `VALUETOTEXT` and `ARRAYTOTEXT`: 0 or nothing for the values alone, and 1
/// for strict.
pub(crate) fn is_strict(
    format: &Value,
    value_format: &ValueFormat,
) -> Result<bool, Box<dyn Error + Send + Sync>> {
    if format.is_none() {
        return Ok(false);
    }
    match format.f64(value_format)?.floor() {
        0.0 => Ok(false),
        1.0 => Ok(true),
        _ => Err("#VALUE! The format must be 0 or 1".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::excel_error::ExcelError;
    use crate::value::string;

    /// Excel: `=VALUETOTEXT(A1)` and `=VALUETOTEXT(A1,1)`.
    #[test]
    fn only_text_is_quoted_when_strict() {
        let format = ValueFormat::default();
        for (value, plain, strict) in [
            (
                Value::F64(1.0 / 3.0),
                "0.333333333333333",
                "0.333333333333333",
            ),
            (Value::I32(123), "123", "123"),
            (Value::Bool(true), "TRUE", "TRUE"),
            (Value::None, "", ""),
            (string("a\"b".to_string()), "a\"b", "\"a\"\"b\""),
            (string("7".to_string()), "7", "\"7\""),
            (Value::Error(ExcelError::Na), "#N/A", "#N/A"),
        ] {
            assert_eq!(codcel_value_to_text(&value, false, &format).unwrap(), plain);
            assert_eq!(codcel_value_to_text(&value, true, &format).unwrap(), strict);
        }
    }

    #[test]
    fn the_format_is_0_or_1() {
        let strict = |format: f64| is_strict(&Value::F64(format), &ValueFormat::default());
        assert!(!strict(0.0).unwrap());
        assert!(strict(1.7).unwrap());
        assert!(strict(2.0).is_err());
        assert!(strict(-1.0).is_err());
    }
}
