// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use std::error::Error;

/// Excel-compatible `DECIMAL` that converts a text representation in a given base to a decimal number.
/// - `text`: a text string representing the number in the specified base.
/// - `radix`: the base of the number (2–36).
///
/// Returns the decimal integer or an error for invalid radix or unparseable text.
pub fn codcel_decimal(text: &str, radix: i32) -> Result<f64, Box<dyn Error + Send + Sync>> {
    // Ensure the radix is within the valid range
    if !(2..=36).contains(&radix) {
        return Err(format!("#NUM! DECIMAL: Radix must be between 2 and 36, got {radix}").into());
    }
    let radix = radix as u32;

    // `0x1F` and `x1F` are hexadecimal
    let digits = if radix == 16 {
        let digits = text.strip_prefix('0').unwrap_or(text);
        digits.strip_prefix(['x', 'X']).unwrap_or(text)
    } else {
        text
    };

    // No digits are 0
    let mut value = 0.0;
    for c in digits.chars() {
        let digit = c.to_digit(radix).ok_or_else(|| {
            format!("#NUM! DECIMAL: '{text}' is not a number of the base {radix}")
        })?;
        value = value * f64::from(radix) + f64::from(digit);
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_decimal_binary() {
        // =DECIMAL("1010", 2) in US format
        // =DECIMAL("1010"; 2) in German format
        let result = codcel_decimal("1010", 2).unwrap();
        assert_eq!(result, 10.0);
    }

    #[test]
    fn test_decimal_octal() {
        // =DECIMAL("144", 8) in US format
        // =DECIMAL("144"; 8) in German format
        let result = codcel_decimal("144", 8).unwrap();
        assert_eq!(result, 100.0);
    }

    #[test]
    fn test_decimal_hexadecimal() {
        // =DECIMAL("FF", 16) in US format
        // =DECIMAL("FF"; 16) in German format
        let result = codcel_decimal("FF", 16).unwrap();
        assert_eq!(result, 255.0);
    }

    #[test]
    fn test_decimal_base36() {
        // =DECIMAL("YA", 36) in US format
        // =DECIMAL("YA"; 36) in German format
        let result = codcel_decimal("YA", 36).unwrap();
        assert_eq!(result, 1234.0);
    }

    #[test]
    fn test_decimal_negative() {
        // =DECIMAL("-1010", 2) in US format
        // =DECIMAL("-1010"; 2) in German format
        assert!(codcel_decimal("-1010", 2).is_err());
        assert_eq!(codcel_decimal("", 10).unwrap(), 0.0);
        assert_eq!(codcel_decimal("0x1F", 16).unwrap(), 31.0);
        assert_eq!(codcel_decimal("FFFFFFFF", 16).unwrap(), 4_294_967_295.0);
    }

    #[test]
    fn test_decimal_zero() {
        // =DECIMAL("0", 2) in US format
        // =DECIMAL("0"; 2) in German format
        let result = codcel_decimal("0", 2).unwrap();
        assert_eq!(result, 0.0);
    }

    #[test]
    fn test_decimal_case_insensitivity() {
        // =DECIMAL("ff", 16) in US format
        // =DECIMAL("ff"; 16) in German format
        let result = codcel_decimal("ff", 16).unwrap();
        assert_eq!(result, 255.0);

        // =DECIMAL("FF", 16) in US format
        // =DECIMAL("FF"; 16) in German format
        let result = codcel_decimal("FF", 16).unwrap();
        assert_eq!(result, 255.0);
    }

    #[test]
    fn test_decimal_invalid_radix() {
        // =DECIMAL("1010", 1) in US format - should return an error
        // =DECIMAL("1010"; 1) in German format - should return an error
        let result = codcel_decimal("1010", 1);
        assert!(result.is_err());

        // =DECIMAL("1010", 37) in US format - should return an error
        // =DECIMAL("1010"; 37) in German format - should return an error
        let result = codcel_decimal("1010", 37);
        assert!(result.is_err());
    }

    #[test]
    fn test_decimal_invalid_digit() {
        // =DECIMAL("12A", 10) in US format - should return an error
        // =DECIMAL("12A"; 10) in German format - should return an error
        let result = codcel_decimal("12A", 10);
        assert!(result.is_err());
    }

    #[test]
    fn failing_input_gives_the_excel_error_kind() {
        use crate::excel_error::ExcelError;
        let err = codcel_decimal("x", 0).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
        let err = codcel_decimal("2", 2).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
    }
}
