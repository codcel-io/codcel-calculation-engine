// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::text::delimiters::{cut, DelimiterSearch};
use std::error::Error;

/// Excel-compatible `TEXTBEFORE` that returns the text before a delimiter, or `None` when the
/// delimiter is not there (`#N/A` in Excel, or its `if_not_found`).
/// - `text`: the text to search in.
/// - `delimiters`: the texts to search for. Any of them is a delimiter.
/// - `search`: which one to cut at, and how it is looked for.
///   Returns an error for instance 0, and for one past the length of the text.
pub fn codcel_text_before<S: AsRef<str>>(
    text: &str,
    delimiters: &[S],
    search: DelimiterSearch,
) -> Result<Option<String>, Box<dyn Error + Send + Sync>> {
    Ok(cut(text, delimiters, search)?.map(|parts| parts.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gives_the_text_before_the_delimiter() {
        // =TEXTBEFORE("Red-Blue-red","-")
        let search = DelimiterSearch::default();
        let part = codcel_text_before("Red-Blue-red", &["-"], search).unwrap();
        assert_eq!(part.as_deref(), Some("Red"));
        assert_eq!(codcel_text_before("Red", &["-"], search).unwrap(), None);
    }
}
