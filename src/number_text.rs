// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

//! Numbers as text, as Excel writes them.

/// The most characters of a number joined to a text, the sign aside. A longer one has an exponent.
const LONGEST: usize = 20;

/// The most characters of a number in the format General, the sign aside.
const GENERAL: usize = 11;

/// A number as Excel gives it to `&` and the text functions: 15 digits, with an exponent where it
/// takes more than 20 characters without one. `(1/3)&""` is `0.333333333333333`, and `1E+20&""` is
/// `1E+20`.
pub fn number_to_text(value: f64) -> String {
    if !value.is_finite() {
        return value.to_string();
    }
    if value.fract() == 0.0 && value.abs() < 1e15 {
        return (value as i64).to_string();
    }
    let sign = if value < 0.0 { "-" } else { "" };
    let (digits, exponent) = digits_of(value, 15);
    // An exponent of three figures leaves room for 14 digits.
    let digits = if exponent.abs() >= 99 && digits.len() > 14 {
        let rounded = digits.parse::<u64>().map_or(0, |digits| (digits + 5) / 10);
        rounded.to_string().trim_end_matches('0').to_string()
    } else {
        digits
    };
    let plain = plain(&digits, exponent);
    if plain.len() <= LONGEST {
        format!("{sign}{plain}")
    } else {
        format!("{sign}{}", with_exponent(&digits, exponent))
    }
}

/// A number in the format General, `TEXT(1/3,"General")`: at most 11 characters and a sign.
pub(crate) fn general(value: f64) -> String {
    let text = number_to_text(value);
    let unsigned = text.trim_start_matches('-');
    if !value.is_finite() || unsigned.len() <= GENERAL {
        return text;
    }
    let size = value.abs();
    let sign = if value < 0.0 { "-" } else { "" };
    let whole = format!("{size:.0}").len();
    if size >= 1e-4 && whole <= GENERAL {
        let decimals = GENERAL.saturating_sub(format!("{:.0}", size.trunc()).len() + 1);
        let text = format!("{size:.decimals$}");
        let text = if text.contains('.') {
            text.trim_end_matches('0').trim_end_matches('.')
        } else {
            &text
        };
        return format!("{sign}{text}");
    }
    // `E+11` takes 4 characters, and the point one.
    let room = if size >= 1e100 || size < 1e-99 {
        GENERAL - 6
    } else {
        GENERAL - 5
    };
    let (digits, exponent) = digits_of(value, room);
    format!("{sign}{}", with_exponent(&digits, exponent))
}

/// The first `count` digits of a number, rounded and without the zeros at the end, and the power of
/// ten of the first one.
fn digits_of(value: f64, count: usize) -> (String, i32) {
    let text = format!("{:.*e}", count - 1, value.abs());
    let (digits, exponent) = text.split_once('e').unwrap_or((&text, "0"));
    let digits = digits.replace('.', "");
    let digits = digits.trim_end_matches('0');
    (
        if digits.is_empty() { "0" } else { digits }.to_string(),
        exponent.parse().unwrap_or(0),
    )
}

/// The digits of a number before and after its point, rounded half away from zero to `decimals` as
/// Excel does: on the 15 digits it shows. `power` times ten is taken first: 2 for a percentage. The
/// digits before the point are none for a number below 1.
pub(crate) fn rounded(value: f64, power: i32, decimals: usize) -> (String, String) {
    let (digits, exponent) = digits_of(value, 15);
    let mut digits: Vec<u8> = digits.bytes().collect();
    let mut before = exponent + power + 1;
    if before < 0 {
        digits.splice(
            0..0,
            std::iter::repeat_n(b'0', before.unsigned_abs() as usize),
        );
        before = 0;
    }
    let mut before = before as usize;
    let kept = before + decimals;
    let up = digits.get(kept).is_some_and(|digit| *digit >= b'5');
    digits.resize(kept, b'0');
    if up {
        match digits.iter().rposition(|digit| *digit != b'9') {
            Some(at) => {
                digits[at] += 1;
                digits[at + 1..].fill(b'0');
            }
            None => {
                digits.fill(b'0');
                digits.insert(0, b'1');
                before += 1;
            }
        }
    }
    let text = |part: &[u8]| {
        part.iter()
            .map(|digit| char::from(*digit))
            .collect::<String>()
    };
    (
        text(&digits[..before]).trim_start_matches('0').to_string(),
        text(&digits[before..]),
    )
}

fn plain(digits: &str, exponent: i32) -> String {
    let Ok(before) = usize::try_from(exponent + 1) else {
        return format!("0.{}{digits}", "0".repeat((-exponent - 1) as usize));
    };
    if before == 0 {
        format!("0.{digits}")
    } else if digits.len() <= before {
        format!("{digits}{}", "0".repeat(before - digits.len()))
    } else {
        format!("{}.{}", &digits[..before], &digits[before..])
    }
}

fn with_exponent(digits: &str, exponent: i32) -> String {
    let (first, rest) = digits.split_at(1);
    let point = if rest.is_empty() { "" } else { "." };
    let sign = if exponent < 0 { '-' } else { '+' };
    format!("{first}{point}{rest}E{sign}{:02}", exponent.abs())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Excel: `=A1&""`.
    #[test]
    #[allow(clippy::excessive_precision)]
    fn a_number_as_text_is_excels() {
        for (value, text) in [
            (0.33333333333333331, "0.333333333333333"),
            (0.66666666666666663, "0.666666666666667"),
            (0.30000000000000004, "0.3"),
            (1.2100000000000002, "1.21"),
            (434.99999999999994, "435"),
            (99999999999999.953, "100000000000000"),
            (142857142857142.84, "142857142857143"),
            (1e15, "1000000000000000"),
            (1e19, "10000000000000000000"),
            (1e20, "1E+20"),
            (-1.5e20, "-1.5E+20"),
            (1e-18, "0.000000000000000001"),
            (1e-19, "1E-19"),
            (-1.5e-17, "-0.000000000000000015"),
            (-1.5e-18, "-1.5E-18"),
            (1.2345e-14, "0.000000000000012345"),
            (1.2345e-15, "1.2345E-15"),
            (0.000123456789012345, "0.000123456789012345"),
            (1.23456789012345e-05, "1.23456789012345E-05"),
            (2.5e-05, "0.000025"),
            (1.23456789012345e30, "1.23456789012345E+30"),
            (1.23456789012345e100, "1.2345678901235E+100"),
            (1.23456789012345e-300, "1.2345678901235E-300"),
            (1.7976931348623157e308, "1.7976931348623E+308"),
            (1234567.8912345669, "1234567.89123457"),
            (0.0, "0"),
        ] {
            assert_eq!(number_to_text(value), text, "{value:?}");
        }
    }

    /// Excel: `=TEXT(A1,"General")`.
    #[test]
    fn general_has_eleven_characters() {
        for (value, text) in [
            (1.0 / 3.0, "0.333333333"),
            (-1.0 / 3.0, "-0.333333333"),
            (0.1 + 0.2, "0.3"),
            (1e20, "1E+20"),
            (123456789012.0, "1.23457E+11"),
            (12345678901.0, "12345678901"),
            (0.00001234, "0.00001234"),
            (0.0001234567, "0.000123457"),
            (1234567.891234567, "1234567.891"),
            (99999999999.9, "1E+11"),
        ] {
            assert_eq!(general(value), text, "{value:?}");
        }
    }
}
