// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::value::Value;
use crate::value_format::ValueFormat;
use std::error::Error;

/// The `places` of `DEC2BIN` and the like. A logical value is no number to them.
pub(crate) fn places_of(
    places: Value,
    value_format: &ValueFormat,
) -> Result<Option<i32>, Box<dyn Error + Send + Sync>> {
    match places {
        Value::Bool(_) => Err("#VALUE! The places are a logical value".into()),
        places => places.option_i32(value_format),
    }
}

/// `digits` with zeros in front up to `places`, 1 to 10. A negative number has all of its digits
/// whatever `places` is.
pub(crate) fn with_places(
    digits: String,
    is_negative: bool,
    places: Option<i32>,
    function: &str,
) -> Result<String, Box<dyn Error + Send + Sync>> {
    let Some(places) = places else {
        return Ok(digits);
    };
    if !(1..=10).contains(&places) {
        return Err(format!("#NUM! {function}: Places must be between 1 and 10").into());
    }
    let places = places as usize;
    if digits.len() > places && !is_negative {
        return Err(format!("#NUM! {function}: The number needs more places").into());
    }
    Ok(format!("{digits:0>places$}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Excel's results.
    #[test]
    fn places_are_one_to_ten() {
        let padded = |digits: &str, is_negative, places| {
            with_places(digits.to_string(), is_negative, places, "DEC2BIN").ok()
        };
        assert_eq!(padded("101", false, None).as_deref(), Some("101"));
        assert_eq!(
            padded("101", false, Some(10)).as_deref(),
            Some("0000000101")
        );
        assert_eq!(
            padded("1111111011", true, Some(1)).as_deref(),
            Some("1111111011")
        );
        for places in [-1, 0, 2, 11, 100] {
            assert_eq!(padded("101", false, Some(places)), None, "{places}");
        }
    }
}
