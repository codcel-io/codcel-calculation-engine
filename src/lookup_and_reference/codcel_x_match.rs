// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::lookup_and_reference::lookup_match::{
    excel_equals, lookup_number, lookup_text, LookupMatcher,
};
use crate::value::Value;
use crate::value_format::ValueFormat;
use regex::Regex;
use std::cmp::Ordering;
use std::error::Error;

#[derive(Debug, Clone, Copy)]
pub enum XMatchMode {
    ExactMatch = 0,
    ExactMatchOrNextSmaller = -1,
    ExactMatchOrNextLarger = 1,
    WildcardMatch = 2,
    RegexMatch = 3,
}

#[derive(Debug, Clone, Copy)]
pub enum SearchMode {
    FirstToLast = 1,
    LastToFirst = -1,
    BinarySearchAscending = 2,
    BinarySearchDescending = -2,
}

/// The text of a value, as a regular expression sees it.
fn text_of(value: &Value) -> String {
    value.string(&ValueFormat::default()).unwrap_or_default()
}

/// Returns the 1-based position of `lookup_value` in `lookup_array`, mirroring Excel's `XMATCH`.
///
/// `match_mode` defaults to `0` (exact). Use `-1` for exact or next smaller, `1` for exact or next
/// larger, `2` for wildcard pattern matching, and `3` for a regular expression. Text ignores case,
/// except with a regular expression.
/// `search_mode` defaults to `1` (first to last) but also supports `-1` (last to first),
/// `2` (binary search on ascending data), and `-2` (binary search on descending data). Only
/// the binary searches need sorted cells.
///
/// # Errors
/// Returns an error when the array is empty, an invalid mode is supplied, or no match can be found.
pub fn codcel_x_match(
    lookup_value: Value,
    lookup_array: Vec<Value>,
    match_mode: Option<i32>,
    search_mode: Option<i32>,
) -> Result<i32, Box<dyn Error + Send + Sync>> {
    if lookup_array.is_empty() {
        return Err("#N/A XMATCH: Array cannot be empty".into());
    }

    let match_mode = match match_mode.unwrap_or(0) {
        0 => XMatchMode::ExactMatch,
        -1 => XMatchMode::ExactMatchOrNextSmaller,
        1 => XMatchMode::ExactMatchOrNextLarger,
        2 => XMatchMode::WildcardMatch,
        3 => XMatchMode::RegexMatch,
        _ => return Err("XMATCH: Match mode must be 0, 1, -1, 2 or 3".into()),
    };
    let search_mode = match search_mode.unwrap_or(1) {
        1 => SearchMode::FirstToLast,
        -1 => SearchMode::LastToFirst,
        2 => SearchMode::BinarySearchAscending,
        -2 => SearchMode::BinarySearchDescending,
        _ => return Err("XMATCH: Search mode must be 1, -1, 2, or -2".into()),
    };

    let position = match (match_mode, search_mode) {
        // A pattern has no place in sorted cells.
        (
            XMatchMode::WildcardMatch | XMatchMode::RegexMatch,
            SearchMode::BinarySearchAscending | SearchMode::BinarySearchDescending,
        ) => return Err("#VALUE! XMATCH: A pattern match has no binary search".into()),
        (XMatchMode::RegexMatch, _) => {
            let pattern = Regex::new(&text_of(&lookup_value))
                .map_err(|e| format!("#VALUE! XMATCH: Invalid regular expression: {e}"))?;
            let found = |cell: &Value| !cell.is_none() && pattern.is_match(&text_of(cell));
            match search_mode {
                SearchMode::LastToFirst => lookup_array.iter().rposition(found),
                _ => lookup_array.iter().position(found),
            }
        }
        (XMatchMode::WildcardMatch, _) => {
            let matcher = LookupMatcher::new(&lookup_value)?;
            let found = |cell: &Value| are_blank(&lookup_value, cell) || matcher.matches(cell);
            match search_mode {
                SearchMode::LastToFirst => lookup_array.iter().rposition(found),
                _ => lookup_array.iter().position(found),
            }
        }
        (_, SearchMode::BinarySearchAscending | SearchMode::BinarySearchDescending) => {
            binary_search(&lookup_value, &lookup_array, match_mode, search_mode)
        }
        _ => linear_search(&lookup_value, &lookup_array, match_mode, search_mode),
    };

    position.map(|position| position as i32 + 1).ok_or_else(|| {
        match match_mode {
            XMatchMode::ExactMatch => "#N/A XMATCH: Exact match not found",
            XMatchMode::ExactMatchOrNextSmaller => "#N/A XMATCH: No smaller or equal match found",
            XMatchMode::ExactMatchOrNextLarger => "#N/A XMATCH: No larger or equal match found",
            XMatchMode::RegexMatch => "#N/A XMATCH: No match for the regular expression found",
            XMatchMode::WildcardMatch => "#N/A XMATCH: No wildcard match found",
        }
        .into()
    })
}

/// Whether both are blank: a blank finds a blank cell, and nothing else does.
fn are_blank(lookup_value: &Value, cell: &Value) -> bool {
    lookup_value.is_none() && cell.is_none()
}

/// The order of two values in Excel's lookups: numbers, then text (ignoring case), then `FALSE` and
/// `TRUE`. `None` for a blank or an error, which has no place in it.
pub(crate) fn lookup_order(a: &Value, b: &Value) -> Option<Ordering> {
    if are_blank(a, b) || excel_equals(a, b) {
        return Some(Ordering::Equal);
    }
    let (rank_a, rank_b) = (rank(a)?, rank(b)?);
    if rank_a != rank_b {
        return Some(rank_a.cmp(&rank_b));
    }
    match (
        lookup_text(a),
        lookup_text(b),
        lookup_number(a),
        lookup_number(b),
    ) {
        (Some(a), Some(b), _, _) => Some(a.to_lowercase().cmp(&b.to_lowercase())),
        (_, _, Some(a), Some(b)) => a.partial_cmp(&b),
        _ => a.partial_cmp(b),
    }
}

pub(crate) fn rank(value: &Value) -> Option<u8> {
    match value {
        value if value.is_none() => None,
        Value::Bool(_) | Value::OptionBool(_) => Some(2),
        value if lookup_text(value).is_some() => Some(1),
        Value::Error(_) | Value::VecValue(_) | Value::AreaValue(_) => None,
        _ => Some(0),
    }
}

/// The index of the first cell (or the last, for `LastToFirst`) equal to the lookup value or,
/// where `match_mode` asks for it and there is none, of the nearest below or above it. The cells
/// need not be sorted.
fn linear_search(
    lookup_value: &Value,
    cells: &[Value],
    match_mode: XMatchMode,
    search_mode: SearchMode,
) -> Option<usize> {
    let wanted = match match_mode {
        XMatchMode::ExactMatchOrNextSmaller => Some(Ordering::Less),
        XMatchMode::ExactMatchOrNextLarger => Some(Ordering::Greater),
        _ => None,
    };
    let mut nearest: Option<(usize, &Value)> = None;
    let mut visit = |index: usize, cell| {
        let order = lookup_order(cell, lookup_value)?;
        if order == Ordering::Equal {
            return Some(index);
        }
        if Some(order) == wanted
            && nearest.is_none_or(|(_, best)| lookup_order(best, cell) == Some(order))
        {
            nearest = Some((index, cell));
        }
        None
    };
    let exact = match search_mode {
        SearchMode::LastToFirst => cells
            .iter()
            .enumerate()
            .rev()
            .find_map(|(index, cell)| visit(index, cell)),
        _ => cells
            .iter()
            .enumerate()
            .find_map(|(index, cell)| visit(index, cell)),
    };
    exact.or(nearest.map(|(index, _)| index))
}

/// The same for cells sorted as `search_mode` says. `None` when a cell cannot be compared.
fn binary_search(
    lookup_value: &Value,
    cells: &[Value],
    match_mode: XMatchMode,
    search_mode: SearchMode,
) -> Option<usize> {
    let descending = matches!(search_mode, SearchMode::BinarySearchDescending);
    let (mut left, mut right) = (0, cells.len());
    let (mut smaller, mut larger) = (None, None);
    while left < right {
        let middle = left + (right - left) / 2;
        let order = lookup_order(cells.get(middle)?, lookup_value)?;
        match order {
            Ordering::Equal => return Some(middle),
            Ordering::Less => smaller = Some(middle),
            Ordering::Greater => larger = Some(middle),
        }
        if (order == Ordering::Less) != descending {
            left = middle + 1;
        } else {
            right = middle;
        }
    }
    match match_mode {
        XMatchMode::ExactMatchOrNextSmaller => smaller,
        XMatchMode::ExactMatchOrNextLarger => larger,
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Excel's results (range-inputs, `Mixed...`) for numbers, text, a blank and a
    /// boolean in one range.
    #[test]
    fn mixed_cells_are_ordered_as_in_excel() {
        let text = |text: &str| Value::String(text.to_string());
        let cells = [
            Value::F64(3.0),
            text("abc"),
            Value::None,
            Value::Bool(true),
            Value::F64(-2.0),
            text("Abd"),
            text("4"),
            Value::F64(7.0),
        ];
        let cases = [
            (Value::I32(4), -1, 1, Some(1)),
            (Value::I32(-5), -1, 1, None),
            (Value::I32(4), 1, 1, Some(8)),
            (Value::I32(8), 1, 1, Some(7)),
            (text("ABC"), 0, 1, Some(2)),
            (text("abcd"), -1, 1, Some(2)),
            (text("0"), -1, 1, Some(8)),
            (text("abcd"), 1, 1, Some(6)),
            (text("b"), 1, 1, Some(4)),
            (Value::Bool(true), -1, 1, Some(4)),
            (Value::Bool(false), -1, 1, Some(6)),
            (Value::Bool(false), 1, 1, Some(4)),
            (Value::None, -1, 1, Some(3)),
            (Value::None, 1, 1, Some(3)),
            (Value::None, 2, 1, Some(3)),
            (text("AB?"), 2, 1, Some(2)),
            (Value::I32(4), 2, 1, None),
            (text("*"), 2, 1, Some(2)),
            (text("~*"), 2, 1, None),
            (text("ab*"), 2, -1, Some(6)),
            (Value::I32(1), 0, 1, None),
            (Value::I32(4), -1, -1, Some(1)),
        ];
        for (value, match_mode, search_mode, expected) in cases {
            let found = codcel_x_match(
                value.clone(),
                cells.to_vec(),
                Some(match_mode),
                Some(search_mode),
            );
            assert_eq!(found.ok(), expected, "{value:?} {match_mode} {search_mode}");
        }
    }

    #[test]
    fn test_xmatch_exact_match() {
        let lookup_array = vec![Value::I32(1), Value::I32(2), Value::I32(3)];
        let result = codcel_x_match(Value::I32(2), lookup_array, Some(0), None);
        assert_eq!(result.unwrap(), 2);
    }

    #[test]
    fn test_xmatch_exact_match_strings() {
        let lookup_array = vec![
            Value::String("apple".to_string()),
            Value::String("banana".to_string()),
            Value::String("cherry".to_string()),
        ];
        let result = codcel_x_match(
            Value::String("banana".to_string()),
            lookup_array,
            Some(0),
            None,
        );
        assert_eq!(result.unwrap(), 2);
    }

    #[test]
    fn test_xmatch_next_smaller() {
        let lookup_array = vec![
            Value::I32(1),
            Value::I32(3),
            Value::I32(5),
            Value::I32(7),
            Value::I32(9),
        ];
        let result = codcel_x_match(Value::I32(6), lookup_array, Some(-1), Some(1));
        assert_eq!(result.unwrap(), 3); // Should find 5 at position 3
    }

    #[test]
    fn test_xmatch_next_larger() {
        let lookup_array = vec![
            Value::I32(1),
            Value::I32(3),
            Value::I32(5),
            Value::I32(7),
            Value::I32(9),
        ];
        let result = codcel_x_match(Value::I32(6), lookup_array, Some(1), Some(1));
        assert_eq!(result.unwrap(), 4); // Should find 7 at position 4
    }

    #[test]
    fn test_xmatch_binary_search_ascending() {
        let lookup_array = vec![
            Value::I32(1),
            Value::I32(3),
            Value::I32(5),
            Value::I32(7),
            Value::I32(9),
            Value::I32(11),
            Value::I32(13),
        ];
        let result = codcel_x_match(Value::I32(7), lookup_array, Some(0), Some(2));
        assert_eq!(result.unwrap(), 4);
    }

    #[test]
    fn test_xmatch_binary_search_descending() {
        let lookup_array = vec![
            Value::I32(13),
            Value::I32(11),
            Value::I32(9),
            Value::I32(7),
            Value::I32(5),
            Value::I32(3),
            Value::I32(1),
        ];
        let result = codcel_x_match(Value::I32(7), lookup_array, Some(0), Some(-2));
        assert_eq!(result.unwrap(), 4);
    }

    #[test]
    fn test_xmatch_wildcard_asterisk() {
        let lookup_array = vec![
            Value::String("apple".to_string()),
            Value::String("banana".to_string()),
            Value::String("cherry".to_string()),
            Value::String("apricot".to_string()),
        ];
        let result = codcel_x_match(
            Value::String("ap*".to_string()),
            lookup_array,
            Some(2),
            None,
        );
        assert_eq!(result.unwrap(), 1); // Should match "apple"
    }

    #[test]
    fn test_xmatch_wildcard_question() {
        let lookup_array = vec![
            Value::String("cat".to_string()),
            Value::String("bat".to_string()),
            Value::String("rat".to_string()),
            Value::String("hat".to_string()),
        ];
        let result = codcel_x_match(
            Value::String("?at".to_string()),
            lookup_array,
            Some(2),
            None,
        );
        assert_eq!(result.unwrap(), 1); // Should match "cat"
    }

    #[test]
    fn test_xmatch_last_to_first_search() {
        let lookup_array = vec![
            Value::I32(1),
            Value::I32(2),
            Value::I32(3),
            Value::I32(2),
            Value::I32(1),
        ];
        let result = codcel_x_match(Value::I32(2), lookup_array, Some(0), Some(-1));
        assert_eq!(result.unwrap(), 4); // Should find the last occurrence of 2
    }

    #[test]
    fn test_xmatch_not_found() {
        let lookup_array = vec![Value::I32(1), Value::I32(2), Value::I32(3)];
        let result = codcel_x_match(Value::I32(5), lookup_array, Some(0), None);
        assert!(result.is_err());
    }

    #[test]
    fn test_xmatch_empty_array() {
        let lookup_array: Vec<Value> = vec![];
        let result = codcel_x_match(Value::I32(1), lookup_array, None, None);
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("Array cannot be empty"));
    }

    #[test]
    fn test_xmatch_default_modes() {
        let lookup_array = vec![
            Value::I32(1),
            Value::I32(2),
            Value::I32(3),
            Value::I32(4),
            Value::I32(5),
        ];
        let result = codcel_x_match(Value::I32(3), lookup_array, None, None);
        assert_eq!(result.unwrap(), 3);
    }

    #[test]
    fn test_xmatch_invalid_match_mode() {
        let lookup_array = vec![Value::I32(1), Value::I32(2), Value::I32(3)];
        let result = codcel_x_match(Value::I32(2), lookup_array, Some(5), None);
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("Match mode must be 0, 1, -1, 2 or 3"));
    }

    /// The results are Excel's.
    #[test]
    fn a_regular_expression_is_found_in_the_text_of_a_cell() {
        let texts = |cells: &[&str]| -> Vec<Value> {
            cells
                .iter()
                .map(|cell| Value::String((*cell).to_string()))
                .collect()
        };
        let found = |pattern: &str, cells: Vec<Value>, search_mode| {
            codcel_x_match(
                Value::String(pattern.to_string()),
                cells,
                Some(3),
                search_mode,
            )
        };
        // =XMATCH("^b",{"abc";"bcd";"B"},3), and the case counts
        assert_eq!(found("^b", texts(&["abc", "bcd", "B"]), None).unwrap(), 2);
        assert_eq!(found("^B$", texts(&["abc", "b", "B"]), None).unwrap(), 3);
        assert_eq!(
            found("^b", texts(&["abc", "bcd", "b"]), Some(-1)).unwrap(),
            3
        );
        // A number is its text: =XLOOKUP("5",{15;5},{1;2},"n",3)
        assert_eq!(
            found("5", vec![Value::I32(15), Value::I32(5)], None).unwrap(),
            1
        );
        for (pattern, search_mode, error) in [
            ("(", None, "#VALUE!"),
            ("b", Some(2), "#VALUE!"),
            ("z", None, "#N/A"),
        ] {
            let result = found(pattern, texts(&["abc"]), search_mode);
            assert!(
                result.unwrap_err().to_string().starts_with(error),
                "{pattern}"
            );
        }
    }

    #[test]
    fn test_xmatch_invalid_search_mode() {
        let lookup_array = vec![Value::I32(1), Value::I32(2), Value::I32(3)];
        let result = codcel_x_match(Value::I32(2), lookup_array, Some(0), Some(5));
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("Search mode must be 1, -1, 2, or -2"));
    }

    #[test]
    fn x_match_error_kind() {
        assert_eq!(
            crate::excel_error::ExcelError::from_err(
                super::codcel_x_match(
                    Value::I32(100),
                    vec![Value::I32(1), Value::I32(2)],
                    Some(1),
                    None
                )
                .unwrap_err()
                .as_ref()
            ),
            crate::excel_error::ExcelError::Na
        );
        assert_eq!(
            crate::excel_error::ExcelError::from_err(
                super::codcel_x_match(
                    Value::I32(0),
                    vec![Value::I32(1), Value::I32(2)],
                    Some(-1),
                    Some(2)
                )
                .unwrap_err()
                .as_ref()
            ),
            crate::excel_error::ExcelError::Na
        );
    }
}
