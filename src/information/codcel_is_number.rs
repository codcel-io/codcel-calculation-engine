// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::value::Value;
use crate::value_format::ValueFormat;
use std::error::Error;

/// Excel-compatible `ISNUMBER` that checks whether a value is numeric.
/// - `value`: the cell value to test.
/// - `_value_format`: unused; retained for signature consistency with other functions.
///
/// Returns `true` if the value is a number, which a date or a time is too, and
/// `false` otherwise: also for a logical value and for a number in text.
pub fn codcel_is_number(
    value: &Value,
    _value_format: &ValueFormat,
) -> Result<bool, Box<dyn Error + Send + Sync>> {
    Ok(value.is_excel_single_number())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{NaiveTime, Utc};

    #[test]
    fn numbers_dates_and_times_are_numbers() {
        let is_number = |value: Value| codcel_is_number(&value, &ValueFormat::default()).unwrap();
        let midnight = NaiveTime::default();
        for value in [
            Value::F64(1.5),
            Value::OptionI32(Some(2)),
            Value::ChronoDateTime(Utc::now()),
            Value::OptionChronoDateTime(Some(Utc::now())),
            Value::Time(midnight),
            Value::OptionTime(Some(midnight)),
        ] {
            assert!(is_number(value.clone()), "{value:?}");
        }
        for value in [
            Value::Bool(true),
            Value::String("5".to_string()),
            Value::OptionF64(None),
            Value::OptionChronoDateTime(None),
            Value::OptionTime(None),
            Value::None,
        ] {
            assert!(!is_number(value.clone()), "{value:?}");
        }
    }
}
