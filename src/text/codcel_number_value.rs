// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::text::typed_number::typed_number;
use std::error::Error;

/// Excel-compatible `NUMBERVALUE` that converts text to a number in a locale-independent way.
/// - `text`: the text representing a number. It can have a currency symbol, percent signs, and
///   brackets or a sign. Spaces in it are left out.
/// - `decimal_separator`: the character used as the decimal separator in the text.
/// - `group_separator`: the character used as the thousands/grouping separator in the text.
///   Returns the numeric value parsed from the text, 0 for an empty text.
///   Returns an error if the decimal and group separators are the same or if the text
///   cannot be converted to a valid number.
pub fn codcel_number_value<S: AsRef<str>>(
    text: S,
    decimal_separator: S,
    group_separator: S,
) -> Result<f64, Box<dyn Error + Send + Sync>> {
    // Excel reads only the first character of each separator.
    let first = |separator: S| -> String { separator.as_ref().chars().take(1).collect() };
    let decimal_separator = first(decimal_separator);
    let group_separator = first(group_separator);
    if decimal_separator == group_separator {
        return Err("NUMBERVALUE: Decimal and group separators must be different.".into());
    }

    let text = text.as_ref();
    let without_spaces: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    if without_spaces.is_empty() {
        return Ok(0.0);
    }
    typed_number(&without_spaces, &decimal_separator, &group_separator, "", false).ok_or_else(|| {
        format!("#VALUE! NUMBERVALUE: Unable to convert '{text}' to a number with the given separators.")
            .into()
    })
}

/// Vector variant of `NUMBERVALUE` that accepts a vector of exactly 3 inputs.
/// - `inputs`: a vector containing [text, decimal_separator, group_separator].
///   Returns the numeric value or an error if not exactly 3 inputs are provided.
pub fn codcel_number_value_vec<S: AsRef<str>>(
    inputs: Vec<S>,
) -> Result<f64, Box<dyn Error + Send + Sync>> {
    if inputs.len() != 3 {
        return Err("NUMBERVALUE: Expected 3 inputs".into());
    }
    codcel_number_value(inputs[0].as_ref(), inputs[1].as_ref(), inputs[2].as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_number_value_basic() {
        // =NUMBERVALUE("1,234.56", ".", ",") in US format
        // =NUMBERVALUE("1,234.56"; "."; ",") in German format
        let result = codcel_number_value("1,234.56", ".", ",").unwrap();
        println!("{result}");
        assert!((result - 1234.56).abs() < 0.0001);
    }

    #[test]
    fn a_typed_space_groups_where_the_separator_is_a_no_break_one() {
        for group in ["\u{a0}", "\u{202f}"] {
            for text in ["1 234,56", "1\u{a0}234,56", "1\u{202f}234,56"] {
                assert_eq!(codcel_number_value(text, ",", group).unwrap(), 1234.56);
            }
        }
        // Excel leaves out any space, also where it is not the separator.
        assert_eq!(codcel_number_value("1 234,56", ",", ".").unwrap(), 1234.56);
        assert_eq!(codcel_number_value(" ", ",", ".").unwrap(), 0.0);
    }

    #[test]
    fn test_number_value_different_separators() {
        // =NUMBERVALUE("1.234,56", ",", ".") in US format
        // =NUMBERVALUE("1.234,56"; ","; ".") in German format
        let result = codcel_number_value("1.234,56", ",", ".").unwrap();
        println!("{result}");
        assert!((result - 1234.56).abs() < 0.0001);
    }

    #[test]
    fn test_number_value_with_currency_symbol() {
        // =NUMBERVALUE("$1,234.56", ".", ",") in US format
        // =NUMBERVALUE("$1,234.56"; "."; ",") in German format
        let result = codcel_number_value("$1,234.56", ".", ",").unwrap();
        println!("{result}");
        assert!((result - 1234.56).abs() < 0.0001);
    }

    #[test]
    fn test_number_value_negative() {
        // =NUMBERVALUE("-1,234.56", ".", ",") in US format
        // =NUMBERVALUE("-1,234.56"; "."; ",") in German format
        let result = codcel_number_value("-1,234.56", ".", ",").unwrap();
        println!("{result}");
        assert!((result + 1234.56).abs() < 0.0001);
    }

    #[test]
    fn test_number_value_no_separators() {
        // =NUMBERVALUE("1234.56", ".", ",") in US format
        // =NUMBERVALUE("1234.56"; "."; ",") in German format
        let result = codcel_number_value("1234.56", ".", ",").unwrap();
        println!("{result}");
        assert!((result - 1234.56).abs() < 0.0001);
    }

    #[test]
    fn test_number_value_same_separators() {
        // This should return an error
        let result = codcel_number_value("1,234.56", ",", ",");
        assert!(result.is_err());
    }

    #[test]
    fn test_number_value_invalid_number() {
        // This should return an error
        let result = codcel_number_value("not a number", ".", ",");
        assert!(result.is_err());
    }
}
