// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

//! The criteria of COUNTIF, SUMIF, AVERAGEIF, the *IFS functions and the D* functions, parsed
//! once per call rather than once per cell.
//!
//! Each of those functions tests every cell of a range against a criteria string such as
//! `">2"` or `"a*"`. [`Criterion::matches`] gives the same answer as lowercasing a text cell and
//! calling [`compare`] with the lowercased criteria, which is what the functions did before,
//! but the criteria's number and boolean readings are worked out once, and a
//! number or text cell is compared without allocating. Cells of any other kind still go
//! through [`compare`].

use std::cmp::Ordering;

use crate::condition::{parse_condition, Condition};
use crate::excel_error::ExcelError;
use crate::match_type_and_compare_macro::compare;
use crate::text::typed_number::is_currency_symbol;
use crate::text_base::xlsx_value;
use crate::value::Value;
use crate::value_format::ValueFormat;

/// A parsed criteria string.
pub(crate) struct Criterion {
    operator: Condition,
    /// The value to compare against, lowercased, as `compare` takes it.
    rhs: Value,
    /// The value as text: what `rhs.string()` gives.
    text: String,
    /// The pattern, when the operator is `=` or `<>` and the text has a `*` or `?`.
    wildcard: Option<Vec<Pattern>>,
    /// `rhs.f64()` and `rhs.bool()`, or `None` where they fail.
    number: Option<f64>,
    boolean: Option<bool>,
    /// The criteria is `"="`, which only a cell without a value meets.
    blank: bool,
    /// The criteria is `"<>"`, which every other cell meets, empty text included.
    not_blank: bool,
    /// The criteria's value is an error (`"#N/A"`, `"<>#N/A"`).
    error: Option<ExcelError>,
    /// The criteria's value is a number (`">2"`, not `">TRUE"` or `">a"`). Excel compares a
    /// number only with numbers: `COUNTIF(A1:A5, ">2")` counts no text and no TRUE.
    numeric: bool,
}

impl Criterion {
    /// Parses `criteria`, a string such as `">=2"`, `"<>abc"` or `"a*"`.
    pub(crate) fn new(criteria: &str, value_format: &ValueFormat) -> Self {
        let (operator, comparison_value) = parse_condition(criteria);
        let text = comparison_value.to_lowercase();
        let rhs = Value::String(text.clone());
        let wildcard = (matches!(operator, Condition::Equal | Condition::NotEqual)
            && text.contains(['*', '?']))
        .then(|| pattern(&text));
        let number = number_of(&rhs, value_format);
        let numeric = !matches!(text.as_str(), "true" | "false") && number.is_some();
        Criterion {
            blank: criteria == "=",
            not_blank: criteria == "<>",
            error: ExcelError::from_legacy_string(&comparison_value.to_uppercase()),
            numeric,
            number,
            boolean: rhs.bool(value_format).ok(),
            operator,
            rhs,
            text,
            wildcard,
        }
    }

    /// A criteria of a D* function: text without an operator is the start of the text to find, so
    /// `"al"` finds Alice, and `"=al"` only Al.
    pub(crate) fn of_database(criteria: &str, value_format: &ValueFormat) -> Self {
        let criterion = Criterion::new(criteria, value_format);
        let is_text = !criterion.numeric && !criterion.is_logical() && criterion.error.is_none();
        if is_text && !criteria.starts_with(['=', '<', '>']) {
            return Criterion::new(&format!("{criteria}*"), value_format);
        }
        criterion
    }

    /// Whether `cell` meets the criterion. Text is compared without regard to case.
    pub(crate) fn matches(&self, cell: &Value, value_format: &ValueFormat) -> bool {
        if self.blank {
            return cell.is_none();
        }
        if self.not_blank {
            return !cell.is_none();
        }
        let error = match cell {
            Value::Error(error) => Some(*error),
            // `NA()`
            Value::F64(number) if number.is_nan() => Some(ExcelError::Na),
            _ => None,
        };
        // An error is equal to the same error only, and is never less or greater than anything.
        if error.is_some() || self.error.is_some() {
            return match self.operator {
                Condition::Equal => error == self.error,
                Condition::NotEqual => error != self.error,
                _ => false,
            };
        }
        // Only text has the characters of a pattern: `"1*"` does not find 12.
        if let Some(pattern) = &self.wildcard {
            let met = match cell {
                Value::String(text) | Value::OptionString(Some(text)) => {
                    wildcard_matches(pattern, &text.to_lowercase())
                }
                _ => false,
            };
            return met == (self.operator == Condition::Equal);
        }
        match cell {
            Value::F64(lhs) => self.with_text_fallback(cell, value_format, |c| {
                c.number.map(|rhs| c.holds(lhs.partial_cmp(&rhs)))
            }),
            Value::I32(lhs) => self.with_text_fallback(cell, value_format, |c| {
                c.number
                    .map(|rhs| c.holds(f64::from(*lhs).partial_cmp(&rhs)))
            }),
            // A logical value or a blank is never equal to, less or greater than a number
            // (`COUNTIF(A1:A5, "<5")` counts no blank).
            Value::Bool(_) | Value::None if self.numeric => self.operator == Condition::NotEqual,
            // Nor is a blank less or greater than text.
            Value::None if self.is_ordering() => false,
            Value::Bool(lhs) => self.with_text_fallback(cell, value_format, |c| {
                c.boolean.map(|rhs| c.holds(lhs.partial_cmp(&rhs)))
            }),
            Value::String(text) => {
                // Text is equal to a number when it can be read as it (`=2` matches the texts "2" and
                // "2.0"), but it is also `<>2`. It is never less or greater than a number.
                if let (true, Some(number)) = (self.numeric, self.number) {
                    return match self.operator {
                        Condition::Equal => number_of(cell, value_format) == Some(number),
                        Condition::NotEqual => true,
                        _ => false,
                    };
                }
                // The text "TRUE" is not the logical value.
                if self.is_logical() {
                    return self.operator == Condition::NotEqual;
                }
                if text.is_ascii() {
                    let lowered = text.bytes().map(|b| b.to_ascii_lowercase());
                    self.holds(Some(lowered.cmp(self.text.bytes())))
                } else {
                    self.holds(Some(text.to_lowercase().as_str().cmp(self.text.as_str())))
                }
            }
            other => self.compare_generic(other, value_format),
        }
    }

    /// The comparison `compare` makes for a number, whole number or boolean cell: by value when
    /// the criteria reads as the cell's type (`typed`), otherwise as text.
    fn with_text_fallback(
        &self,
        cell: &Value,
        value_format: &ValueFormat,
        typed: impl Fn(&Self) -> Option<bool>,
    ) -> bool {
        if let Some(result) = typed(self) {
            return result;
        }
        // A number is never less or greater than text.
        if self.is_ordering() {
            return false;
        }
        cell.string(value_format)
            .is_ok_and(|text| self.holds(Some(text.as_str().cmp(self.text.as_str()))))
    }

    /// The criteria's value is `TRUE` or `FALSE`.
    fn is_logical(&self) -> bool {
        matches!(self.text.as_str(), "true" | "false")
    }

    /// `<`, `>`, `<=` or `>=`.
    fn is_ordering(&self) -> bool {
        matches!(
            self.operator,
            Condition::LessThan
                | Condition::GreaterThan
                | Condition::LessThanOrEqual
                | Condition::GreaterThanOrEqual
        )
    }

    /// Whether the operator holds for `ordering` (`None`: the values are unordered, as NaN is).
    fn holds(&self, ordering: Option<Ordering>) -> bool {
        match (&self.operator, ordering) {
            (Condition::Equal, Some(o)) => o == Ordering::Equal,
            (Condition::NotEqual, Some(o)) => o != Ordering::Equal,
            (Condition::LessThan, Some(o)) => o == Ordering::Less,
            (Condition::GreaterThan, Some(o)) => o == Ordering::Greater,
            (Condition::LessThanOrEqual, Some(o)) => o != Ordering::Greater,
            (Condition::GreaterThanOrEqual, Some(o)) => o != Ordering::Less,
            (Condition::NotEqual, None) => true,
            (_, None) => false,
        }
    }

    /// The earlier comparison, for cells of any other kind.
    fn compare_generic(&self, cell: &Value, value_format: &ValueFormat) -> bool {
        let lhs = case_insensitive_cell(cell, value_format);
        compare(&lhs, &self.rhs, &self.operator, value_format)
            .map(|result| result.bool(value_format).unwrap_or(false))
            .unwrap_or(false)
    }
}

/// The number of a criteria's value or of a cell. A text is read as Excel reads one that is typed in a
/// cell: `"1 Jan 2024"`, `"10:30"`, `"(15)"`, `"8000%"` and `"1,000"` are numbers. A text with a
/// currency symbol is not read here.
fn number_of(value: &Value, value_format: &ValueFormat) -> Option<f64> {
    if let Ok(number) = value.f64(value_format) {
        return Some(number);
    }
    let Value::String(text) = value else {
        return None;
    };
    // Every date, time and number has a digit: most texts are done here.
    if text.len() > 40 || !text.bytes().any(|b| b.is_ascii_digit()) {
        return None;
    }
    xlsx_value(value, value_format)
        .ok()
        .filter(|_| !text.contains(is_currency_symbol))
}

/// `condition` with an error in it as its text, so that `COUNTIF(A1:A9,#N/A)` counts the cells with
/// that error, as in Excel, where another function would fail. A blank cell as the condition is the
/// number 0: `COUNTIF(A1:A9,Z1)` counts zeros, not the blank cells that `COUNTIF(A1:A9,"")` counts.
pub(crate) fn readable_condition(condition: Value) -> Value {
    match condition {
        blank if blank.is_none() => Value::F64(0.0),
        Value::Error(error) => Value::String(error.display().to_string()),
        Value::F64(number) if number.is_nan() => readable_condition(Value::Error(ExcelError::Na)),
        Value::VecValue(cells) => {
            Value::VecValue(cells.into_iter().map(readable_condition).collect())
        }
        Value::AreaValue(rows) => {
            let row = |cells: Vec<Value>| cells.into_iter().map(readable_condition).collect();
            Value::AreaValue(rows.into_iter().map(row).collect())
        }
        other => other,
    }
}

/// Lowercases a text cell for case-insensitive matching. Other values are returned as they are.
pub(crate) fn case_insensitive_cell(value: &Value, value_format: &ValueFormat) -> Value {
    if value.is_string() {
        if let Ok(s) = value.string(value_format) {
            return Value::String(s.to_lowercase());
        }
    }
    value.clone()
}

/// A part of a pattern.
enum Pattern {
    /// `*`: any text, or none.
    Any,
    /// `?`: any one character.
    One,
    Char(char),
}

/// The parts of `text`. A `*`, `?` or `~` after a `~` is that character itself.
fn pattern(text: &str) -> Vec<Pattern> {
    let mut parts = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(char) = chars.next() {
        parts.push(match char {
            '*' => Pattern::Any,
            '?' => Pattern::One,
            '~' => {
                let literal = chars.next_if(|next| matches!(next, '*' | '?' | '~'));
                Pattern::Char(literal.unwrap_or(char))
            }
            char => Pattern::Char(char),
        });
    }
    parts
}

fn wildcard_matches(pattern: &[Pattern], text: &str) -> bool {
    let text: Vec<char> = text.chars().collect();
    let (mut t, mut p) = (0, 0);
    // The last `*`, and where the text after it starts: moved on when what follows does not match.
    let mut last_any = None;
    while t < text.len() {
        match pattern.get(p) {
            Some(Pattern::Any) => {
                last_any = Some((p, t));
                p += 1;
            }
            Some(Pattern::One) => (t, p) = (t + 1, p + 1),
            Some(Pattern::Char(char)) if *char == text[t] => (t, p) = (t + 1, p + 1),
            _ => {
                let Some((any, start)) = last_any else {
                    return false;
                };
                last_any = Some((any, start + 1));
                (t, p) = (start + 1, any + 1);
            }
        }
    }
    pattern[p..].iter().all(|part| matches!(part, Pattern::Any))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{NaiveTime, TimeZone, Utc};

    /// What the criteria functions computed before: lowercase the cell, then `compare`.
    fn earlier(cell: &Value, criteria: &str, value_format: &ValueFormat) -> bool {
        let (operator, comparison_value) = parse_condition(criteria);
        let rhs = Value::String(comparison_value.to_lowercase());
        let lhs = case_insensitive_cell(cell, value_format);
        compare(&lhs, &rhs, &operator, value_format)
            .map(|result| result.bool(value_format).unwrap_or(false))
            .unwrap_or(false)
    }

    fn cells() -> Vec<Value> {
        let s = |v: &str| Value::String(v.to_string());
        vec![
            Value::F64(0.0),
            Value::F64(-0.0),
            Value::F64(2.0),
            Value::F64(2.5),
            Value::F64(-3.25),
            Value::F64(1e15),
            Value::F64(f64::NAN),
            Value::F64(12345.678),
            Value::I32(0),
            Value::I32(2),
            Value::I32(3),
            Value::I32(-7),
            Value::Bool(true),
            Value::Bool(false),
            s(""),
            s("abc"),
            s("ABC"),
            s("Abd"),
            s("a"),
            s("b"),
            s("2"),
            s("2.5"),
            s(" 2"),
            s("true"),
            s("TRUE"),
            s("Ünïcödé café"),
            s("ÜNÏCÖDÉ CAFÉ"),
            s("ΣΑΣ"),
            s("straße"),
            s("a*c"),
            s("x?y"),
            s("~"),
            Value::None,
            Value::OptionF64(None),
            Value::OptionF64(Some(2.0)),
            Value::OptionI32(Some(2)),
            Value::OptionString(Some("ABC".into())),
            Value::OptionString(None),
            Value::OptionBool(Some(true)),
            Value::Error(ExcelError::Na),
            Value::ChronoDateTime(
                Utc.with_ymd_and_hms(2024, 1, 5, 0, 0, 0)
                    .single()
                    .expect("a valid date"),
            ),
            Value::Time(NaiveTime::from_hms_opt(12, 0, 0).unwrap()),
            Value::VecValue(vec![Value::F64(2.0), s("abc")]),
            Value::AreaValue(vec![vec![s("ABC")]]),
        ]
    }

    fn criteria() -> Vec<String> {
        let mut out = Vec::new();
        for op in ["", "=", "<>", "<", ">", "<=", ">="] {
            for value in [
                "",
                "0",
                "-0",
                "2",
                "2.0",
                "2.5",
                "-3.25",
                "3",
                "1e15",
                "abc",
                "ABC",
                "ab",
                "abd",
                "a*",
                "*c",
                "a?c",
                "?",
                "*",
                "**",
                "a**",
                "*?",
                "true",
                "FALSE",
                "Ünïcödé café",
                "σας",
                "STRASSE",
                "straße",
                " 2 ",
                "2,5",
                "~",
                "a~*c",
                "45296",
            ] {
                out.push(format!("{op}{value}"));
            }
        }
        out
    }

    #[test]
    fn an_equals_sign_alone_is_a_blank() {
        let value_format = ValueFormat::default();
        let criterion = Criterion::new("=", &value_format);
        assert!(criterion.matches(&Value::None, &value_format));
        assert!(!criterion.matches(&Value::String("a".to_string()), &value_format));
        assert!(!criterion.matches(&Value::F64(0.0), &value_format));
    }

    #[test]
    fn matches_the_earlier_comparison() {
        let comma_decimal = ValueFormat {
            decimal_separator: ",".to_string(),
            ..Default::default()
        };
        for value_format in [ValueFormat::default(), comma_decimal] {
            for criteria in criteria() {
                let criterion = Criterion::new(&criteria, &value_format);
                for cell in cells() {
                    // Where Excel compares a number only with numbers, the earlier comparison
                    // (which read both as text) was wrong: see `numbers_compare_only_with_numbers`.
                    // `=` alone looks for blanks: see `an_equals_sign_alone_is_a_blank`.
                    let is_nan = matches!(&cell, Value::F64(number) if number.is_nan());
                    let by_design = criterion.blank
                        || criterion.not_blank
                        || is_nan
                        || matches!(cell, Value::Error(_))
                        // See `a_pattern_finds_the_text_that_excel_finds`.
                        || criterion.wildcard.is_some()
                        || match &cell {
                                Value::Bool(_) | Value::OptionBool(Some(_)) => {
                                    criterion.numeric
                                        || (criterion.boolean.is_none() && criterion.is_ordering())
                                }
                                // No blank is less or greater than text.
                                Value::None => criterion.numeric || criterion.is_ordering(),
                                Value::String(_) | Value::OptionString(Some(_)) => {
                                    criterion.numeric || criterion.is_logical()
                                }
                                Value::F64(_) => {
                                    criterion.number.is_none() && criterion.is_ordering()
                                }
                                // The earlier comparison read only criteria written as whole numbers.
                                Value::I32(_) => criterion.text.parse::<i32>().is_err(),
                                _ => false,
                            };
                    if by_design {
                        continue;
                    }
                    assert_eq!(
                        criterion.matches(&cell, &value_format),
                        earlier(&cell, &criteria, &value_format),
                        "{cell:?} against {criteria:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_date_a_time_or_a_number_in_text_is_read_as_typed() {
        let vf = ValueFormat::default();
        let texts = [
            "10:30",
            "1 Jan 2024",
            "(15)",
            "8000%",
            "1,000",
            "2024-01-01",
            "Jan 2024",
            "1e3",
            "-15",
            "x1",
        ];
        let count = |criteria: &str| {
            let criterion = Criterion::new(criteria, &vf);
            let cells = texts.iter().map(|text| Value::String(text.to_string()));
            cells.filter(|cell| criterion.matches(cell, &vf)).count()
        };
        // Excel's counts of these texts.
        for (criteria, expected) in [
            ("10:30", 1),
            ("1 Jan 2024", 3),
            ("45292", 3),
            ("(15)", 2),
            ("8000%", 1),
            ("80", 1),
            ("1,000", 2),
            ("<>1 Jan 2024", 10),
            (">1 Jan 2020", 0),
            ("x1", 1),
        ] {
            assert_eq!(count(criteria), expected, "{criteria}");
        }
        let later = Criterion::new(">=9 Jan 2024", &vf);
        assert!(later.matches(&Value::F64(45300.0), &vf));
        assert!(!later.matches(&Value::F64(45299.0), &vf));
    }

    #[test]
    fn numbers_compare_only_with_numbers() {
        let vf = ValueFormat::default();
        let count = |criteria: &str| {
            let c = Criterion::new(criteria, &vf);
            let cells = [
                Value::F64(1.0),
                Value::String("x".into()),
                Value::Bool(true),
                Value::None,
                Value::F64(3.0),
            ];
            cells.iter().filter(|cell| c.matches(cell, &vf)).count()
        };
        // Excel: COUNTIF({1;"x";TRUE;blank;3}, ">2") is 1.
        assert_eq!(count(">2"), 1);
        assert_eq!(count("<5"), 2);
        // "<>2" counts everything that isn't 2, text, logical values and blanks included.
        assert_eq!(count("<>2"), 5);
        // Text compares with text: "x" > "a".
        assert_eq!(count(">a"), 1);
        assert!(Criterion::new("2", &vf).matches(&Value::String("2".into()), &vf));
    }

    #[test]
    fn errors_logical_values_and_text_meet_only_their_own_criteria() {
        let vf = ValueFormat::default();
        let text = |text: &str| Value::String(text.into());
        let cells = [
            Value::F64(7.0),
            Value::I32(7),
            text("7"),
            text("7.0"),
            Value::Error(ExcelError::Na),
            Value::F64(f64::NAN),
            Value::Error(ExcelError::Div0),
            text("#N/A"),
            Value::Bool(true),
            text("TRUE"),
            Value::None,
            text(""),
            text("x"),
        ];
        let met = |criteria: &str| {
            let criterion = Criterion::new(criteria, &vf);
            let met = cells
                .iter()
                .enumerate()
                .filter(|(_, cell)| criterion.matches(cell, &vf));
            met.map(|(index, _)| index).collect::<Vec<_>>()
        };
        let all_but = |left_out: &[usize]| {
            (0..cells.len())
                .filter(|i| !left_out.contains(i))
                .collect::<Vec<_>>()
        };
        assert_eq!(met("7"), [0, 1, 2, 3]);
        assert_eq!(met("<>7"), all_but(&[0, 1]));
        assert_eq!(met(">6.5"), [0, 1]);
        assert_eq!(met("#N/A"), [4, 5]);
        assert_eq!(met("<>#N/A"), all_but(&[4, 5]));
        assert_eq!(met("=#DIV/0!"), [6]);
        assert!(met(">#N/A").is_empty());
        assert_eq!(met("TRUE"), [8]);
        assert_eq!(met("<>TRUE"), all_but(&[8]));
        assert_eq!(met("="), [10]);
        assert_eq!(met("<>"), all_but(&[10]));
        assert_eq!(met("<>x"), all_but(&[12]));
    }

    /// The rows are what Excel's SUMIF and DSUM gave for the same cells.
    #[test]
    fn a_pattern_finds_the_text_that_excel_finds() {
        let vf = ValueFormat::default();
        let text = |text: &str| Value::String(text.into());
        let met = |cells: &[Value], criterion: Criterion| {
            let cells = cells.iter().enumerate();
            let met = cells.filter(|(_, cell)| criterion.matches(cell, &vf));
            met.map(|(index, _)| index).collect::<Vec<_>>()
        };
        let cells = [
            text("Alice"),
            text("a"),
            text("Bob"),
            text("12"),
            Value::F64(12.0),
            text("a*b"),
            text("axb"),
            text(""),
            Value::None,
            Value::Bool(true),
            text("a~b"),
            text("a?"),
            text("~"),
            Value::Error(ExcelError::Div0),
            text("a*"),
        ];
        for (criteria, expected) in [
            ("1*", vec![3]),
            ("*", vec![0, 1, 2, 3, 5, 6, 7, 10, 11, 12, 14]),
            ("<>*", vec![4, 8, 9, 13]),
            ("?*", vec![0, 1, 2, 3, 5, 6, 10, 11, 12, 14]),
            ("=*b", vec![2, 5, 6, 10]),
            ("<>*b", vec![0, 1, 3, 4, 7, 8, 9, 11, 12, 13, 14]),
            ("a~*b", vec![5]),
            (
                "<>a~*b",
                vec![0, 1, 2, 3, 4, 6, 7, 8, 9, 10, 11, 12, 13, 14],
            ),
            ("a~*", vec![14]),
            ("a~**", vec![5, 14]),
            ("~", vec![12]),
            ("a~", vec![]),
            ("a~b", vec![10]),
            ("a~~b", vec![]),
            ("a~?", vec![11]),
            ("a?", vec![11, 14]),
            ("T*", vec![]),
            ("#*", vec![]),
        ] {
            assert_eq!(
                met(&cells, Criterion::new(criteria, &vf)),
                expected,
                "{criteria}"
            );
        }

        let cells = [
            text("Alice"),
            text("a"),
            text("Al"),
            text("Bob"),
            text("bobby"),
            text("12"),
            text("a*b"),
            text(""),
            text("ab"),
            Value::None,
            text("TRUE"),
            Value::F64(12.0),
            Value::Bool(true),
            Value::F64(120.0),
        ];
        for (criteria, expected) in [
            ("a", vec![0, 1, 2, 6, 8]),
            ("=a", vec![1]),
            ("<>a", vec![0, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13]),
            ("AL", vec![0, 2]),
            ("a*", vec![0, 1, 2, 6, 8]),
            ("*b", vec![3, 4, 6, 8]),
            ("=*b", vec![3, 6, 8]),
            ("?b", vec![8]),
            ("a~*", vec![6]),
            ("12", vec![5, 11]),
            ("1", vec![]),
            ("bob", vec![3, 4]),
            ("TRUE", vec![12]),
            ("a ", vec![]),
            ("b?b", vec![3, 4]),
        ] {
            assert_eq!(
                met(&cells, Criterion::of_database(criteria, &vf)),
                expected,
                "{criteria}"
            );
        }
    }
}
