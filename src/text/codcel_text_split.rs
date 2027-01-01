// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::text::delimiters::fold;
use std::error::Error;

/// Excel-compatible `TEXTSPLIT` that splits a text into rows and columns.
/// - `text`: the text to split.
/// - `col_delimiters`: any of these starts a new column. Where a column delimiter and a row
///   delimiter start at the same place, it is the column delimiter.
/// - `row_delimiters`: any of these starts a new row.
/// - `ignore_empty`: whether empty parts, and rows of nothing else, are left out.
/// - `ignore_case`: whether `"X"` is found in `"x"`.
///   Returns the parts of each row, which can have different lengths (Excel fills them with `#N/A`).
///   Returns `#VALUE!` for an empty text, an empty delimiter or no delimiter at all, and `#CALC!`
///   when nothing is left.
pub fn codcel_text_split<S: AsRef<str>>(
    text: &str,
    col_delimiters: &[S],
    row_delimiters: &[S],
    ignore_empty: bool,
    ignore_case: bool,
) -> Result<Vec<Vec<String>>, Box<dyn Error + Send + Sync>> {
    // The longest of several that start at the same place is the one that is there.
    let folded = |delimiters: &[S]| {
        let mut delimiters: Vec<Vec<char>> = delimiters
            .iter()
            .map(|delimiter| fold(delimiter.as_ref(), ignore_case))
            .collect();
        delimiters.sort_by_key(|delimiter| std::cmp::Reverse(delimiter.len()));
        delimiters
    };
    let (columns, rows) = (folded(col_delimiters), folded(row_delimiters));
    if columns.is_empty() && rows.is_empty() {
        return Err("#VALUE! TEXTSPLIT needs a delimiter".into());
    }
    if columns.iter().chain(&rows).any(Vec::is_empty) {
        return Err("#VALUE! TEXTSPLIT cannot split at an empty delimiter".into());
    }
    if text.is_empty() {
        return Err("#VALUE! TEXTSPLIT has no text to split".into());
    }

    let characters: Vec<char> = text.chars().collect();
    let searched = fold(text, ignore_case);
    let size_at = |delimiters: &[Vec<char>], at: usize| {
        let mut here = delimiters
            .iter()
            .filter(|delimiter| searched[at..].starts_with(delimiter));
        here.next().map(Vec::len)
    };
    let mut result: Vec<Vec<String>> = vec![vec![]];
    let mut part = String::new();
    let mut at = 0;
    while at < characters.len() {
        let column = size_at(&columns, at);
        if let Some(size) = column.or_else(|| size_at(&rows, at)) {
            if let Some(row) = result.last_mut() {
                row.push(std::mem::take(&mut part));
            }
            if column.is_none() {
                result.push(vec![]);
            }
            at += size;
        } else {
            part.push(characters[at]);
            at += 1;
        }
    }
    if let Some(row) = result.last_mut() {
        row.push(part);
    }

    if ignore_empty {
        for row in &mut result {
            row.retain(|part| !part.is_empty());
        }
        result.retain(|row| !row.is_empty());
        if result.is_empty() {
            return Err("#CALC! TEXTSPLIT has nothing left without the empty parts".into());
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn split(text: &str, columns: &[&str], rows: &[&str]) -> Vec<Vec<String>> {
        codcel_text_split(text, columns, rows, false, false).unwrap()
    }

    /// Excel's results of `TEXTSPLIT`.
    #[test]
    fn splits_into_rows_and_columns() {
        assert_eq!(split("a,b;c", &[","], &[";"]), [vec!["a", "b"], vec!["c"]]);
        assert_eq!(split("4;3;9", &[], &[";"]), [["4"], ["3"], ["9"]]);
        // Spaces stay, and case matters.
        assert_eq!(split(" a , b ", &[","], &[]), [[" a ", " b "]]);
        assert_eq!(split("aXbxc", &["x"], &[]), [["aXb", "c"]]);
        assert_eq!(split("a,,b", &[","], &[]), [["a", "", "b"]]);
        assert_eq!(split("a,b;", &[","], &[";"]), [vec!["a", "b"], vec![""]]);
        assert_eq!(split("aaab", &["aa"], &[]), [["", "ab"]]);
    }

    #[test]
    fn any_of_several_delimiters_is_one() {
        assert_eq!(split("a,b-c", &[",", "-"], &[]), [["a", "b", "c"]]);
        assert_eq!(split("a--b-c", &["-", "--"], &[]), [["a", "b", "c"]]);
        // A column delimiter goes before a row delimiter, even a longer one.
        assert_eq!(split("a,b", &[","], &[","]), [["a", "b"]]);
        assert_eq!(split("a,,b;c", &[","], &[",,"]), [["a", "", "b;c"]]);
        assert_eq!(split("a,,,b", &[",,"], &[","]), [vec!["a", ""], vec!["b"]]);
        assert_eq!(
            split("a;-b-;c", &["-;"], &["-"]),
            [vec!["a;"], vec!["b", "c"]]
        );
    }

    #[test]
    fn empty_parts_can_be_left_out() {
        let split = |text| codcel_text_split(text, &[","], &[";"], true, false);
        assert_eq!(split("a,,b").unwrap(), [["a", "b"]]);
        assert_eq!(split("a,b;,;c,d").unwrap(), [["a", "b"], ["c", "d"]]);
        assert_eq!(split(",a,").unwrap(), [["a"]]);
        assert!(split(",,").unwrap_err().to_string().starts_with("#CALC!"));
    }

    #[test]
    fn case_can_be_ignored() {
        let parts = codcel_text_split("aXbxc", &["x"], &[], false, true).unwrap();
        assert_eq!(parts, [["a", "b", "c"]]);
    }

    #[test]
    fn without_a_text_or_a_delimiter_it_is_an_error() {
        for (text, columns, rows) in [
            ("", vec![","], vec![]),
            ("a", vec![], vec![]),
            ("a", vec![""], vec![]),
            ("a", vec![","], vec![""]),
        ] {
            let error = codcel_text_split(text, &columns, &rows, false, false).unwrap_err();
            assert!(error.to_string().starts_with("#VALUE!"));
        }
    }
}
