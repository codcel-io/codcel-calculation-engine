// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::area::{
    is_array, is_several, map_args, process_area_f64_opt_int_opt_bool_to_string,
    process_area_float_op_int_to_string_value_format, process_area_float_string_to_string,
    process_area_generic, process_area_int_to_string, process_area_string_int_int_string_to_string,
    process_area_string_int_int_to_string, process_area_string_int_to_string,
    process_area_string_multi_to_bool, process_area_string_multi_to_float,
    process_area_string_opt_int_to_string, process_area_string_string_string_opt_int_to_string,
    process_area_string_to_int, process_area_string_to_string, process_area_value_to_string,
};
use crate::date_and_time::{codcel_date_value::date_of, typed_date_time::typed_date_and_time};
use crate::excel_error::{coercion_error, err_to_box, error_type, ExcelError};
use crate::text::{
    character_set::CharacterSet,
    codcel_array_to_text::codcel_array_to_text,
    codcel_asc::codcel_asc,
    codcel_bahttext::codcel_bahttext,
    codcel_clean::codcel_clean,
    codcel_dbcs::codcel_dbcs,
    codcel_dollar::codcel_dollar,
    codcel_encode_url::codcel_encode_url,
    codcel_exact::codcel_exact_vec,
    codcel_find::codcel_find,
    codcel_findb::codcel_findb,
    codcel_fixed::codcel_fixed,
    codcel_jis::codcel_jis,
    codcel_left::codcel_left,
    codcel_leftb::codcel_leftb,
    codcel_lower::codcel_lower,
    codcel_mid::codcel_mid,
    codcel_midb::codcel_midb,
    codcel_number_value::codcel_number_value_vec,
    codcel_phonetic::codcel_phonetic,
    codcel_proper::codcel_proper,
    codcel_regexextract::codcel_regexextract,
    codcel_regexreplace::codcel_regexreplace,
    codcel_regextest::codcel_regextest,
    codcel_replace::codcel_replace,
    codcel_replaceb::codcel_replaceb,
    codcel_rept::codcel_rept,
    codcel_right::codcel_right,
    codcel_rightb::codcel_rightb,
    codcel_search::codcel_search,
    codcel_searchb::codcel_searchb,
    codcel_substitute::codcel_substitute,
    codcel_t::codcel_t,
    codcel_text::codcel_text,
    codcel_text_after::codcel_text_after,
    codcel_text_before::codcel_text_before,
    codcel_text_split::codcel_text_split,
    codcel_trim::codcel_trim,
    codcel_uni_char::codcel_uni_char,
    codcel_unicode::codcel_unicode,
    codcel_upper::codcel_upper,
    codcel_value_to_text::{codcel_value_to_text, is_strict},
    delimiters::DelimiterSearch,
    typed_number::{is_currency_symbol, typed_number},
};
use crate::value::{area_string, Value};
use crate::value_format::ValueFormat;
use std::error::Error;

/// Returns true if the language is a DBCS (Double-Byte Character Set) locale.
/// DBCS/JIS/ASC functions only perform character width conversion in these locales;
/// in non-DBCS locales they return the input unchanged.
fn is_dbcs_locale(language: &str) -> bool {
    let lang = language.to_lowercase();
    lang.starts_with("ja") || lang.starts_with("zh") || lang.starts_with("ko")
}

/// The position `position` finds in each cell of `text`. As in Excel, a cell of an array in which it
/// finds nothing is an error on its own (`ISNUMBER(SEARCH("a", A1:A9))` is false there); for a
/// single text the error is the result.
fn positions_in(
    text: Value,
    value_format: &ValueFormat,
    position: impl Fn(&str) -> Result<i32, Box<dyn Error + Send + Sync>>,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let cells = text.into_area_of_value()?;
    let one_cell = cells.iter().map(Vec::len).sum::<usize>() <= 1;
    let mut result = Vec::with_capacity(cells.len());
    for row in &cells {
        let mut positions = Vec::with_capacity(row.len());
        for cell in row {
            let found = cell
                .string(value_format)
                .map_err(|_| coercion_error(cell))
                .and_then(|text| position(&text));
            positions.push(match found {
                Ok(found) => Value::I32(found),
                Err(error) if one_cell => return Err(error),
                Err(error) => Value::Error(ExcelError::from_err(error.as_ref())),
            });
        }
        result.push(positions);
    }
    Ok(Value::AreaValue(result))
}

/// Excel-compatible `FIND` function.
/// Finds the starting position of a substring within text (case-sensitive).
/// - `substring`: the text to find.
/// - `text`: the text to search within.
/// - `start_position`: optional position to start searching from (1-based, defaults to 1).
/// - `value_format`: locale-specific formatting settings.
///
/// Returns the 1-based position of the first occurrence, or an error if not found.
pub fn find(
    substring: Value,
    text: Value,
    start_position: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if is_several(&substring) || is_several(&start_position) {
        return map_args(
            [substring, text, start_position],
            |[substring, text, start_position]| {
                find(substring, text, start_position, value_format).map(Value::into_single_value)
            },
        );
    }
    let substring = substring.string(value_format)?;
    let start_position = start_position.option_i32(value_format)?;

    positions_in(text, value_format, |text| {
        codcel_find(&substring, text, start_position)
    })
}

/// Excel-compatible `FINDB` function.
/// Finds the starting byte position of a substring within text (case-sensitive).
/// Unlike FIND which counts characters, FINDB counts bytes. For ASCII text, results are identical.
/// - `substring`: the text to find.
/// - `text`: the text to search within.
/// - `start_position`: optional byte position to start searching from (1-based, defaults to 1).
/// - `value_format`: locale-specific formatting settings.
///
/// Returns the 1-based byte position of the first occurrence, or an error if not found.
pub fn findb(
    substring: Value,
    text: Value,
    start_position: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if is_several(&substring) || is_several(&start_position) {
        return map_args(
            [substring, text, start_position],
            |[substring, text, start_position]| {
                findb(substring, text, start_position, value_format).map(Value::into_single_value)
            },
        );
    }
    let substring = substring.string(value_format)?;
    let start_position = start_position.option_i32(value_format)?;

    positions_in(text, value_format, |text| {
        codcel_findb(&substring, text, start_position)
    })
}

/// Excel-compatible `SEARCH` function.
/// Finds the starting position of a substring within text (case-insensitive).
/// Supports wildcard characters: `?` matches any single character, `*` matches any sequence.
/// - `substring`: the text to find (may contain wildcards).
/// - `text`: the text to search within.
/// - `start_position`: optional position to start searching from (1-based, defaults to 1).
/// - `value_format`: locale-specific formatting settings.
///
/// Returns the 1-based position of the first occurrence, or an error if not found.
pub fn search(
    substring: Value,
    text: Value,
    start_position: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if is_several(&substring) || is_several(&start_position) {
        return map_args(
            [substring, text, start_position],
            |[substring, text, start_position]| {
                search(substring, text, start_position, value_format).map(Value::into_single_value)
            },
        );
    }
    let substring = substring.string(value_format)?;
    let start_position = start_position.option_i32(value_format)?;

    positions_in(text, value_format, |text| {
        codcel_search(&substring, text, start_position)
    })
}

/// Excel-compatible `SEARCHB` function.
/// Finds the starting byte position of a substring within text (case-insensitive).
/// Supports wildcard characters: `?` matches any single character, `*` matches any sequence.
/// Unlike SEARCH which counts characters, SEARCHB counts bytes. For ASCII text, results are identical.
/// - `substring`: the text to find (may contain wildcards).
/// - `text`: the text to search within.
/// - `start_position`: optional byte position to start searching from (1-based, defaults to 1).
/// - `value_format`: locale-specific formatting settings.
///
/// Returns the 1-based byte position of the first occurrence, or an error if not found.
pub fn searchb(
    substring: Value,
    text: Value,
    start_position: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if is_several(&substring) || is_several(&start_position) {
        return map_args(
            [substring, text, start_position],
            |[substring, text, start_position]| {
                searchb(substring, text, start_position, value_format).map(Value::into_single_value)
            },
        );
    }
    let substring = substring.string(value_format)?;
    let start_position = start_position.option_i32(value_format)?;

    positions_in(text, value_format, |text| {
        codcel_searchb(&substring, text, start_position)
    })
}

/// Excel-compatible `REGEXEXTRACT` function (Microsoft 365).
/// Extracts substrings from text that match a regular expression pattern.
/// - `text`: the text to extract from.
/// - `pattern`: the regular expression pattern.
/// - `return_mode`: optional; 0=first match (default), 1=all matches, 2=capture groups.
/// - `case_sensitivity`: optional; 0=case-sensitive (default), 1=case-insensitive.
/// - `value_format`: locale-specific formatting settings.
///
/// Returns a single string (mode 0) or an array of strings (modes 1, 2).
pub fn regexextract(
    text: Value,
    pattern: Value,
    return_mode: Value,
    case_sensitivity: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    // Each text of an array gives its first match.
    let several = is_array(&text) || is_array(&pattern);
    let args = [text, pattern, return_mode, case_sensitivity];
    map_args(args, |[text, pattern, return_mode, case_sensitivity]| {
        let mut matches = codcel_regexextract(
            &text.string(value_format)?,
            &pattern.string(value_format)?,
            return_mode.option_i32(value_format)?,
            case_sensitivity.option_i32(value_format)?,
        )?;
        if several && !matches.is_empty() {
            return Ok(Value::String(matches.swap_remove(0)));
        }
        Ok(area_string(vec![matches]))
    })
}

/// Excel-compatible `REGEXREPLACE` function (Microsoft 365).
/// Replaces text matched by a regular expression with replacement text.
/// - `text`: the text to search within.
/// - `pattern`: the regular expression pattern.
/// - `replacement`: the replacement text (supports `$1`, `$2` backreferences).
/// - `instance_num`: optional; 0=replace all (default), N=replace Nth match.
/// - `case_sensitivity`: optional; 0=case-sensitive (default), 1=case-insensitive.
/// - `value_format`: locale-specific formatting settings.
///
/// Returns the modified text.
pub fn regexreplace(
    text: Value,
    pattern: Value,
    replacement: Value,
    instance_num: Value,
    case_sensitivity: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let args = [text, pattern, replacement, instance_num, case_sensitivity];
    map_args(
        args,
        |[text, pattern, replacement, instance_num, case_sensitivity]| {
            let result = codcel_regexreplace(
                &text.string(value_format)?,
                &pattern.string(value_format)?,
                &replacement.string(value_format)?,
                instance_num.option_i32(value_format)?,
                case_sensitivity.option_i32(value_format)?,
            )?;
            Ok(Value::String(result))
        },
    )
}

/// Excel-compatible `REGEXTEST` function (Microsoft 365).
/// Tests whether text matches a regular expression pattern.
/// - `text`: the text to test.
/// - `pattern`: the regular expression pattern.
/// - `case_sensitivity`: optional; 0=case-sensitive (default), 1=case-insensitive.
/// - `value_format`: locale-specific formatting settings.
///
/// Returns `true` if the pattern matches, `false` otherwise.
pub fn regextest(
    text: Value,
    pattern: Value,
    case_sensitivity: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    map_args(
        [text, pattern, case_sensitivity],
        |[text, pattern, case_sensitivity]| {
            let result = codcel_regextest(
                &text.string(value_format)?,
                &pattern.string(value_format)?,
                case_sensitivity.option_i32(value_format)?,
            )?;
            Ok(Value::Bool(result))
        },
    )
}

/// Excel-compatible `CHAR` function.
/// Returns the character specified by a code number from the current character set.
/// - `area`: a number between 1 and 255.
/// - `value_format`: locale-specific formatting settings.
///
/// Returns the corresponding character, or an error if the number is out of range.
pub fn char(
    area: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    // Excel numbers characters in its platform's character set (see `ValueFormat::character_set`).
    let character_set = CharacterSet::parse(&value_format.character_set);
    process_area_int_to_string(area, value_format, |code| character_set.char(code), "CHAR")
}

/// Excel-compatible `ASC` function.
/// Converts full-width (double-byte) characters to half-width (single-byte) characters.
/// Primarily used for East Asian language support.
/// - `area`: text containing full-width characters to convert.
/// - `value_format`: locale-specific formatting settings.
///
/// Returns the text with full-width characters converted to half-width equivalents.
pub fn asc(area: Value, value_format: &ValueFormat) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if is_dbcs_locale(&value_format.language) {
        process_area_string_to_string(area, value_format, codcel_asc, "ASC")
    } else {
        process_area_string_to_string(area, value_format, Ok, "ASC")
    }
}

/// Excel-compatible `DBCS` function.
/// Converts half-width (single-byte) characters to full-width (double-byte) characters.
/// Only performs conversion in DBCS locales (Japanese, Chinese, Korean).
/// In non-DBCS locales, returns the input unchanged.
pub fn dbcs(
    area: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if is_dbcs_locale(&value_format.language) {
        process_area_string_to_string(area, value_format, codcel_dbcs, "DBCS")
    } else {
        process_area_string_to_string(area, value_format, Ok, "DBCS")
    }
}

/// Excel-compatible `JIS` function.
/// Converts half-width (single-byte) characters to full-width (double-byte) characters.
/// Functionally identical to DBCS — JIS is the Japanese locale name for the same operation.
/// Only performs conversion in DBCS locales (Japanese, Chinese, Korean).
/// In non-DBCS locales, returns the input unchanged.
pub fn jis(area: Value, value_format: &ValueFormat) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if is_dbcs_locale(&value_format.language) {
        process_area_string_to_string(area, value_format, codcel_jis, "JIS")
    } else {
        process_area_string_to_string(area, value_format, Ok, "JIS")
    }
}

/// Excel-compatible `BAHTTEXT` function.
/// Converts a number to Thai text representing Thai Baht currency.
/// - `area`: the number to convert.
/// - `value_format`: locale-specific formatting settings.
///
/// Returns the Thai Baht text representation of the number.
pub fn bahttext(
    area: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_generic(
        area,
        value_format,
        codcel_bahttext,
        "BAHTTEXT",
        |value, vf| value.f64(vf),
        Value::String,
    )
}

/// Excel-compatible `CODE` function.
/// Returns the numeric code for the first character in a text string.
/// - `area`: text whose first character's code is returned.
/// - `value_format`: locale-specific formatting settings.
///
/// Returns the character code (1-255 for standard characters), or an error for empty text.
pub fn code(
    area: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    // Excel numbers characters in its platform's character set (see `ValueFormat::character_set`).
    let character_set = CharacterSet::parse(&value_format.character_set);
    process_area_string_to_int(area, value_format, |text| character_set.code(&text), "CODE")
}

/// Excel-compatible `ARRAYTOTEXT` function.
/// Converts an array of values to a text representation.
/// - `array`: the array or range of values to convert.
/// - `format`: optional format mode (0 or omitted for concise, 1 for strict format with quotes and braces).
/// - `value_format`: locale-specific formatting settings.
///
/// Returns a text string representing the array contents.
pub fn array_to_text(
    array: Value,
    format: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let strict = is_strict(&format, value_format)?;
    // An error among other values is written, and one on its own is the result.
    if let Some(error) = error_type(&array) {
        return Err(err_to_box(error));
    }
    Ok(Value::String(codcel_array_to_text(
        &array.into_area_of_value()?,
        strict,
        value_format,
    )?))
}

/// Excel-compatible `CLEAN` function.
/// Removes all non-printable characters (ASCII codes 0-31) from text.
/// - `area`: text to clean.
/// - `value_format`: locale-specific formatting settings.
///
/// Returns the text with non-printable characters removed.
pub fn clean(
    area: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_string_to_string(area, value_format, codcel_clean, "CLEAN")
}

/// Excel-compatible `TRIM` function.
/// Removes extra spaces from text, leaving only single spaces between words.
/// Also removes leading and trailing spaces.
/// - `area`: text to trim.
/// - `value_format`: locale-specific formatting settings.
///
/// Returns the text with extra spaces removed.
pub fn trim(
    area: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_string_to_string(area, value_format, codcel_trim, "TRIM")
}

/// Excel-compatible `DOLLAR` function.
/// Converts a number to text using currency format with rounded decimals.
/// - `area`: the number to format.
/// - `decimals`: optional number of decimal places (defaults to 2).
/// - `value_format`: locale-specific formatting settings (determines currency symbol and separators).
///
/// Returns the number formatted as currency text (e.g., "$1,234.57").
pub fn dollar(
    area: Value,
    decimals: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_float_op_int_to_string_value_format(
        area,
        decimals,
        value_format,
        2,
        "DOLLAR",
        codcel_dollar,
    )
}

/// Excel-compatible `UNICHAR` function.
/// Returns the Unicode character referenced by the given code point.
/// - `area`: a Unicode code point (positive integer).
/// - `value_format`: locale-specific formatting settings.
///
/// Returns the corresponding Unicode character, or an error for invalid code points.
pub fn uni_char(
    area: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_int_to_string(area, value_format, codcel_uni_char, "UNICHAR")
}

/// Excel-compatible `UNICODE` function.
/// Returns the Unicode code point for the first character of a text string.
/// - `area`: text whose first character's Unicode value is returned.
/// - `value_format`: locale-specific formatting settings.
///
/// Returns the Unicode code point as an integer, or an error for empty text.
pub fn unicode(
    area: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_string_to_int(area, value_format, codcel_unicode, "UNICODE")
}

/// Excel-compatible `EXACT` function.
/// Compares two text strings and returns `true` if they are identical (case-sensitive).
/// - `area`: the first text string to compare.
/// - `text2`: the second text string to compare.
/// - `value_format`: locale-specific formatting settings.
///
/// Returns `true` if the strings are exactly equal, `false` otherwise.
pub fn exact(
    area: Value,
    text2: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_string_multi_to_bool(vec![area, text2], value_format, "EXACT", codcel_exact_vec)
}

/// Excel-compatible `LOWER` function.
/// Converts all uppercase letters in a text string to lowercase.
/// - `area`: text to convert.
/// - `value_format`: locale-specific formatting settings.
///
/// Returns the text with all letters converted to lowercase.
pub fn lower(
    area: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_string_to_string(area, value_format, codcel_lower, "LOWER")
}

/// Excel-compatible `UPPER` function.
/// Converts all lowercase letters in a text string to uppercase.
/// - `area`: text to convert.
/// - `value_format`: locale-specific formatting settings.
///
/// Returns the text with all letters converted to uppercase.
pub fn upper(
    area: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_string_to_string(area, value_format, codcel_upper, "UPPER")
}

/// Excel-compatible `VALUE` function.
/// Converts a text string that represents a number to a numeric value.
/// Handles currency symbols, percentage signs, and locale-specific formatting.
/// - `area`: text representing a number.
/// - `value_format`: locale-specific formatting settings.
///
/// Returns the numeric value, or an error if the text cannot be parsed as a number.
pub fn value(
    area: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let area = match area {
        Value::OptionVecValue(None) | Value::OptionAreaValue(None) => Value::F64(0.0),
        area => crate::area::as_row(area),
    };
    crate::area::map_cells(vec![area], |cells| {
        Ok(Value::F64(xlsx_value(&cells[0], value_format)?))
    })
}

pub(crate) fn xlsx_value(
    value: &Value,
    value_format: &ValueFormat,
) -> Result<f64, Box<dyn Error + Send + Sync>> {
    let text = match value {
        Value::String(text) | Value::OptionString(Some(text)) => text,
        // VALUE(TRUE) is #VALUE! in Excel.
        Value::Bool(_) | Value::OptionBool(Some(_)) => return Err(err_to_box(ExcelError::Value)),
        value => return value.f64(value_format),
    };
    let number = typed_number(
        text,
        &value_format.decimal_separator,
        &value_format.thousands_separator,
        &value_format.currency_symbol,
        true,
    );
    number
        .or_else(|| typed_date_or_time(text, value_format))
        .ok_or_else(|| format!("#VALUE! VALUE: '{text}' is not a number, a date or a time").into())
}

/// Whether a text holds a number, a date or a time, as `COUNT` reads a text given to it directly.
pub(crate) fn is_number_or_date(text: &str, value_format: &ValueFormat) -> bool {
    !text.trim().is_empty() && xlsx_value(&Value::String(text.to_string()), value_format).is_ok()
}

/// The number of a date (`2024-01-02`), a time (`10:30`) or both, as `DATEVALUE` and `TIMEVALUE`
/// read them.
pub(crate) fn typed_date_or_time(text: &str, value_format: &ValueFormat) -> Option<f64> {
    let date = |text: &str| {
        date_of(
            text,
            value_format.date_semantics(),
            value_format.month_first(),
        )
    };
    typed_date_and_time(text, date).map(|(date, time)| date.unwrap_or(0.0) + time)
}

/// Excel-compatible `CONCATENATE` function.
/// Joins text values into one, as the `&` operator does. With ranges the cells are joined one by
/// one: `CONCATENATE(A1:A3, "-")` has three results. `CONCAT` joins all the cells into one text.
/// - `values`: the text values or ranges to join.
/// - `value_format`: locale-specific formatting settings.
///
/// Returns a single value, or a list or area when an argument has more than one cell.
pub fn concatenate(
    values: Vec<Value>,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    // An array without cells is joined as a blank.
    let values = values
        .into_iter()
        .map(|value| match value {
            Value::VecValue(cells) if cells.is_empty() => Value::None,
            Value::AreaValue(rows) if rows.iter().all(Vec::is_empty) => Value::None,
            value => value,
        })
        .collect();
    let joined = crate::area::map_cells(values, |cells| {
        // `#N/A` can be a number that is not one, which would be joined as text.
        match cells.iter().find_map(error_type) {
            Some(error) => Err(err_to_box(error)),
            None => concat(cells, value_format),
        }
    })?;
    // One cell is a value, as in Excel.
    if !(joined.is_array() || joined.is_area()) || joined.count_cells(|_| true) != 1 {
        return Ok(joined);
    }
    match joined.into_area_of_value()?.into_iter().flatten().next() {
        Some(Value::Error(e)) => Err(err_to_box(e)),
        cell => Ok(cell.unwrap_or(Value::None)),
    }
}

/// Excel-compatible `CONCAT` function.
/// Joins multiple text strings into one string.
/// Unlike `CONCATENATE`, this function accepts ranges and arrays directly.
/// - `values`: one or more text values, ranges, or arrays to concatenate.
/// - `value_format`: locale-specific formatting settings.
///
/// Returns a single string containing all inputs joined together.
pub fn concat(
    values: Vec<Value>,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let mut result_string = String::new();

    for value in values {
        // A list has no error kind of its own: keep the kind of the cell that failed (#N/A for
        // an #N/A cell, as in Excel)
        let strings_in_array = value
            .vec_string(value_format)
            .map_err(|e| err_to_box(ExcelError::from_err(e.as_ref())))?;
        for s in strings_in_array {
            result_string.push_str(&s);
        }
    }

    Ok(Value::String(result_string))
}

/// Excel-compatible `TEXTJOIN` function.
/// Joins text from multiple ranges/strings with a delimiter.
/// - `delimiter`: the text to insert between each joined element.
/// - `ignore_empty`: `true` to skip empty cells, `false` to include them.
/// - `values`: one or more text values, ranges, or arrays to join.
/// - `value_format`: locale-specific formatting settings.
///
/// Returns a single string with all values joined by the delimiter.
pub fn text_join(
    delimiter: Value,
    ignore_empty: Value,
    values: Vec<Value>,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    // Several delimiters are used in turn.
    let delimiters = if delimiter.is_array() || delimiter.is_area() {
        delimiter.vec_string(value_format)?
    } else {
        vec![delimiter.string(value_format)?]
    };
    let mut delimiters = delimiters.iter().cycle();
    let ignore_empty = ignore_empty.bool(value_format)?;
    let mut result_string = String::new();
    let mut first_value_added = false;

    for value in values {
        let mut value_strings: Vec<String> = Vec::new();

        if value.is_array() || value.is_area() || matches!(value, Value::OptionAreaValue(_)) {
            // Get the strings in the array or range
            value_strings.extend(
                value
                    .vec_string(value_format)
                    .map_err(|e| err_to_box(ExcelError::from_err(e.as_ref())))?,
            );
        } else {
            // Get the single string value
            value_strings.push(
                value
                    .string(value_format)
                    .map_err(|_| coercion_error(&value))?,
            );
        }

        for s in value_strings {
            if !ignore_empty || !s.is_empty() {
                if first_value_added {
                    result_string.push_str(delimiters.next().map_or("", String::as_str));
                }
                result_string.push_str(&s);
                first_value_added = true;
            }
        }
    }

    Ok(Value::String(result_string))
}

/// A number of characters. One between -1 and 0 is negative, which Excel refuses, and not 0.
fn count(characters: Value) -> Value {
    match characters {
        Value::F64(number) if number > -1.0 && number < 0.0 => Value::I32(-1),
        Value::VecValue(cells) => Value::VecValue(cells.into_iter().map(count).collect()),
        Value::AreaValue(rows) => Value::AreaValue(
            rows.into_iter()
                .map(|row| row.into_iter().map(count).collect())
                .collect(),
        ),
        other => other,
    }
}

/// Excel-compatible `MID` function.
/// Extracts a substring from the middle of a text string.
/// - `text`: the text string to extract from.
/// - `start_num`: the 1-based position of the first character to extract.
/// - `num_chars`: the number of characters to extract.
/// - `value_format`: locale-specific formatting settings.
///
/// Returns the extracted substring, or an error if start_num is less than 1.
pub fn mid(
    text: Value,
    start_num: Value,
    num_chars: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let num_chars = count(num_chars);
    process_area_string_int_int_to_string(
        text,
        start_num,
        num_chars,
        value_format,
        "MID",
        codcel_mid,
    )
}

/// Excel-compatible `MIDB` function.
/// Returns characters from the middle of a text string based on byte positions.
/// Unlike MID which counts characters, MIDB counts bytes. For ASCII text, results are identical.
/// - `text`: the text string containing the characters to extract.
/// - `start_num`: the 1-based byte position of the first byte to extract.
/// - `num_bytes`: the number of bytes to extract.
/// - `value_format`: locale-specific formatting settings.
///
/// Returns the extracted substring, or an error if start_num is less than 1.
pub fn midb(
    text: Value,
    start_num: Value,
    num_bytes: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let num_bytes = count(num_bytes);
    process_area_string_int_int_to_string(
        text,
        start_num,
        num_bytes,
        value_format,
        "MIDB",
        codcel_midb,
    )
}

/// Excel-compatible `REPLACE` function.
/// Replaces part of a text string with a different text string, based on position.
/// - `text`: the original text string.
/// - `start_num`: the 1-based position where replacement begins.
/// - `num_chars`: the number of characters to replace.
/// - `replace`: the new text to insert.
/// - `value_format`: locale-specific formatting settings.
///
/// Returns the text with the specified portion replaced.
pub fn replace(
    text: Value,
    start_num: Value,
    num_chars: Value,
    replace: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let num_chars = count(num_chars);
    process_area_string_int_int_string_to_string(
        text,
        start_num,
        num_chars,
        replace,
        value_format,
        "REPLACE",
        codcel_replace,
    )
}
/// Excel-compatible `REPLACEB` function.
/// Replaces part of a text string based on byte positions.
/// Unlike REPLACE which counts characters, REPLACEB counts bytes.
pub fn replaceb(
    text: Value,
    start_num: Value,
    num_bytes: Value,
    replace: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let num_bytes = count(num_bytes);
    process_area_string_int_int_string_to_string(
        text,
        start_num,
        num_bytes,
        replace,
        value_format,
        "REPLACEB",
        codcel_replaceb,
    )
}
/// Excel-compatible `SUBSTITUTE` function.
/// Replaces occurrences of a substring within text with new text.
/// - `text`: the original text string.
/// - `old_text`: the text to find and replace.
/// - `new_text`: the replacement text.
/// - `instant_num`: optional occurrence number to replace (if omitted, replaces all occurrences).
/// - `value_format`: locale-specific formatting settings.
///
/// Returns the text with substitutions made.
pub fn substitute(
    text: Value,
    old_text: Value,
    new_text: Value,
    instant_num: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_string_string_string_opt_int_to_string(
        text,
        old_text,
        new_text,
        instant_num,
        value_format,
        "SUBSTITUTE",
        codcel_substitute,
    )
}

/// Excel-compatible `TEXT` function.
/// Formats a number as text using a specified format string.
/// - `value`: the number to format.
/// - `format_string`: the format pattern (e.g., "0.00", "#,##0", "mm/dd/yyyy").
/// - `value_format`: locale-specific formatting settings.
///
/// Returns the formatted number as text.
pub fn text(
    value: Value,
    format_string: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    // A logical value is text in every format: =TEXT(TRUE, "0") is "TRUE".
    if let Value::Bool(yes) = &value {
        let text = if *yes { "TRUE" } else { "FALSE" };
        return self::text(Value::String(text.to_string()), format_string, value_format);
    }
    // A range or array: each cell on its own, as Excel does.
    if crate::area::is_array(&value) || crate::area::is_array(&format_string) {
        return crate::area::map_cells(vec![value, format_string], |args| {
            // One cell's TEXT, which comes back as a one-cell area: the cell's value is its value.
            match text(args[0].clone(), args[1].clone(), value_format)? {
                Value::AreaValue(rows) if rows.len() == 1 && rows[0].len() == 1 => {
                    Ok(rows[0][0].clone())
                }
                other => Ok(other),
            }
        });
    }
    // A blank cell is 0, also with only a text format: =TEXT(A1, "@") is "0".
    if matches!(value, Value::None)
        && format_string
            .string(value_format)
            .is_ok_and(|f| f.contains('@') && !f.contains(';'))
    {
        return Ok(Value::String("0".to_string()));
    }
    // Text that isn't a number: =TEXT("x", "0.00") is "x", and =TEXT("x", "0;;;""is ""@") is "is x".
    if let Value::String(text) = &value {
        if text.is_empty() || value.f64(value_format).is_err() {
            // A date or a number as it is typed is one: =TEXT("2024-05-01","d mmm") is "1 May".
            if text.bytes().any(|b| b.is_ascii_digit()) && !text.contains(is_currency_symbol) {
                if let Ok(number) = xlsx_value(&value, value_format) {
                    return self::text(Value::F64(number), format_string, value_format);
                }
            }
            let format = format_string.string(value_format)?;
            return Ok(Value::String(crate::text_function::format_text(
                text, &format,
            )?));
        }
    }
    process_area_float_string_to_string(value, format_string, value_format, "TEXT", |v, s| {
        codcel_text(v, s, value_format)
    })
}

/// Excel-compatible `NUMBERVALUE` function.
/// Converts text to a number, independent of locale.
/// - `text`: the text representing a number.
/// - `decimal_separator`: optional character used as decimal point (defaults to locale setting).
/// - `group_separator`: optional character used as thousands separator (defaults to locale setting).
/// - `value_format`: locale-specific formatting settings.
///
/// Returns the numeric value, or an error if conversion fails.
pub fn number_value(
    text: Value,
    decimal_separator: Value,
    group_separator: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let given_or = |separator: Value, usual: &str| -> Result<Value, Box<dyn Error + Send + Sync>> {
        Ok(match separator.option_area_of_value()? {
            Some(_) => separator,
            None => Value::String(usual.to_string()),
        })
    };
    let decimal_separator = given_or(decimal_separator, &value_format.decimal_separator)?;
    let group_separator = given_or(group_separator, &value_format.thousands_separator)?;

    process_area_string_multi_to_float(
        vec![text, decimal_separator, group_separator],
        value_format,
        "NUMBERVALUE",
        codcel_number_value_vec,
    )
}

/// Excel-compatible `PROPER` function.
/// Capitalizes the first letter of each word in a text string.
/// Converts other letters to lowercase.
/// - `area`: text to convert.
/// - `value_format`: locale-specific formatting settings.
///
/// Returns the text with proper capitalization (e.g., "hello world" becomes "Hello World").
pub fn proper(
    area: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_string_to_string(area, value_format, codcel_proper, "PROPER")
}

/// Excel-compatible `PHONETIC` function.
/// Returns the phonetic (furigana) characters from a text string.
/// For non-annotated text, returns the input unchanged.
/// - `area`: text to extract phonetic characters from.
/// - `value_format`: locale-specific formatting settings.
///
/// Returns the text unchanged (furigana metadata is not available in plain strings).
pub fn phonetic(
    area: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_string_to_string(area, value_format, codcel_phonetic, "PHONETIC")
}

/// Excel-compatible `REPT` function.
/// Repeats text a specified number of times.
/// - `text`: the text to repeat.
/// - `number_times`: the number of times to repeat (must be non-negative).
/// - `value_format`: locale-specific formatting settings.
///
/// Returns the repeated text string, or an empty string if number_times is 0.
pub fn rept(
    text: Value,
    number_times: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let number_times = count(number_times);
    process_area_string_int_to_string(text, number_times, value_format, "REPT", codcel_rept)
}

/// Excel-compatible `FIXED` function.
/// Formats a number as text with a fixed number of decimal places.
/// - `number`: the number to format.
/// - `decimal_places`: optional number of decimal places (defaults to 2).
/// - `no_commas`: optional; `true` to omit thousands separators, `false` (default) to include them.
/// - `value_format`: locale-specific formatting settings.
///
/// Returns the number formatted as text with the specified decimal places.
pub fn fixed(
    number: Value,
    decimal_places: Value,
    no_commas: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_f64_opt_int_opt_bool_to_string(
        number,
        decimal_places,
        no_commas,
        value_format,
        "FIXED",
        codcel_fixed,
    )
}

/// Excel-compatible `LEFT` function.
/// Extracts a specified number of characters from the beginning of a text string.
/// - `text`: the text string to extract from.
/// - `num_chars`: optional number of characters to extract (defaults to 1).
/// - `value_format`: locale-specific formatting settings.
///
/// Returns the leftmost characters from the text string.
pub fn left(
    text: Value,
    num_chars: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let num_chars = count(num_chars);
    process_area_string_opt_int_to_string(text, num_chars, value_format, "LEFT", codcel_left)
}

/// Excel-compatible `LEFTB` function.
/// Extracts characters from the beginning of a text string based on byte count.
/// Unlike LEFT which counts characters, LEFTB counts bytes. For ASCII text, results are identical.
/// When the byte count falls in the middle of a multi-byte character, truncates to the last
/// complete character that fits.
/// - `text`: the text string to extract from.
/// - `num_bytes`: optional number of bytes to extract (defaults to 1).
/// - `value_format`: locale-specific formatting settings.
///
/// Returns the leftmost characters from the text string that fit within the byte count.
pub fn leftb(
    text: Value,
    num_bytes: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let num_bytes = count(num_bytes);
    process_area_string_opt_int_to_string(text, num_bytes, value_format, "LEFTB", codcel_leftb)
}

/// Excel-compatible `RIGHT` function.
/// Extracts a specified number of characters from the end of a text string.
/// - `text`: the text string to extract from.
/// - `num_chars`: optional number of characters to extract (defaults to 1).
/// - `value_format`: locale-specific formatting settings.
///
/// Returns the rightmost characters from the text string.
pub fn right(
    text: Value,
    num_chars: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let num_chars = count(num_chars);
    process_area_string_opt_int_to_string(text, num_chars, value_format, "RIGHT", codcel_right)
}

/// Excel-compatible `RIGHTB` function.
/// Extracts characters from the end of a text string based on byte count.
/// Unlike RIGHT which counts characters, RIGHTB counts bytes. For ASCII text, results are identical.
/// When the byte count falls in the middle of a multi-byte character, truncates to the next
/// complete character that fits.
/// - `text`: the text string to extract from.
/// - `num_bytes`: optional number of bytes to extract (defaults to 1).
/// - `value_format`: locale-specific formatting settings.
///
/// Returns the rightmost characters from the text string that fit within the byte count.
pub fn rightb(
    text: Value,
    num_bytes: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let num_bytes = count(num_bytes);
    process_area_string_opt_int_to_string(text, num_bytes, value_format, "RIGHTB", codcel_rightb)
}

/// Excel-compatible `TEXTAFTER` function.
/// Returns the text after a delimiter.
/// - `text`: the text to search in.
/// - `delimiter`: the text to search for. With several (a list or an area), any of them is one.
/// - `instance_number`: optional; which delimiter to cut at (1 by default, -1 is the last).
/// - `match_mode`: optional; 1 to ignore case, 0 (default) not to.
/// - `match_end`: optional; 1 to take the end of the text as a delimiter too, 0 (default) not to.
/// - `not_found`: optional; the text to return when the delimiter is not there (`#N/A` by default).
///   An error is only returned when it is needed.
/// - `value_format`: locale-specific formatting settings.
///
/// Returns a result for each cell when any argument but the delimiter is a list or an area.
pub fn text_after(
    text: Value,
    delimiter: Value,
    instance_number: Value,
    match_mode: Value,
    match_end: Value,
    not_found: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let search = [instance_number, match_mode, match_end];
    text_beside(
        text,
        delimiter,
        search,
        not_found,
        value_format,
        codcel_text_after,
    )
}

/// Excel-compatible `TEXTBEFORE` function.
/// Returns the text before a delimiter.
/// - `text`: the text to search in.
/// - `delimiter`: the text to search for. With several (a list or an area), any of them is one.
/// - `instance_number`: optional; which delimiter to cut at (1 by default, -1 is the last).
/// - `match_mode`: optional; 1 to ignore case, 0 (default) not to.
/// - `match_end`: optional; 1 to take the end of the text as a delimiter too, 0 (default) not to.
/// - `not_found`: optional; the text to return when the delimiter is not there (`#N/A` by default).
///   An error is only returned when it is needed.
/// - `value_format`: locale-specific formatting settings.
///
/// Returns a result for each cell when any argument but the delimiter is a list or an area.
pub fn text_before(
    text: Value,
    delimiter: Value,
    instance_number: Value,
    match_mode: Value,
    match_end: Value,
    not_found: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let search = [instance_number, match_mode, match_end];
    text_beside(
        text,
        delimiter,
        search,
        not_found,
        value_format,
        codcel_text_before,
    )
}

/// The text on one side of a delimiter, or `None` when it is not there.
type TextPart =
    fn(&str, &[String], DelimiterSearch) -> Result<Option<String>, Box<dyn Error + Send + Sync>>;

/// Each text in the cells of a delimiter argument.
fn delimiter_texts(
    delimiter: &Value,
    value_format: &ValueFormat,
) -> Result<Vec<String>, Box<dyn Error + Send + Sync>> {
    delimiter
        .area_of_value()?
        .iter()
        .flatten()
        .map(|delimiter| match delimiter {
            Value::Error(e) => Err(err_to_box(*e)),
            delimiter => Ok(delimiter.option_string(value_format)?.unwrap_or_default()),
        })
        .collect()
}

/// An argument that is 0 (also when left out) or 1.
fn zero_or_one(
    value: &Value,
    name: &str,
    value_format: &ValueFormat,
) -> Result<bool, Box<dyn Error + Send + Sync>> {
    match value.option_i32(value_format)? {
        None | Some(0) => Ok(false),
        Some(1) => Ok(true),
        Some(other) => Err(format!("#VALUE! {name} is 0 or 1, not {other}").into()),
    }
}

/// `TEXTBEFORE` and `TEXTAFTER`: `part` gives the text on their side of the delimiter.
fn text_beside(
    text: Value,
    delimiter: Value,
    [instance_number, match_mode, match_end]: [Value; 3],
    not_found: Value,
    value_format: &ValueFormat,
    part: TextPart,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let delimiters = delimiter_texts(&delimiter, value_format)?;

    // An error in `not_found` is only given where the delimiter is missing, so its cells go
    // through `map_args` as their positions in this list.
    let mut replacements = Vec::new();
    let mut position = |value: Value| {
        replacements.push(value);
        Value::I32(replacements.len() as i32 - 1)
    };
    let not_found = match not_found {
        Value::VecValue(cells) | Value::OptionVecValue(Some(cells)) => {
            Value::VecValue(cells.into_iter().map(position).collect())
        }
        Value::AreaValue(rows) | Value::OptionAreaValue(Some(rows)) => Value::AreaValue(
            rows.into_iter()
                .map(|cells| cells.into_iter().map(&mut position).collect())
                .collect(),
        ),
        value => position(value),
    };

    let zero_or_one = |value: &Value, name: &str| zero_or_one(value, name, value_format);
    crate::area::map_args(
        [text, instance_number, match_mode, match_end, not_found],
        |[text, instance_number, match_mode, match_end, not_found]| {
            let text = if text.is_none() {
                String::new()
            } else {
                text.string(value_format)?
            };
            let search = DelimiterSearch {
                instance: instance_number.option_i32(value_format)?.unwrap_or(1),
                ignore_case: zero_or_one(&match_mode, "match_mode")?,
                match_end: zero_or_one(&match_end, "match_end")?,
            };
            if let Some(part) = part(&text, &delimiters, search)? {
                return Ok(Value::String(part));
            }
            let replacement = match not_found {
                Value::I32(position) => replacements.get(position as usize),
                _ => None,
            };
            match replacement {
                Some(Value::Error(e)) => Err(err_to_box(*e)),
                Some(value) => match value.option_string(value_format)? {
                    Some(text) => Ok(Value::String(text)),
                    None => Err(err_to_box(ExcelError::Na)),
                },
                None => Err(err_to_box(ExcelError::Na)),
            }
        },
    )
}

/// Excel-compatible `ENCODEURL` function.
/// Returns a text as part of a web address: `"a b"` is `a%20b`.
/// - `text`: the text to encode.
/// - `value_format`: locale-specific formatting settings.
///
/// Returns a result for each cell of a list or an area.
pub fn encode_url(
    text: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    crate::area::map_args([text], |[text]| match text {
        Value::Error(e) => Err(err_to_box(e)),
        text => {
            let text = if text.is_none() {
                String::new()
            } else {
                text.string(value_format)?
            };
            Ok(Value::String(codcel_encode_url(&text)))
        }
    })
}

/// Excel-compatible `TEXTSPLIT` function.
/// Splits text into columns and/or rows using specified delimiters.
/// - `text`: the text to split. Each text of an array gives only its first part, as in Excel.
/// - `col_delimiter`: the delimiter for splitting into columns, or several. `Value::None` for none.
/// - `row_delimiter`: the delimiter for splitting into rows, or several. `Value::None` for none.
/// - `ignore_empty`: optional; `true` to skip empty values, `false` (default) to include them.
/// - `match_mode`: optional; `0` for case-sensitive (default), `1` for case-insensitive.
/// - `pad_with`: optional value to pad shorter rows (defaults to #N/A).
/// - `value_format`: locale-specific formatting settings.
///
/// Returns a 2D array of text split by the specified delimiters.
pub fn text_split(
    text: Value,
    col_delimiter: Value,
    row_delimiter: Value,
    ignore_empty: Value,
    match_mode: Value,
    pad_with: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let delimiters = |value: Value| match value {
        value if value.is_none() => Ok(vec![]),
        value => delimiter_texts(&value, value_format),
    };
    let columns = delimiters(col_delimiter)?;
    let rows = delimiters(row_delimiter)?;
    let padding = match pad_with {
        value if crate::area::is_several(&value) => return Err(err_to_box(ExcelError::Value)),
        value if value.is_none() => Value::Error(ExcelError::Na),
        value => value.to_single_value(),
    };
    let parts = |text: &Value, ignore_empty: &Value, match_mode: &Value| {
        let text = match text {
            Value::Error(e) => return Err(err_to_box(*e)),
            text => text.option_string(value_format)?.unwrap_or_default(),
        };
        let ignore_empty = ignore_empty.option_bool(value_format)?.unwrap_or(false);
        let ignore_case = zero_or_one(match_mode, "match_mode", value_format)?;
        codcel_text_split(&text, &columns, &rows, ignore_empty, ignore_case)
    };
    let arguments = [text, ignore_empty, match_mode];
    if arguments.iter().any(crate::area::is_several) {
        return crate::area::map_args(arguments, |[text, ignore_empty, match_mode]| {
            let parts = parts(&text, &ignore_empty, &match_mode)?;
            let first = parts.into_iter().flatten().next().unwrap_or_default();
            Ok(Value::String(first))
        });
    }

    let [text, ignore_empty, match_mode] = arguments.map(|argument| argument.to_single_value());
    let rows = parts(&text, &ignore_empty, &match_mode)?;
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    let cells = rows.into_iter().map(|row| {
        let mut cells: Vec<Value> = row.into_iter().map(Value::String).collect();
        cells.resize(width, padding.clone());
        cells
    });
    Ok(Value::AreaValue(cells.collect()))
}

/// Excel-compatible `VALUETOTEXT` function.
/// Converts a value to text in a specific format.
/// - `value`: the value to convert to text.
/// - `format`: optional; 0 (default) for the value alone, 1 for strict format, with text in quotes.
/// - `value_format`: locale-specific formatting settings.
///
/// Returns the value represented as text.
pub fn value_to_text(
    value: Value,
    format: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    crate::area::map_cells_and_errors(vec![value, format], |values| {
        let strict = is_strict(&values[1], value_format)?;
        Ok(Value::String(codcel_value_to_text(
            &values[0],
            strict,
            value_format,
        )?))
    })
}

/// Excel-compatible `T` function.
/// Returns the text if the value is text, otherwise returns an empty string.
/// Useful for ensuring a value is treated as text.
/// - `value`: the value to test and return.
/// - `_value_format`: (unused) locale-specific formatting settings.
///
/// Returns the text value if input is text, otherwise returns an empty string.
pub fn t(value: Value, _value_format: &ValueFormat) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_value_to_string(value, "T", codcel_t)
}

#[cfg(test)]
mod positions_in_arrays_tests {
    use super::*;

    /// Excel: `=SEARCH("c",{"abc";"x"})` is 3 and #VALUE!, and for one text it is #VALUE!.
    #[test]
    fn text_reads_a_typed_date_or_number() {
        let format = ValueFormat::default();
        let result = |value: &str, pattern: &str| {
            let value = Value::String(value.to_string());
            let pattern = Value::String(pattern.to_string());
            let result = text(value, pattern, &format).unwrap().into_single_value();
            result.string(&format).unwrap()
        };
        // Excel's results.
        for (value, pattern, expected) in [
            ("2024-01-01", "dd mmm yyyy", "01 Jan 2024"),
            ("1,234.5", "#,##0.00", "1,234.50"),
            ("(5)", "0", "-5"),
            ("10:30", "0.00", "0.44"),
            ("50%", "0%", "50%"),
            ("1 1/2", "0.0", "1.5"),
            ("5 apples", "0", "5 apples"),
            ("abc", "0", "abc"),
            ("$5", "0.00", "$5"),
        ] {
            assert_eq!(result(value, pattern), expected, "{value} {pattern}");
        }
    }

    #[test]
    fn a_cell_without_the_text_is_an_error_on_its_own() {
        let format = ValueFormat::default();
        let text = |s: &str| Value::String(s.to_string());
        let column = Value::AreaValue(vec![vec![text("abc")], vec![text("x")]]);
        for function in [find, findb, search, searchb] {
            assert_eq!(
                function(text("c"), column.clone(), Value::None, &format).unwrap(),
                Value::AreaValue(vec![
                    vec![Value::I32(3)],
                    vec![Value::Error(ExcelError::Value)]
                ])
            );
            assert!(function(text("c"), text("x"), Value::None, &format).is_err());
        }
    }
}

#[cfg(test)]
mod delimiter_tests {
    use super::*;

    fn text(text: &str) -> Value {
        Value::String(text.to_string())
    }

    /// Excel: `=TEXTAFTER({"a-b","c"},"-",,,,{1,#DIV/0!})`, and so on.
    #[test]
    fn the_replacement_is_only_used_where_the_delimiter_is_missing() {
        let format = ValueFormat::default();
        let after = |given: Value, not_found: Value| {
            let none = || Value::None;
            text_after(given, text("-"), none(), none(), none(), not_found, &format)
        };
        let error = || Value::Error(ExcelError::Div0);
        assert_eq!(after(text("a-b"), error()).unwrap(), text("b"));
        assert!(after(text("c"), error()).is_err());
        assert_eq!(after(text("c"), Value::I32(5)).unwrap(), text("5"));
        let na = after(text("c"), Value::None).unwrap_err();
        assert_eq!(ExcelError::from_err(na.as_ref()), ExcelError::Na);
        let texts = Value::VecValue(vec![text("a-b"), text("c")]);
        let pair = Value::VecValue(vec![error(), Value::I32(1)]);
        assert_eq!(
            after(texts, pair).unwrap(),
            Value::VecValue(vec![text("b"), text("1")])
        );
    }

    #[test]
    fn several_delimiters_are_one_argument() {
        let format = ValueFormat::default();
        let marks = Value::AreaValue(vec![vec![text("RED")], vec![text("-")]]);
        let before = |match_mode: i32| {
            let options = (Value::I32(2), Value::I32(match_mode), Value::None);
            let given = text("Red-Blue-red");
            text_before(
                given,
                marks.clone(),
                options.0,
                options.1,
                options.2,
                Value::None,
                &format,
            )
        };
        assert_eq!(before(0).unwrap(), text("Red-Blue"));
        assert_eq!(before(1).unwrap(), text("Red"));
        assert!(before(2).is_err());
    }
}

#[cfg(test)]
mod text_join_tests {
    use super::*;

    /// A FILTER or another grid is joined cell by cell, row after row.
    #[test]
    fn a_grid_is_joined_cell_by_cell() {
        let text = |text: &str| Value::String(text.to_string());
        let grid = Value::AreaValue(vec![
            vec![text("a"), text("b")],
            vec![Value::None, text("c")],
        ]);
        let format = ValueFormat::default();
        for (ignore_empty, expected) in [(true, "a,b,c"), (false, "a,b,,c")] {
            let joined = text_join(
                text(","),
                Value::Bool(ignore_empty),
                vec![grid.clone()],
                &format,
            );
            assert_eq!(joined.unwrap(), text(expected));
        }
    }

    #[test]
    fn several_delimiters_are_used_in_turn() {
        let list = |texts: &[&str]| {
            texts
                .iter()
                .map(|t| Value::String(t.to_string()))
                .collect::<Vec<_>>()
        };
        let delimiters = Value::VecValue(list(&["a", "b", "c"]));
        let joined = text_join(
            delimiters,
            Value::Bool(false),
            list(&["x", "", "y", "", "z"]),
            &ValueFormat::default(),
        );
        assert_eq!(joined.unwrap(), Value::String("xabycaz".to_string()));
    }
}

#[cfg(test)]
mod concatenate_tests {
    use super::*;

    fn joined(cells: Vec<Value>) -> Result<Value, Box<dyn Error + Send + Sync>> {
        let column = cells.into_iter().map(|cell| vec![cell]).collect();
        let dash = Value::String("-".to_string());
        concatenate(
            vec![Value::AreaValue(column), dash],
            &ValueFormat::default(),
        )
    }

    #[test]
    fn a_range_is_joined_cell_by_cell() {
        let text = |text: &str| vec![Value::String(text.to_string())];
        let result = joined(vec![Value::F64(1.0), Value::None, Value::F64(f64::NAN)]).unwrap();
        let error = vec![Value::Error(ExcelError::Na)];
        assert_eq!(result, Value::AreaValue(vec![text("1-"), text("-"), error]));
    }

    #[test]
    fn one_cell_gives_one_value() {
        assert_eq!(
            joined(vec![Value::F64(1.0)]).unwrap(),
            Value::String("1-".to_string())
        );
        assert!(joined(vec![Value::F64(f64::NAN)]).is_err());
    }

    #[test]
    fn text_of_logicals_and_blanks_is_as_in_excel() {
        let settings = ValueFormat::default();
        for (value, format, expected) in [
            (Value::Bool(true), "yyyy", "TRUE"),
            (Value::Bool(true), "0.00", "TRUE"),
            (Value::Bool(true), "General", "TRUE"),
            (Value::Bool(false), "\"a\"@", "aFALSE"),
            (Value::Bool(false), "0;;;@", "FALSE"),
            (Value::None, "yyyy", "1900"),
            (Value::None, "0.00", "0.00"),
            (Value::None, "@", "0"),
            (Value::None, "0;;;@", ""),
            (Value::None, "ddd", "Sat"),
            (Value::None, "", ""),
        ] {
            let result = text(value.clone(), Value::String(format.to_string()), &settings);
            let result = result.and_then(|text| text.string(&settings)).ok();
            assert_eq!(result.as_deref(), Some(expected), "{value:?} {format}");
        }
    }
}
