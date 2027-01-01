// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::value::Value;
use std::error::Error;

/// Converts a 1-based column number to an Excel column letter string.
/// 1 → "A", 26 → "Z", 27 → "AA", 702 → "ZZ", 703 → "AAA", etc.
fn column_number_to_letter(mut col: i32) -> String {
    let mut result = String::new();
    while col > 0 {
        col -= 1;
        result.insert(0, (b'A' + (col % 26) as u8) as char);
        col /= 26;
    }
    result
}

/// The last row and column of a sheet.
const LAST_ROW: i32 = 1_048_576;
const LAST_COLUMN: i32 = 16_384;

/// Excel-compatible `ADDRESS` function.
/// Creates a cell address as text, given row and column numbers.
///
/// # Parameters
/// - `row_num`: the row number (1-based, must be >= 1).
/// - `col_num`: the column number (1-based, must be >= 1).
/// - `abs_num`: the reference type (default 1):
///   - 1 = absolute row and column (`$A$1`)
///   - 2 = absolute row, relative column (`A$1`)
///   - 3 = relative row, absolute column (`$A1`)
///   - 4 = relative row and column (`A1`)
/// - `a1`: reference style (default `true`):
///   - `true` = A1 style (e.g., `$A$1`)
///   - `false` = R1C1 style (e.g., `R1C1`)
/// - `sheet_text`: optional sheet name to prepend (e.g., `"Sheet1"` → `"Sheet1!$A$1"`).
///
/// # Errors
/// Returns an error if `row_num` or `col_num` is not one of a sheet, or `abs_num` is not 1–4.
pub fn codcel_address(
    row_num: i32,
    col_num: i32,
    abs_num: Option<i32>,
    a1: Option<bool>,
    sheet_text: Option<String>,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let abs_num = abs_num.unwrap_or(1);
    if !(1..=4).contains(&abs_num) {
        return Err("ADDRESS: abs_num must be between 1 and 4".into());
    }

    let a1 = a1.unwrap_or(true);

    let abs_row = abs_num == 1 || abs_num == 2;
    let abs_col = abs_num == 1 || abs_num == 3;

    // A relative R1C1 row or column is a distance, which may be 0 or less.
    let row_is_valid = !a1 && !abs_row && row_num > -LAST_ROW || row_num >= 1;
    let col_is_valid = !a1 && !abs_col && col_num > -LAST_COLUMN || col_num >= 1;
    let last_row = if a1 || abs_row {
        LAST_ROW
    } else {
        LAST_ROW - 1
    };
    let last_column = if a1 || abs_col {
        LAST_COLUMN
    } else {
        LAST_COLUMN - 1
    };
    if !row_is_valid || row_num > last_row {
        return Err("ADDRESS: The row number is not one of a sheet".into());
    }
    if !col_is_valid || col_num > last_column {
        return Err("ADDRESS: The column number is not one of a sheet".into());
    }

    let cell_ref = if a1 {
        let col_str = column_number_to_letter(col_num);
        let col_part = if abs_col {
            format!("${col_str}")
        } else {
            col_str
        };
        let row_part = if abs_row {
            format!("${row_num}")
        } else {
            row_num.to_string()
        };
        format!("{col_part}{row_part}")
    } else {
        // R1C1 style
        let row_part = if abs_row {
            format!("R{row_num}")
        } else {
            distance('R', row_num)
        };
        let col_part = if abs_col {
            format!("C{col_num}")
        } else {
            distance('C', col_num)
        };
        format!("{row_part}{col_part}")
    };

    let result = match sheet_text {
        Some(sheet) if needs_quotes(&sheet) => {
            format!("'{}'!{cell_ref}", sheet.replace('\'', "''"))
        }
        Some(sheet) => format!("{sheet}!{cell_ref}"),
        None => cell_ref,
    };

    Ok(Value::String(result))
}

/// A relative row or column of an R1C1 reference: `R[2]`, or `R` for the same one.
fn distance(letter: char, number: i32) -> String {
    match number {
        0 => letter.to_string(),
        number => format!("{letter}[{number}]"),
    }
}

/// Whether a formula has the name of a sheet in quotes: when it has a character that a name can't
/// have, or it reads as a number, a cell or a logical (`'2024'!$A$1`, `'A1'!$A$1`).
fn needs_quotes(sheet: &str) -> bool {
    let allowed = |c: char| c.is_alphanumeric() || matches!(c, '_' | '.' | '?' | '\\' | '[' | ']');
    let name = sheet.rsplit(']').next().unwrap_or(sheet).to_uppercase();
    !sheet.chars().all(allowed)
        || name.starts_with(|c: char| c.is_ascii_digit() || c == '.')
        || matches!(name.as_str(), "TRUE" | "FALSE")
        || is_cell(&name)
        || is_r1c1(&name)
}

/// Whether an upper-case name is that of a cell, such as `XFD12`.
fn is_cell(name: &str) -> bool {
    let digits = name.trim_start_matches(|c: char| c.is_ascii_uppercase());
    let letters = &name[..name.len() - digits.len()];
    let column = letters.bytes().fold(0i64, |column, letter| {
        (column * 26 + i64::from(letter - b'A') + 1).min(1 << 32)
    });
    (1..=i64::from(LAST_COLUMN)).contains(&column)
        && digits.bytes().all(|c| c.is_ascii_digit())
        && digits
            .parse()
            .is_ok_and(|row: i32| (1..=LAST_ROW).contains(&row))
}

/// Whether an upper-case name is an R1C1 reference: `R`, `C5`, `RC` or `R1C1`.
fn is_r1c1(name: &str) -> bool {
    let number = |text: &str| text.bytes().all(|c| c.is_ascii_digit());
    if let Some(rest) = name.strip_prefix('R') {
        let (row, column) = rest.split_once('C').unwrap_or((rest, ""));
        return number(row) && number(column);
    }
    name.strip_prefix('C').is_some_and(number)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &Value) -> &str {
        match v {
            Value::String(s) => s,
            _ => panic!("expected String"),
        }
    }

    // --- A1 style, absolute (abs_num = 1, default) ---

    #[test]
    fn address_absolute_a1() {
        let result = codcel_address(1, 1, None, None, None).unwrap();
        assert_eq!(s(&result), "$A$1");
    }

    #[test]
    fn address_absolute_a1_explicit() {
        let result = codcel_address(2, 3, Some(1), Some(true), None).unwrap();
        assert_eq!(s(&result), "$C$2");
    }

    // --- A1 style, abs_num = 2 (absolute row, relative column) ---

    #[test]
    fn address_abs_row_rel_col() {
        let result = codcel_address(2, 3, Some(2), Some(true), None).unwrap();
        assert_eq!(s(&result), "C$2");
    }

    // --- A1 style, abs_num = 3 (relative row, absolute column) ---

    #[test]
    fn address_rel_row_abs_col() {
        let result = codcel_address(2, 3, Some(3), Some(true), None).unwrap();
        assert_eq!(s(&result), "$C2");
    }

    // --- A1 style, abs_num = 4 (relative) ---

    #[test]
    fn address_relative_a1() {
        let result = codcel_address(2, 3, Some(4), Some(true), None).unwrap();
        assert_eq!(s(&result), "C2");
    }

    // --- R1C1 style ---

    #[test]
    fn address_r1c1_absolute() {
        let result = codcel_address(2, 3, Some(1), Some(false), None).unwrap();
        assert_eq!(s(&result), "R2C3");
    }

    #[test]
    fn address_r1c1_abs_row_rel_col() {
        let result = codcel_address(2, 3, Some(2), Some(false), None).unwrap();
        assert_eq!(s(&result), "R2C[3]");
    }

    #[test]
    fn address_r1c1_rel_row_abs_col() {
        let result = codcel_address(2, 3, Some(3), Some(false), None).unwrap();
        assert_eq!(s(&result), "R[2]C3");
    }

    #[test]
    fn address_r1c1_relative() {
        let result = codcel_address(2, 3, Some(4), Some(false), None).unwrap();
        assert_eq!(s(&result), "R[2]C[3]");
    }

    // --- Sheet name ---

    #[test]
    fn address_with_sheet() {
        let result = codcel_address(1, 1, Some(1), Some(true), Some("Sheet1".to_string())).unwrap();
        assert_eq!(s(&result), "Sheet1!$A$1");
    }

    #[test]
    fn address_with_sheet_spaces() {
        let result =
            codcel_address(1, 1, Some(1), Some(true), Some("My Sheet".to_string())).unwrap();
        assert_eq!(s(&result), "'My Sheet'!$A$1");
    }

    // --- Column letter edge cases ---

    #[test]
    fn address_column_z() {
        let result = codcel_address(1, 26, None, None, None).unwrap();
        assert_eq!(s(&result), "$Z$1");
    }

    #[test]
    fn address_column_aa() {
        let result = codcel_address(1, 27, None, None, None).unwrap();
        assert_eq!(s(&result), "$AA$1");
    }

    #[test]
    fn address_column_az() {
        let result = codcel_address(1, 52, None, None, None).unwrap();
        assert_eq!(s(&result), "$AZ$1");
    }

    #[test]
    fn address_column_ba() {
        let result = codcel_address(1, 53, None, None, None).unwrap();
        assert_eq!(s(&result), "$BA$1");
    }

    #[test]
    fn address_column_aaa() {
        let result = codcel_address(1, 703, None, None, None).unwrap();
        assert_eq!(s(&result), "$AAA$1");
    }

    // --- Error cases ---

    #[test]
    fn address_invalid_row() {
        let result = codcel_address(0, 1, None, None, None);
        assert!(result.is_err());
    }

    #[test]
    fn address_invalid_col() {
        let result = codcel_address(1, 0, None, None, None);
        assert!(result.is_err());
    }

    #[test]
    fn address_invalid_abs_num() {
        let result = codcel_address(1, 1, Some(5), None, None);
        assert!(result.is_err());
    }

    #[test]
    fn address_invalid_abs_num_zero() {
        let result = codcel_address(1, 1, Some(0), None, None);
        assert!(result.is_err());
    }

    // --- Column number to letter helper ---

    #[test]
    fn col_to_letter_a() {
        assert_eq!(column_number_to_letter(1), "A");
    }

    #[test]
    fn col_to_letter_z() {
        assert_eq!(column_number_to_letter(26), "Z");
    }

    #[test]
    fn col_to_letter_aa() {
        assert_eq!(column_number_to_letter(27), "AA");
    }

    #[test]
    fn col_to_letter_xfd() {
        // Excel's max column is XFD = 16384
        assert_eq!(column_number_to_letter(16384), "XFD");
    }

    #[test]
    fn address_quotes_a_sheet_as_excel_does() {
        for (sheet, expected) in [
            ("a-b", "'a-b'!$A$1"),
            ("2024", "'2024'!$A$1"),
            ("A1", "'A1'!$A$1"),
            ("O'Neil", "'O''Neil'!$A$1"),
            ("Data_1", "Data_1!$A$1"),
            ("R1C1", "'R1C1'!$A$1"),
            ("RC", "'RC'!$A$1"),
            ("TRUE", "'TRUE'!$A$1"),
            ("[Book1]Sheet1", "[Book1]Sheet1!$A$1"),
            ("XFE1", "XFE1!$A$1"),
            ("", "!$A$1"),
        ] {
            let address = codcel_address(1, 1, None, None, Some(sheet.to_string())).unwrap();
            assert_eq!(s(&address), expected);
        }
    }

    #[test]
    fn address_beyond_a_sheet() {
        assert!(codcel_address(1, 16_385, None, None, None).is_err());
        assert!(codcel_address(1_048_577, 1, None, None, None).is_err());
        let distance = codcel_address(0, -2, Some(4), Some(false), None).unwrap();
        assert_eq!(s(&distance), "RC[-2]");
    }
}
