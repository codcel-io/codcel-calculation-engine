// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use std::error::Error;

/// Excel-compatible `UPPER` that converts all lowercase letters in a text string to uppercase.
/// - `text`: the text to convert to uppercase.
///   Returns the text with all letters converted to uppercase.
///   Other characters remain unchanged, and so do letters whose upper case is several (`ß`).
pub fn codcel_upper<S: AsRef<str>>(text: S) -> Result<String, Box<dyn Error + Send + Sync>> {
    let upper = |c: char| {
        let mut upper = c.to_uppercase();
        match (upper.next(), upper.next()) {
            // Excel leaves the micro sign as it is.
            (Some(upper), None) if c != '\u{b5}' => upper,
            _ => c,
        }
    };
    Ok(text.as_ref().chars().map(upper).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_upper_lowercase() {
        // =UPPER("hello") in US format
        // =UPPER("hello") in German format
        let result = codcel_upper("hello").unwrap();
        println!("{result}");
        assert_eq!(result, "HELLO");
    }

    #[test]
    fn test_upper_mixed_case() {
        // =UPPER("Hello World") in US format
        // =UPPER("Hello World") in German format
        let result = codcel_upper("Hello World").unwrap();
        println!("{result}");
        assert_eq!(result, "HELLO WORLD");
    }

    #[test]
    fn test_upper_with_numbers() {
        // =UPPER("abc123") in US format
        // =UPPER("abc123") in German format
        let result = codcel_upper("abc123").unwrap();
        println!("{result}");
        assert_eq!(result, "ABC123");
    }

    #[test]
    fn test_upper_with_special_chars() {
        // =UPPER("Hello, World!") in US format
        // =UPPER("Hello, World!") in German format
        let result = codcel_upper("Hello, World!").unwrap();
        println!("{result}");
        assert_eq!(result, "HELLO, WORLD!");
    }

    #[test]
    fn test_upper_already_uppercase() {
        // =UPPER("ALREADY UPPERCASE") in US format
        // =UPPER("ALREADY UPPERCASE") in German format
        let result = codcel_upper("ALREADY UPPERCASE").unwrap();
        println!("{result}");
        assert_eq!(result, "ALREADY UPPERCASE");
    }
}
