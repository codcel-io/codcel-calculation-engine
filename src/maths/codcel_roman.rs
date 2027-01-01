// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use std::error::Error;

/// Excel-compatible `ROMAN` that converts an Arabic numeral to Roman numeral text.
/// - `input`: an integer between 0 and 3999. 0 is an empty text.
/// - `form`: how short the numeral is, from 0 (classic, the default) to 4. It is how many letters
///   further down the one taken away from a larger one can be: 499 is `CDXCIX`, `LDVLIV`, `XDIX`,
///   `VDIV` and `ID`.
///
/// Returns the Roman numeral string or an error for out-of-range inputs.
pub fn codcel_roman(input: i32, form: Option<i32>) -> Result<String, Box<dyn Error + Send + Sync>> {
    const LETTERS: [(i32, char); 7] = [
        (1000, 'M'),
        (500, 'D'),
        (100, 'C'),
        (50, 'L'),
        (10, 'X'),
        (5, 'V'),
        (1, 'I'),
    ];
    let form = form.unwrap_or(0);
    if !(0..=3999).contains(&input) {
        return Err(format!("ROMAN: Input out of range (0-3999): {input}").into());
    }
    if !(0..=4).contains(&form) {
        return Err(format!("ROMAN: Form parameter out of range (0-4): {form}").into());
    }

    let mut result = String::new();
    let mut remaining = input;
    // M, C, X and I, each with the letters for 5 and 10 of it before it.
    for unit in [0, 2, 4, 6] {
        let digit = remaining / LETTERS[unit].0;
        if digit % 5 == 4 {
            let larger = LETTERS[if digit == 4 { unit - 1 } else { unit - 2 }];
            let mut smaller = unit;
            for _ in 0..form {
                if smaller == 6 || larger.0 - LETTERS[smaller + 1].0 > remaining {
                    break;
                }
                smaller += 1;
            }
            result.extend([LETTERS[smaller].1, larger.1]);
            remaining -= larger.0 - LETTERS[smaller].0;
        } else {
            if digit > 4 {
                result.push(LETTERS[unit - 1].1);
            }
            result.extend((0..digit % 5).map(|_| LETTERS[unit].1));
            remaining %= LETTERS[unit].0;
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Excel's `ROMAN` with each form.
    #[test]
    fn each_form_is_shorter() {
        for (number, forms) in [
            (499, ["CDXCIX", "LDVLIV", "XDIX", "VDIV", "ID"]),
            (999, ["CMXCIX", "LMVLIV", "XMIX", "VMIV", "IM"]),
            (1999, ["MCMXCIX", "MLMVLIV", "MXMIX", "MVMIV", "MIM"]),
            (45, ["XLV", "VL", "VL", "VL", "VL"]),
            (99, ["XCIX", "VCIV", "IC", "IC", "IC"]),
        ] {
            for (form, roman) in forms.into_iter().enumerate() {
                assert_eq!(codcel_roman(number, Some(form as i32)).unwrap(), roman);
            }
        }
    }

    #[test]
    fn test_roman_small_numbers() {
        // =ROMAN(1) in US format
        // =ROMAN(1) in German format
        let result = codcel_roman(1, None).unwrap();
        assert_eq!(result, "I");

        // =ROMAN(4) in US format
        // =ROMAN(4) in German format
        let result = codcel_roman(4, None).unwrap();
        assert_eq!(result, "IV");

        // =ROMAN(9) in US format
        // =ROMAN(9) in German format
        let result = codcel_roman(9, None).unwrap();
        assert_eq!(result, "IX");
    }

    #[test]
    fn test_roman_medium_numbers() {
        // =ROMAN(49) in US format
        // =ROMAN(49) in German format
        let result = codcel_roman(49, None).unwrap();
        assert_eq!(result, "XLIX");

        // =ROMAN(99) in US format
        // =ROMAN(99) in German format
        let result = codcel_roman(99, None).unwrap();
        assert_eq!(result, "XCIX");

        // =ROMAN(499) in US format
        // =ROMAN(499) in German format
        let result = codcel_roman(499, None).unwrap();
        assert_eq!(result, "CDXCIX");
    }

    #[test]
    fn test_roman_large_numbers() {
        // =ROMAN(1999) in US format
        // =ROMAN(1999) in German format
        let result = codcel_roman(1999, None).unwrap();
        assert_eq!(result, "MCMXCIX");

        // =ROMAN(3999) in US format
        // =ROMAN(3999) in German format
        let result = codcel_roman(3999, None).unwrap();
        assert_eq!(result, "MMMCMXCIX");
    }

    #[test]
    fn test_roman_form_0() {
        // =ROMAN(499,0) in US format
        // =ROMAN(499;0) in German format
        let result = codcel_roman(499, Some(0)).unwrap();
        assert_eq!(result, "CDXCIX");
    }

    #[test]
    fn test_roman_form_1() {
        // =ROMAN(499,1) in US format
        // =ROMAN(499;1) in German format
        let result = codcel_roman(499, Some(1)).unwrap();
        assert_eq!(result, "LDVLIV"); // More concise form
    }

    #[test]
    fn test_roman_input_out_of_range_low() {
        // =ROMAN(-1) in US format (returns #VALUE! error)
        // =ROMAN(-1) in German format (returns #VALUE! error)
        let result = codcel_roman(-1, None);
        assert!(result.is_err());
    }

    #[test]
    fn test_roman_zero_is_empty_text() {
        // =ROMAN(0) returns "" (empty text)
        assert_eq!(codcel_roman(0, None).unwrap(), "");
    }

    #[test]
    fn test_roman_input_out_of_range_high() {
        // =ROMAN(4000) in US format (returns #VALUE! error)
        // =ROMAN(4000) in German format (returns #VALUE! error)
        let result = codcel_roman(4000, None);
        assert!(result.is_err());
    }

    #[test]
    fn test_roman_form_out_of_range() {
        // =ROMAN(100,5) in US format (returns #VALUE! error)
        // =ROMAN(100;5) in German format (returns #VALUE! error)
        let result = codcel_roman(100, Some(5));
        assert!(result.is_err());
    }
}
