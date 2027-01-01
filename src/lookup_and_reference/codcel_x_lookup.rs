// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::lookup_and_reference::codcel_x_match::codcel_x_match;
use crate::value::Value;
use std::error::Error;

/// Implements Excel's `XLOOKUP`, returning the value from `return_array` that aligns with the match.
///
/// `match_mode` uses Excel's semantics: `0` (default) exact, `-1` exact or next smaller, `1` exact
/// or next larger, and `2` wildcard string matching. `search_mode` controls search direction:
/// `1` (default) first to last, `-1` last to first, `2` binary search on ascending data, and `-2`
/// binary search on descending data. When no match is found, `if_not_found` is returned instead of
/// an error when provided.
///
/// # Errors
/// Returns an error when the lookup or return arrays are empty, lengths differ, modes are invalid,
/// or no match is found and no `if_not_found` value is supplied.
pub fn codcel_x_lookup(
    lookup_value: Value,
    lookup_array: Vec<Value>,
    return_array: Vec<Value>,
    if_not_found: Option<Value>,
    match_mode: Option<i32>,
    search_mode: Option<i32>,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if lookup_array.is_empty() {
        return Err("XLOOKUP: Lookup array cannot be empty".into());
    }

    if return_array.is_empty() {
        return Err("XLOOKUP: Return array cannot be empty".into());
    }

    if lookup_array.len() != return_array.len() {
        return Err("XLOOKUP: Lookup array and return array must have the same length".into());
    }

    if let Some(mode) = match_mode.filter(|mode| !(-1..=3).contains(mode)) {
        return Err(
            format!("XLOOKUP: Invalid match_mode {mode}. Valid values are 0, -1, 1, 2, 3").into(),
        );
    }
    if let Some(mode) = search_mode.filter(|mode| ![1, -1, 2, -2].contains(mode)) {
        return Err(
            format!("XLOOKUP: Invalid search_mode {mode}. Valid values are 1, -1, 2, -2").into(),
        );
    }

    // XLOOKUP finds what XMATCH does.
    let position = match codcel_x_match(lookup_value, lookup_array, match_mode, search_mode) {
        Ok(position) => Some(position),
        // A pattern that is none, or one for a binary search.
        Err(error) if error.to_string().starts_with("#VALUE!") => return Err(error),
        Err(_) => None,
    };
    position
        .and_then(|position| {
            return_array
                .into_iter()
                .nth(usize::try_from(position).ok()?.checked_sub(1)?)
        })
        .or(if_not_found)
        .ok_or_else(|| "#N/A XLOOKUP: No match found".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether XLOOKUP finds `pattern` in a cell holding `text`.
    fn wildcard_match(pattern: &str, text: &str) -> bool {
        let text_value = |text: &str| Value::String(text.to_string());
        let (cells, results) = (vec![text_value(text)], vec![Value::I32(1)]);
        codcel_x_lookup(text_value(pattern), cells, results, None, Some(2), None).is_ok()
    }
    use crate::value::Value;

    #[test]
    fn test_xlookup_invalid_modes() {
        let lookup_array = vec![Value::I32(1)];
        let return_array = vec![Value::String("One".to_string())];

        // Invalid match_mode
        let result = codcel_x_lookup(
            Value::I32(1),
            lookup_array.clone(),
            return_array.clone(),
            None,
            Some(99), // Invalid match_mode
            Some(1),
        );
        assert!(result.is_err());

        // Invalid search_mode
        let result = codcel_x_lookup(
            Value::I32(1),
            lookup_array,
            return_array,
            None,
            Some(0),
            Some(99), // Invalid search_mode
        );
        assert!(result.is_err());
    }

    #[test]
    fn test_xlookup_exact_match() {
        let lookup_array = vec![
            Value::String("Apple".to_string()),
            Value::String("Banana".to_string()),
            Value::String("Cherry".to_string()),
        ];
        let return_array = vec![Value::I32(10), Value::I32(20), Value::I32(30)];

        let result = codcel_x_lookup(
            Value::String("Banana".to_string()),
            lookup_array,
            return_array,
            None,
            Some(0), // ExactMatch
            Some(1), // First
        );

        assert_eq!(result.unwrap(), Value::I32(20));
    }

    #[test]
    fn test_xlookup_not_found_with_default() {
        let lookup_array = vec![
            Value::String("Apple".to_string()),
            Value::String("Banana".to_string()),
        ];
        let return_array = vec![Value::I32(10), Value::I32(20)];

        let result = codcel_x_lookup(
            Value::String("Orange".to_string()),
            lookup_array,
            return_array,
            Some(Value::String("Not Found".to_string())),
            Some(0), // ExactMatch
            Some(1), // First
        );

        assert_eq!(result.unwrap(), Value::String("Not Found".to_string()));
    }

    #[test]
    fn test_xlookup_approximate_match_larger() {
        let lookup_array = vec![Value::I32(1), Value::I32(3), Value::I32(5), Value::I32(7)];
        let return_array = vec![
            Value::String("One".to_string()),
            Value::String("Three".to_string()),
            Value::String("Five".to_string()),
            Value::String("Seven".to_string()),
        ];

        let result = codcel_x_lookup(
            Value::I32(4),
            lookup_array,
            return_array,
            None,
            Some(1), // ExactMatchOrNextLarger
            Some(1), // First
        );

        assert_eq!(result.unwrap(), Value::String("Five".to_string()));
    }

    #[test]
    fn test_xlookup_search_last() {
        let lookup_array = vec![
            Value::String("Apple".to_string()),
            Value::String("Banana".to_string()),
            Value::String("Apple".to_string()), // Duplicate
        ];
        let return_array = vec![Value::I32(10), Value::I32(20), Value::I32(30)];

        let result = codcel_x_lookup(
            Value::String("Apple".to_string()),
            lookup_array,
            return_array,
            None,
            Some(0),  // ExactMatch
            Some(-1), // Last
        );

        assert_eq!(result.unwrap(), Value::I32(30)); // Should find the last occurrence
    }

    #[test]
    fn test_xlookup_binary_search() {
        let lookup_array = vec![
            Value::I32(1),
            Value::I32(3),
            Value::I32(5),
            Value::I32(7),
            Value::I32(9),
        ];
        let return_array = vec![
            Value::String("One".to_string()),
            Value::String("Three".to_string()),
            Value::String("Five".to_string()),
            Value::String("Seven".to_string()),
            Value::String("Nine".to_string()),
        ];

        let result = codcel_x_lookup(
            Value::I32(5),
            lookup_array,
            return_array,
            None,
            Some(0), // ExactMatch
            Some(2), // Binary
        );

        assert_eq!(result.unwrap(), Value::String("Five".to_string()));
    }

    #[test]
    fn test_xlookup_errors() {
        let empty_lookup: Vec<Value> = vec![];
        let return_array = vec![Value::I32(1)];

        let result = codcel_x_lookup(Value::I32(1), empty_lookup, return_array, None, None, None);
        assert!(result.is_err());

        let lookup_array = vec![Value::I32(1)];
        let empty_return: Vec<Value> = vec![];

        let result = codcel_x_lookup(Value::I32(1), lookup_array, empty_return, None, None, None);
        assert!(result.is_err());

        let lookup_array = vec![Value::I32(1), Value::I32(2)];
        let return_array = vec![Value::I32(10)]; // Different lengths

        let result = codcel_x_lookup(Value::I32(1), lookup_array, return_array, None, None, None);
        assert!(result.is_err());
    }

    #[test]
    fn test_wildcard_matching() {
        assert!(wildcard_match("A*", "Apple"));
        assert!(wildcard_match("A*", "A"));
        assert!(!wildcard_match("A*", "Banana"));

        assert!(wildcard_match("B?", "Ba"));
        assert!(!wildcard_match("B?", "Banana"));
        assert!(!wildcard_match("B?", "B"));

        assert!(wildcard_match("*ple", "Apple"));
        assert!(wildcard_match("*ple", "Simple"));
        assert!(!wildcard_match("*ple", "Banana"));

        assert!(wildcard_match("A*e", "Apple"));
        assert!(wildcard_match("A*e", "Awesome"));
        assert!(!wildcard_match("A*e", "Amazing"));
    }

    #[test]
    fn x_lookup_error_kind() {
        assert_eq!(
            crate::excel_error::ExcelError::from_err(
                super::codcel_x_lookup(
                    Value::I32(100),
                    vec![Value::I32(1)],
                    vec![Value::I32(1)],
                    None,
                    Some(0),
                    Some(2)
                )
                .unwrap_err()
                .as_ref()
            ),
            crate::excel_error::ExcelError::Na
        );
    }
}
