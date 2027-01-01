// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::locale::Locale;
use crate::value::Value;
use serde::{Deserialize, Serialize};
use std::error::Error;

/// Typed Excel error value. Excel's `ERROR.TYPE` returns a number per variant.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExcelError {
    Null,  // #NULL!  -> 1
    Div0,  // #DIV/0! -> 2
    Value, // #VALUE! -> 3
    Ref,   // #REF!   -> 4
    Name,  // #NAME?  -> 5
    Num,   // #NUM!   -> 6
    Na,    // #N/A    -> 7
    /// A dynamic array that cannot spill: its range is blocked or too large.
    Spill, // #SPILL! -> 9
    /// A calculation Excel cannot do, such as FILTER with no match or an array with no element.
    Calc, // #CALC!  -> 14
}

impl ExcelError {
    /// Every error kind, in declaration order.
    pub const ALL: [ExcelError; 9] = [
        ExcelError::Null,
        ExcelError::Div0,
        ExcelError::Value,
        ExcelError::Ref,
        ExcelError::Name,
        ExcelError::Num,
        ExcelError::Na,
        ExcelError::Spill,
        ExcelError::Calc,
    ];

    /// The error whose `ERROR.TYPE` number is `code` (1 for `#NULL!` ... 7 for `#N/A`, 9 for
    /// `#SPILL!`, 14 for `#CALC!`): the inverse of [`ExcelError::to_type_code`].
    pub fn from_type_code(code: f64) -> Option<Self> {
        Self::ALL.into_iter().find(|e| e.to_type_code() == code)
    }

    pub fn to_type_code(self) -> f64 {
        match self {
            ExcelError::Null => 1.0,
            ExcelError::Div0 => 2.0,
            ExcelError::Value => 3.0,
            ExcelError::Ref => 4.0,
            ExcelError::Name => 5.0,
            ExcelError::Num => 6.0,
            ExcelError::Na => 7.0,
            ExcelError::Spill => 9.0,
            ExcelError::Calc => 14.0,
        }
    }

    /// The error value in English.
    ///
    /// Deliberately not localized. This is the form that goes on the wire, that
    /// [`ExcelError::from_legacy_string`] round-trips, and that generated code
    /// compares against; changing it with the caller's language would break all
    /// three. Use [`ExcelError::display_localized`] to show an error to a
    /// person.
    pub fn display(&self) -> &'static str {
        match self {
            ExcelError::Null => "#NULL!",
            ExcelError::Div0 => "#DIV/0!",
            ExcelError::Value => "#VALUE!",
            ExcelError::Ref => "#REF!",
            ExcelError::Name => "#NAME?",
            ExcelError::Num => "#NUM!",
            ExcelError::Na => "#N/A",
            ExcelError::Spill => "#SPILL!",
            ExcelError::Calc => "#CALC!",
        }
    }

    /// The error value as the given locale's Excel writes it — `#WERT!` in
    /// German, `#VALEUR!` in French.
    ///
    /// Excel translates its error values along with its interface, so a German
    /// user reading `#VALUE!` is reading something their spreadsheet would
    /// never show them. This is a presentation concern only: the wire format
    /// stays the typed [`ExcelError`], and localization happens at the display
    /// boundary.
    ///
    /// Languages Codcel has no table for fall back to the English values.
    pub fn display_localized(&self, locale: &'static Locale) -> &'static str {
        let e = &locale.errors;
        match self {
            ExcelError::Null => e.null,
            ExcelError::Div0 => e.div0,
            ExcelError::Value => e.value,
            ExcelError::Ref => e.r#ref,
            ExcelError::Name => e.name,
            ExcelError::Num => e.num,
            ExcelError::Na => e.na,
            ExcelError::Spill => e.spill,
            ExcelError::Calc => e.calc,
        }
    }

    pub fn from_legacy_string(s: &str) -> Option<Self> {
        match s {
            "#NULL!" => Some(ExcelError::Null),
            "#DIV/0!" => Some(ExcelError::Div0),
            "#VALUE!" => Some(ExcelError::Value),
            "#REF!" => Some(ExcelError::Ref),
            "#NAME?" => Some(ExcelError::Name),
            "#NUM!" => Some(ExcelError::Num),
            "#N/A" => Some(ExcelError::Na),
            "#SPILL!" => Some(ExcelError::Spill),
            "#CALC!" => Some(ExcelError::Calc),
            _ => None,
        }
    }
}

impl ExcelError {
    /// The kind of a failed calculation's error, read from its message.
    ///
    /// Errors travel as `Err(Box<dyn Error>)`, so the kind survives only in the message:
    /// [`err_to_box`] writes `#N/A (Excel error)`, and some functions start their message with the
    /// error value (`#VALUE! Substring not found.`). The first word that is an error value gives
    /// the kind; a message without one is `#VALUE!`, Excel's error for an argument a function
    /// cannot use.
    pub fn from_message(message: &str) -> Self {
        message
            .split_whitespace()
            .find_map(|word| ExcelError::from_legacy_string(word.trim_end_matches([':', ',', '.'])))
            .unwrap_or(ExcelError::Value)
    }

    /// [`ExcelError::from_message`] of an error.
    pub fn from_err(error: &(dyn Error + Send + Sync)) -> Self {
        Self::from_message(&error.to_string())
    }
}

/// The message of a failed calculation, starting with its Excel error value: `#N/A (Excel error)`
/// and `#VALUE! Substring not found.` are kept, and a message without an error value (`Cannot
/// convert "x" to a number`) gets the `#VALUE!` it stands for in front. Every language's
/// wrapper hands this message on, so code calling it can tell an `#N/A` from a `#DIV/0!`.
pub fn excel_error_message(error: &(dyn Error + Send + Sync)) -> String {
    let message = error.to_string();
    let has_error_value = message.split_whitespace().any(|word| {
        ExcelError::from_legacy_string(word.trim_end_matches([':', ',', '.'])).is_some()
    });
    if has_error_value {
        message
    } else {
        format!("{} {message}", ExcelError::Value.display())
    }
}

/// An error with messages a calculation gave before it failed (those a workbook's VBA shows with
/// `MsgBox`). It reads as the error alone.
#[derive(Debug)]
struct ErrorWithMessages {
    error: Box<dyn Error + Send + Sync>,
    messages: Vec<String>,
}

impl std::fmt::Display for ErrorWithMessages {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.error.fmt(f)
    }
}

impl Error for ErrorWithMessages {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(self.error.as_ref())
    }
}

/// `error` carrying `messages`, or itself when there are none.
pub fn with_messages(
    error: Box<dyn Error + Send + Sync>,
    messages: Vec<String>,
) -> Box<dyn Error + Send + Sync> {
    if messages.is_empty() {
        return error;
    }
    Box::new(ErrorWithMessages { error, messages })
}

/// The messages a failed calculation gave before its error, in order.
pub fn error_messages<'a>(error: &'a (dyn Error + Send + Sync + 'static)) -> &'a [String] {
    error
        .downcast_ref::<ErrorWithMessages>()
        .map_or(&[], |e| &e.messages)
}

pub fn err_to_box(e: ExcelError) -> Box<dyn Error + Send + Sync> {
    format!("{} (Excel error)", e.display()).into()
}

/// [`err_to_box`] with the error value and the suffix in the caller's language.
///
/// For a transport that already knows the reader's locale — a server handling
/// an `Accept-Language` header, say — so the message it returns is one the
/// reader's own Excel would have shown them.
pub fn err_to_box_localized(
    e: ExcelError,
    locale: &'static Locale,
) -> Box<dyn Error + Send + Sync> {
    format!("{} ({})", e.display_localized(locale), locale.errors.suffix).into()
}

/// Returns the specific Excel error kind for `value`, if any.
///
/// Recognizes:
/// - `Value::Error(e)` — the typed variant.
/// - `Value::F64`/`OptionF64` carrying `NaN` — how `NA()` and the padding cells of LINEST and
///   LOGEST carry `#N/A` inside the engine.
///
/// Text is never an error, even text that reads `#N/A`: in Excel `ISERROR("#N/A")` is FALSE, and
/// a workbook author who writes `IF(x, "N/A", …)` means the text.
pub fn error_type(value: &Value) -> Option<ExcelError> {
    match value {
        Value::Error(e) => Some(*e),
        Value::F64(v) if v.is_nan() => Some(ExcelError::Na),
        Value::OptionF64(Some(v)) if v.is_nan() => Some(ExcelError::Na),
        _ => None,
    }
}

/// Maps a failed coercion of `value` onto the Excel error Excel itself would raise.
///
/// An in-band `Value::Error` propagates unchanged; anything else that will not coerce
/// becomes `#VALUE!`. Use this instead of `.expect(...)` when a coercion sits somewhere
/// `?` cannot reach, so a bad cell yields an Excel error rather than aborting the process.
pub fn coercion_error(value: &Value) -> Box<dyn Error + Send + Sync> {
    err_to_box(error_type(value).unwrap_or(ExcelError::Value))
}

pub fn is_error(value: &Value) -> bool {
    error_type(value).is_some()
}

/// A cell of an array that a function chose the values of (`IF`, `CHOOSE`, `IFERROR`...): a blank
/// one is 0, so `=MIN(IF(A1:A3>0,B1:B3))` counts it. A single value stays blank.
pub fn chosen_cell(cell: Value) -> Value {
    if cell.is_none() {
        Value::F64(0.0)
    } else {
        cell
    }
}

/// The array case of `IFERROR` and `IFNA`: `value` with each cell that is an error (`#N/A` only
/// when `only_na`) replaced by `replacement`, or by the cell in the same place when that is an
/// array too. A single row or column of either is repeated along the other:
/// `=IFERROR(A1:A3/0,E1:G1)` is three rows of E1:G1. A cell with no replacement is `#N/A`, and so is
/// one past the end of `value`: `=IFERROR(A1:A2/1,E1:E3)` ends with E3. A single
/// value is given back unchanged.
pub fn replace_errors(value: Value, replacement: &Value, only_na: bool) -> Value {
    let is_replaced = |cell: &Value| match error_type(cell) {
        Some(error) => !only_na || error == ExcelError::Na,
        None => false,
    };
    let replacements = replacement.area_of_value().unwrap_or_default();
    let is_list = matches!(value, Value::VecValue(_) | Value::OptionVecValue(Some(_)));
    let mut rows = match value {
        Value::VecValue(cells) | Value::OptionVecValue(Some(cells)) => vec![cells],
        Value::AreaValue(rows) | Value::OptionAreaValue(Some(rows)) => rows,
        single => return single,
    };
    let (height, width) = (rows.len(), rows.first().map_or(0, Vec::len));
    let replacement_width = replacements.first().map_or(0, Vec::len);
    if width == 1 && replacement_width > 1 {
        for row in &mut rows {
            let cell = row.first().cloned().unwrap_or(Value::None);
            row.resize(replacement_width, cell);
        }
    }
    if height == 1 && replacements.len() > 1 && !is_list {
        let row = rows.first().cloned().unwrap_or_default();
        rows.resize(replacements.len(), row);
    }
    // A cell past the end of `value` is `#N/A`, and replaced as such.
    for row in &mut rows {
        row.resize(
            row.len().max(replacement_width),
            Value::Error(ExcelError::Na),
        );
    }
    let width = rows.first().map_or(0, Vec::len);
    if !is_list && rows.len() < replacements.len() {
        rows.resize(
            replacements.len(),
            vec![Value::Error(ExcelError::Na); width],
        );
    }
    let mut rows: Vec<Vec<Value>> = rows
        .into_iter()
        .enumerate()
        .map(|(row, cells)| {
            let from = replacements.get(if replacements.len() == 1 { 0 } else { row });
            let replace = |(column, cell): (usize, Value)| {
                if !is_replaced(&cell) {
                    return chosen_cell(cell);
                }
                let column = if replacement_width == 1 { 0 } else { column };
                from.and_then(|cells| cells.get(column))
                    .cloned()
                    .map_or(Value::Error(ExcelError::Na), chosen_cell)
            };
            cells.into_iter().enumerate().map(replace).collect()
        })
        .collect();
    if is_list {
        Value::VecValue(rows.pop().unwrap_or_default())
    } else {
        Value::AreaValue(rows)
    }
}

#[cfg(test)]
mod tests_localized {
    use super::*;
    use crate::locale;

    /// The English form is the wire format and must stay put: generated code
    /// compares against it and `from_legacy_string` parses it back.
    #[test]
    fn display_stays_english_and_round_trips() {
        for e in ExcelError::ALL {
            assert_eq!(ExcelError::from_legacy_string(e.display()), Some(e));
        }
        assert_eq!(ExcelError::Value.display(), "#VALUE!");
        assert_eq!(
            ExcelError::Value.display_localized(locale::english()),
            "#VALUE!"
        );
    }

    #[cfg(feature = "locale-data")]
    #[test]
    fn errors_are_localized_for_display() {
        assert_eq!(
            ExcelError::Value.display_localized(locale::lookup("de")),
            "#WERT!"
        );
        assert_eq!(
            ExcelError::Ref.display_localized(locale::lookup("de")),
            "#BEZUG!"
        );
        assert_eq!(
            ExcelError::Na.display_localized(locale::lookup("fr")),
            "#N/A"
        );
        assert_eq!(
            ExcelError::Num.display_localized(locale::lookup("pt")),
            "#NÚM!"
        );
    }

    /// A language with no table of its own reads the English values rather than
    /// showing a blank.
    #[cfg(feature = "locale-data")]
    #[test]
    fn an_untranslated_language_falls_back_to_english() {
        assert_eq!(
            ExcelError::Value.display_localized(locale::lookup("th")),
            "#VALUE!"
        );
    }

    #[cfg(feature = "locale-data")]
    #[test]
    fn boxed_errors_carry_the_localized_text() {
        let boxed = err_to_box_localized(ExcelError::Value, locale::lookup("de"));
        assert_eq!(boxed.to_string(), "#WERT! (Excel-Fehler)");
        assert_eq!(
            err_to_box(ExcelError::Value).to_string(),
            "#VALUE! (Excel error)"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_to_type_code() {
        assert_eq!(ExcelError::Null.to_type_code(), 1.0);
        assert_eq!(ExcelError::Div0.to_type_code(), 2.0);
        assert_eq!(ExcelError::Value.to_type_code(), 3.0);
        assert_eq!(ExcelError::Ref.to_type_code(), 4.0);
        assert_eq!(ExcelError::Name.to_type_code(), 5.0);
        assert_eq!(ExcelError::Num.to_type_code(), 6.0);
        assert_eq!(ExcelError::Na.to_type_code(), 7.0);
        assert_eq!(ExcelError::Spill.to_type_code(), 9.0);
        assert_eq!(ExcelError::Calc.to_type_code(), 14.0);
    }

    #[test]
    fn test_display_roundtrips_via_from_legacy_string() {
        for e in ExcelError::ALL {
            assert_eq!(ExcelError::from_legacy_string(e.display()), Some(e));
        }
    }

    #[test]
    fn test_from_legacy_string_unknown() {
        assert_eq!(ExcelError::from_legacy_string("hello"), None);
        assert_eq!(ExcelError::from_legacy_string(""), None);
        assert_eq!(ExcelError::from_legacy_string("#WHATEVER!"), None);
    }

    #[test]
    fn test_error_type_typed_variant() {
        assert_eq!(
            error_type(&Value::Error(ExcelError::Div0)),
            Some(ExcelError::Div0)
        );
    }

    #[test]
    fn test_error_type_legacy_nan() {
        assert_eq!(error_type(&Value::F64(f64::NAN)), Some(ExcelError::Na));
        assert_eq!(
            error_type(&Value::OptionF64(Some(f64::NAN))),
            Some(ExcelError::Na)
        );
    }

    #[test]
    fn test_error_type_non_error_values() {
        assert_eq!(error_type(&Value::F64(1.0)), None);
        assert_eq!(error_type(&Value::I32(0)), None);
        assert_eq!(error_type(&Value::Bool(true)), None);
        assert_eq!(error_type(&Value::String("hello".to_string())), None);
        assert_eq!(error_type(&Value::None), None);
    }

    #[test]
    fn test_is_error() {
        assert!(is_error(&Value::Error(ExcelError::Ref)));
        assert!(is_error(&Value::F64(f64::NAN)));
        assert!(!is_error(&Value::String("#REF!".to_string())));
        assert!(!is_error(&Value::F64(1.0)));
        assert!(!is_error(&Value::None));
    }

    #[test]
    fn from_message_reads_the_error_value_in_the_message() {
        let cases = [
            ("#N/A (Excel error)", ExcelError::Na),
            ("#VALUE! Substring not found.", ExcelError::Value),
            ("#N/A REGEXEXTRACT: No match found.", ExcelError::Na),
            ("INDEX: #REF!, row out of range", ExcelError::Ref),
            ("#DIV/0! (Excel error)", ExcelError::Div0),
        ];
        for (message, kind) in cases {
            assert_eq!(ExcelError::from_message(message), kind, "{message}");
        }
    }

    #[test]
    fn from_message_without_an_error_value_is_a_value_error() {
        assert_eq!(
            ExcelError::from_message("MATCH: Match type must be 0, 1 or -1"),
            ExcelError::Value
        );
        let boxed = err_to_box(ExcelError::Num);
        assert_eq!(ExcelError::from_err(boxed.as_ref()), ExcelError::Num);
    }

    #[test]
    fn text_is_never_an_error() {
        for text in ["#N/A", "N/A", "#VALUE!", "#DIV/0!"] {
            assert_eq!(error_type(&Value::String(text.to_string())), None);
            assert_eq!(
                error_type(&Value::OptionString(Some(text.to_string()))),
                None
            );
        }
        assert_eq!(
            error_type(&Value::Error(ExcelError::Na)),
            Some(ExcelError::Na)
        );
    }

    #[test]
    fn excel_error_message_always_starts_with_an_error_value() {
        let boxed = err_to_box(ExcelError::Na);
        assert_eq!(excel_error_message(boxed.as_ref()), "#N/A (Excel error)");
        let prose: Box<dyn Error + Send + Sync> = "Cannot convert \"x\" to a number".into();
        assert_eq!(
            excel_error_message(prose.as_ref()),
            "#VALUE! Cannot convert \"x\" to a number"
        );
        let coded: Box<dyn Error + Send + Sync> = "#DIV/0! Cannot divide by zero".into();
        assert_eq!(
            excel_error_message(coded.as_ref()),
            "#DIV/0! Cannot divide by zero"
        );
    }

    #[test]
    fn from_type_code_is_the_inverse_of_to_type_code() {
        for e in ExcelError::ALL {
            assert_eq!(ExcelError::from_type_code(e.to_type_code()), Some(e));
        }
        assert_eq!(ExcelError::from_type_code(0.0), None);
        assert_eq!(ExcelError::from_type_code(8.0), None);
        assert_eq!(ExcelError::from_type_code(9.0), Some(ExcelError::Spill));
        assert_eq!(ExcelError::from_type_code(14.0), Some(ExcelError::Calc));
    }
}

#[cfg(test)]
mod replace_errors_tests {
    use super::*;

    #[test]
    fn the_result_grows_to_the_size_of_the_replacement() {
        let number = |rows: &[&[i32]]| {
            Value::AreaValue(
                rows.iter()
                    .map(|row| row.iter().map(|v| Value::I32(*v)).collect())
                    .collect(),
            )
        };
        let error = Value::Error(ExcelError::Div0);
        // =IFERROR(A1:A2/{1;0},{10,20})
        let column = Value::AreaValue(vec![vec![Value::I32(1)], vec![error.clone()]]);
        assert_eq!(
            replace_errors(column, &number(&[&[10, 20]]), false),
            number(&[&[1, 1], &[10, 20]])
        );
        // =IFERROR(A1:A2,9) with A2 blank
        assert_eq!(
            replace_errors(
                Value::VecValue(vec![Value::I32(3), Value::None]),
                &Value::I32(9),
                false
            ),
            Value::VecValue(vec![Value::I32(3), Value::F64(0.0)]),
        );
        // =IFERROR(A1:A2,{10;20;30})
        assert_eq!(
            replace_errors(
                number(&[&[1], &[3]]),
                &number(&[&[10], &[20], &[30]]),
                false
            ),
            number(&[&[1], &[3], &[30]]),
        );
        // =IFERROR(5,{10;20}) is 5
        assert_eq!(
            replace_errors(Value::I32(5), &number(&[&[10], &[20]]), false),
            Value::I32(5)
        );
    }

    #[test]
    fn only_the_cells_with_an_error_are_replaced() {
        let cells = || {
            Value::VecValue(vec![
                Value::I32(1),
                Value::Error(ExcelError::Na),
                Value::Error(ExcelError::Value),
            ])
        };
        let zero = Value::I32(0);
        assert_eq!(
            replace_errors(cells(), &zero, false),
            Value::VecValue(vec![Value::I32(1), Value::I32(0), Value::I32(0)])
        );
        assert_eq!(
            replace_errors(cells(), &zero, true),
            Value::VecValue(vec![
                Value::I32(1),
                zero.clone(),
                Value::Error(ExcelError::Value)
            ])
        );
    }

    #[test]
    fn an_error_reads_the_same_with_its_messages() {
        let error = with_messages(err_to_box(ExcelError::Na), vec!["No rate".to_string()]);
        assert_eq!(error.to_string(), "#N/A (Excel error)");
        assert_eq!(ExcelError::from_err(error.as_ref()), ExcelError::Na);
        assert_eq!(error_messages(error.as_ref()), ["No rate"]);
        let plain = with_messages(err_to_box(ExcelError::Na), vec![]);
        assert!(error_messages(plain.as_ref()).is_empty());
    }
}
