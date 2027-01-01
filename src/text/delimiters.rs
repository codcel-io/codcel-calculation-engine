// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

//! Where `TEXTBEFORE`, `TEXTAFTER` and `TEXTSPLIT` cut a text.

use std::error::Error;

/// How the delimiter is looked for.
#[derive(Debug, Clone, Copy)]
pub struct DelimiterSearch {
    /// Which delimiter to cut at: 1 is the first, -1 the last.
    pub instance: i32,
    /// Whether `"RED"` is found in `"red"`.
    pub ignore_case: bool,
    /// Whether the end of the text (its start, counting from the end) is a delimiter too.
    pub match_end: bool,
}

impl Default for DelimiterSearch {
    fn default() -> Self {
        Self {
            instance: 1,
            ignore_case: false,
            match_end: false,
        }
    }
}

/// The characters of a text, in lower case to ignore case. There are as many as in the text: one
/// whose lower case is several characters stays as it is.
pub(super) fn fold(text: &str, ignore_case: bool) -> Vec<char> {
    let fold = |c: char| {
        let mut lower = c.to_lowercase();
        match (ignore_case, lower.next(), lower.next()) {
            (true, Some(lower), None) => lower,
            _ => c,
        }
    };
    text.chars().map(fold).collect()
}

/// The text before and after the delimiter, or `None` when it is not there. Any of `delimiters`
/// is one, the longest where several start at the same place. An empty one is found at once, at
/// the start of the text or, counting from the end, at its end.
pub(super) fn cut<S: AsRef<str>>(
    text: &str,
    delimiters: &[S],
    search: DelimiterSearch,
) -> Result<Option<(String, String)>, Box<dyn Error + Send + Sync>> {
    let DelimiterSearch {
        instance,
        ignore_case,
        match_end,
    } = search;
    if instance == 0 {
        return Err("#VALUE! The instance number of a delimiter cannot be 0".into());
    }
    let characters: Vec<char> = text.chars().collect();
    let folded = fold(text, ignore_case);
    let mut delimiters: Vec<Vec<char>> = delimiters
        .iter()
        .map(|delimiter| fold(delimiter.as_ref(), ignore_case))
        .collect();
    delimiters.sort_by_key(|delimiter| std::cmp::Reverse(delimiter.len()));
    let split = |start: usize, end: usize| {
        let part = |characters: &[char]| characters.iter().collect::<String>();
        Some((part(&characters[..start]), part(&characters[end..])))
    };
    let length = characters.len();
    let forwards = instance > 0;
    let edge = if forwards { length } else { 0 };
    if delimiters.last().is_some_and(Vec::is_empty) {
        return Ok(split(length - edge, length - edge));
    }

    // Excel counts UTF-16 units here, and only looks for the first delimiter in an empty text.
    let wanted = instance.unsigned_abs() as usize;
    if wanted > text.encode_utf16().count() {
        return if text.is_empty() && instance == 1 && !match_end {
            Ok(None)
        } else {
            Err("#VALUE! The instance number of a delimiter is past the length of the text".into())
        };
    }

    // The longest delimiter that starts at `at`.
    let delimiter_at = |at: usize, end: usize| {
        let mut here = delimiters
            .iter()
            .filter(|delimiter| folded[at..end].starts_with(delimiter));
        here.next().map(Vec::len)
    };
    let mut found = 0;
    // A delimiter does not overlap the one found before it, seen from where the search starts.
    let mut free = if forwards { 0 } else { length };
    for step in 0..length {
        let at = if forwards { step } else { length - 1 - step };
        let taken = if forwards { at < free } else { at >= free };
        let end = if forwards { length } else { free };
        if taken {
            continue;
        }
        if let Some(size) = delimiter_at(at, end) {
            found += 1;
            if found == wanted {
                return Ok(split(at, at + size));
            }
            free = if forwards { at + size } else { at };
        }
    }
    Ok(if match_end && found + 1 == wanted {
        split(edge, edge)
    } else {
        None
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str, delimiters: &[&str], instance: i32) -> Option<(String, String)> {
        let search = DelimiterSearch {
            instance,
            ..Default::default()
        };
        cut(text, delimiters, search).unwrap()
    }

    fn parts(before: &str, after: &str) -> Option<(String, String)> {
        Some((before.to_string(), after.to_string()))
    }

    /// Excel's `TEXTBEFORE` and `TEXTAFTER` of each.
    #[test]
    fn delimiters_are_counted_from_either_end() {
        let text = "Red-Blue-red-Green";
        assert_eq!(at(text, &["-"], 2), parts("Red-Blue", "red-Green"));
        assert_eq!(at(text, &["-"], -1), parts("Red-Blue-red", "Green"));
        assert_eq!(at(text, &["-"], -3), parts("Red", "Blue-red-Green"));
        assert_eq!(at(text, &["-"], 4), None);
        assert_eq!(at(text, &["-"], -4), None);
        assert_eq!(at(text, &["RED"], 1), None);
        assert_eq!(at("aaaaa", &["aa"], -1), parts("aaa", ""));
        assert_eq!(at("aaaaa", &["aa"], -2), parts("a", "aa"));
        assert_eq!(at("aaaaa", &["aa"], 3), None);
    }

    #[test]
    fn any_of_several_delimiters_is_one() {
        assert_eq!(at("xabc", &["a", "ab"], 1), parts("x", "c"));
        assert_eq!(at("xabc", &["b", "ab"], -1), parts("xa", "c"));
        assert_eq!(at("xabc", &["b", "bc"], -1), parts("xa", ""));
        assert_eq!(at("xabcabcy", &["ab", "bc"], 2), parts("xabc", "cy"));
        assert_eq!(at("xabcabcy", &["ab", "bc"], -2), parts("xa", "abcy"));
        assert_eq!(at("abc", &["", "b"], 1), parts("", "abc"));
        assert_eq!(at("abc", &[""], -5), parts("abc", ""));
    }

    #[test]
    fn the_end_can_be_a_delimiter() {
        let end = |text: &str, instance| {
            let search = DelimiterSearch {
                instance,
                match_end: true,
                ..Default::default()
            };
            cut(text, &["-"], search)
        };
        assert_eq!(end("a-b", 2).unwrap(), parts("a-b", ""));
        assert_eq!(end("a-b", -2).unwrap(), parts("", "a-b"));
        assert_eq!(end("a-b", 3).unwrap(), None);
        assert!(end("", 1).is_err());
    }

    #[test]
    fn case_can_be_ignored() {
        let search = DelimiterSearch {
            ignore_case: true,
            ..Default::default()
        };
        assert_eq!(
            cut("CAF\u{c9}-x", &["\u{e9}"], search).unwrap(),
            parts("CAF", "-x")
        );
        // The lower case of this letter is two characters.
        assert_eq!(
            cut("a\u{130}-b", &["B"], search).unwrap(),
            parts("a\u{130}-", "")
        );
    }

    /// An instance past the text's UTF-16 length is `#VALUE!` in Excel, not `#N/A`.
    #[test]
    fn the_instance_is_limited_by_the_length_of_the_text() {
        let cut = |text: &str, instance| {
            let search = DelimiterSearch {
                instance,
                ..Default::default()
            };
            cut(text, &["-"], search)
        };
        assert_eq!(cut("ab", 2).unwrap(), None);
        assert!(cut("ab", 3).is_err());
        assert!(cut("ab", 0).is_err());
        assert_eq!(cut("\u{1f600}", 2).unwrap(), None);
        assert_eq!(cut("", 1).unwrap(), None);
        assert!(cut("", -1).is_err());
    }
}
