// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

//! The numbers that `VALUE` and `NUMBERVALUE` read in a text: `(5)`, `£1,234.50`, `12%`, `1 1/2`.

use crate::value_format::ValueFormat;

/// Whether `c` is a currency symbol, whatever the locale.
pub(crate) fn is_currency_symbol(c: char) -> bool {
    matches!(c, '$' | '\u{a2}'..='\u{a5}' | '\u{e3f}' | '\u{20a0}'..='\u{20cf}')
}

/// The number a text without group separators is: digits, a decimal separator and an exponent.
fn plain_number(text: &str, decimal_separator: &str) -> Option<f64> {
    let text = match text.split_once(decimal_separator) {
        Some((_, decimals)) if decimals.contains(decimal_separator) => return None,
        Some((whole, decimals)) => format!("{whole}.{decimals}"),
        None if decimal_separator != "." && text.contains('.') => return None,
        None => text.to_string(),
    };
    let is_number = text.starts_with(|c: char| c.is_ascii_digit() || c == '.')
        && text.contains(|c: char| c.is_ascii_digit());
    let number = text.parse::<f64>().ok().filter(|_| is_number)?;
    number.is_finite().then_some(number)
}

/// `1 1/2` is 1.5. `1/2` alone is a date.
fn mixed_fraction(text: &str) -> Option<f64> {
    let (whole, fraction) = text.split_once(' ')?;
    let (numerator, denominator) = fraction.trim().split_once('/')?;
    let whole_number = |text: &str| {
        let is_whole = !text.is_empty() && text.chars().all(|c| c.is_ascii_digit());
        text.parse::<f64>().ok().filter(|_| is_whole)
    };
    let denominator = whole_number(denominator).filter(|denominator| *denominator != 0.0)?;
    Some(whole_number(whole)? + whole_number(numerator)? / denominator)
}

/// Whether the group separators are where they belong: after 1 to 3 digits, with 3 after each.
fn has_whole_groups(text: &str, decimal_separator: &str, group_separator: &str) -> bool {
    let whole = text.split(decimal_separator).next().unwrap_or_default();
    let mut groups = whole.split(group_separator);
    let first = groups.next().unwrap_or_default().len();
    groups.clone().next().is_none()
        || (1..=3).contains(&first) && groups.all(|group| group.len() == 3)
}

/// The number that a text is, or `None`. In it can be a sign or brackets (a negative number), a
/// currency symbol and a percent sign, which is on either side of the number.
/// `strict_groups` is whether a group separator in the wrong place makes it no number, as in
/// `VALUE`. `NUMBERVALUE` takes them out wherever they are, and takes more than one percent sign.
pub(crate) fn typed_number(
    text: &str,
    decimal_separator: &str,
    group_separator: &str,
    currency_symbol: &str,
    strict_groups: bool,
) -> Option<f64> {
    let mut text = text.trim();
    let mut factor = 1.0;
    if let Some(inner) = text.strip_prefix('(') {
        text = inner.strip_suffix(')')?.trim();
        factor = -1.0;
    }

    let (mut has_sign, mut has_currency, mut percents) = (factor < 0.0, false, 0);
    let mut before = 0;
    loop {
        let rest = if let Some(rest) = text.strip_prefix(['-', '+']).filter(|_| !has_sign) {
            has_sign = true;
            if text.starts_with('-') {
                factor = -factor;
            }
            rest
        } else if let Some(rest) = text.strip_prefix('%') {
            percents += 1;
            before += 1;
            rest
        } else if let Some(rest) = Some(currency_symbol)
            .filter(|symbol| !symbol.is_empty() && !has_currency)
            .and_then(|symbol| text.strip_prefix(symbol))
            .or_else(|| text.strip_prefix(|c| !has_currency && is_currency_symbol(c)))
        {
            has_currency = true;
            rest
        } else {
            break;
        };
        text = rest.trim_start();
    }
    while let Some(rest) = text.strip_suffix('%') {
        percents += 1;
        text = rest.trim_end();
    }
    if strict_groups && percents > 1 || before > 1 {
        return None;
    }

    let number = if strict_groups {
        mixed_fraction(text).or_else(|| {
            has_whole_groups(text, decimal_separator, group_separator)
                .then(|| ValueFormat::without_thousands_separators(text, group_separator))
                .and_then(|text| plain_number(&text, decimal_separator))
        })
    } else {
        // After the decimal separator there are none to take out.
        let whole = text.split(decimal_separator).next().unwrap_or_default();
        let (whole, decimals) = text.split_at(whole.len());
        if !group_separator.is_empty() && decimals.contains(group_separator) {
            return None;
        }
        let whole = ValueFormat::without_thousands_separators(whole, group_separator);
        plain_number(&format!("{whole}{decimals}"), decimal_separator)
    };
    Some(factor * number? / 100_f64.powi(percents))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(text: &str) -> Option<f64> {
        typed_number(text, ".", ",", "£", true)
    }

    fn number_value(text: &str) -> Option<f64> {
        typed_number(text, ".", ",", "£", false)
    }

    /// Excel's `VALUE` of each.
    #[test]
    fn a_number_can_have_signs_and_symbols_around_it() {
        for (text, number) in [
            (" 5 ", 5.0),
            ("+5", 5.0),
            ("- 5", -5.0),
            ("(5)", -5.0),
            ("12%", 0.12),
            ("% 5", 0.05),
            ("5 %", 0.05),
            ("(5%)", -0.05),
            ("£1,234", 1234.0),
            ("-£5", -5.0),
            ("£-5", -5.0),
            ("(£5)", -5.0),
            ("1,234%", 12.34),
            ("1e3", 1000.0),
            (".5", 0.5),
            ("5.", 5.0),
            ("1 1/2", 1.5),
            ("-1 1/2", -1.5),
            ("5 4/2", 7.0),
        ] {
            assert_eq!(value(text), Some(number), "{text}");
        }
    }

    #[test]
    fn other_texts_are_no_numbers() {
        for text in [
            "", "abc", "x5", "5 apples", "5-", "--5", "(5", "$(5)", "1,2,3", "12,34", "1.2.3",
            "5%%", "%5%", "5e", "1e400", "inf", "nan", "1 1/0", ".", "£",
        ] {
            assert_eq!(value(text), None, "{text}");
        }
    }

    /// Excel's `NUMBERVALUE` of each.
    #[test]
    fn number_value_takes_group_separators_anywhere_before_the_decimals() {
        assert_eq!(number_value("1,2,3"), Some(123.0));
        assert_eq!(number_value("12%%"), Some(0.0012));
        assert_eq!(number_value("(5)"), Some(-5.0));
        assert_eq!(number_value("1.2.3"), None);
        assert_eq!(number_value("1.2,3"), None);
        assert_eq!(typed_number("1.234,5", ",", ".", "£", false), Some(1234.5));
    }
}
