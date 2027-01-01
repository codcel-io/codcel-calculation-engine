// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

//! Dates and times as a text holds them, for `DATEVALUE`, `TIMEVALUE` and `VALUE`.

use crate::value_format::ValueFormat;
use chrono::{Datelike, NaiveDate};

/// The days in a time such as `10:30`, `25:30` (more than one day), `10:30:15.5`, `30:15.5`
/// (minutes and seconds), `3 PM` or `3:30 p`, or `None` when it is not one.
///
/// As in Excel, a number alone is not a time, there has to be a space before AM or PM, and minutes
/// and seconds can be 60 or more without one.
pub(crate) fn typed_time(text: &str) -> Option<f64> {
    let text = text.trim();
    let half = text
        .rsplit_once(char::is_whitespace)
        .and_then(|(clock, half)| {
            let afternoon = match half.to_ascii_lowercase().as_str() {
                "am" | "a" => false,
                "pm" | "p" => true,
                _ => return None,
            };
            Some((clock.trim_end(), afternoon))
        });
    let clock = half.map_or(text, |(clock, _)| clock);

    let mut parts: Vec<&str> = clock.split(':').map(str::trim).collect();
    if parts.len() > 3 || parts.len() == 1 && half.is_none() {
        return None;
    }
    // `10:` is 10:00, and `10:30:` is 10:30:00.
    if parts.len() > 1 && parts.last() == Some(&"") {
        parts.pop();
    }
    let number = |text: &str| {
        let is_whole = (1..=4).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit());
        let has_zeros = text.len() > 2 && text.starts_with('0');
        (is_whole && !has_zeros).then(|| text.parse::<f64>().ok())?
    };
    // Seconds have decimals to the millisecond.
    let seconds = |text: &str| {
        let (whole, decimals) = text.split_once('.').unwrap_or((text, ""));
        if !decimals.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let part = format!("0.{decimals}0").parse::<f64>().ok()?;
        Some(number(whole)? + (part * 1000.0).round() / 1000.0)
    };
    let (hours, minutes, seconds) = match parts.as_slice() {
        [hours] => (number(hours)?, 0.0, 0.0),
        [minutes, last] if last.contains('.') => (0.0, number(minutes)?, seconds(last)?),
        [hours, minutes] => (number(hours)?, number(minutes)?, 0.0),
        [hours, minutes, last] => (number(hours)?, number(minutes)?, seconds(last)?),
        _ => return None,
    };
    let hours = match half {
        Some(_) if hours > 12.0 || minutes >= 60.0 || seconds > 60.0 => return None,
        Some((_, afternoon)) => hours % 12.0 + if afternoon { 12.0 } else { 0.0 },
        None => hours,
    };
    Some((hours * 3600.0 + minutes * 60.0 + seconds) / 86_400.0)
}

/// The date in a text such as `5/1/2024`, `2024-01-05`, `5 Jan 2024`, `Jan 2024` (its first day) or
/// `5 Jan` (this year), or `None` when it is not one.
///
/// Where a text can be read in more than one way, it is as Excel reads it in the region: with
/// `month_first`, `5/1/2024` is 1 May and `Jan 24` is 24 January, otherwise 5 January and
/// January 2024.
pub(crate) fn typed_date(text: &str, month_first: bool) -> Option<NaiveDate> {
    let parts = parts_of(text.trim())?;
    let valid = |year: i32, month: u32, day: u32| NaiveDate::from_ymd_opt(year, month, day);
    let this_year = || crate::clock::now(&ValueFormat::default()).year();
    let in_order = |first: u32, second: u32| match month_first {
        true => (second, first),
        false => (first, second),
    };
    match parts.as_slice() {
        [Part::Number(year, 4), Part::Number(month, _), Part::Number(day, _)] => {
            valid(*year as i32, *month, *day)
        }
        [Part::Number(first, 1..=2), Part::Number(second, 1..=2), Part::Number(year, digits)] => {
            let (day, month) = in_order(*first, *second);
            let year = whole_year(*year, *digits)?;
            valid(year, month, day).or_else(|| valid(year, day, month))
        }
        [Part::Number(month, 1..=2), Part::Number(year, 4)] => valid(*year as i32, *month, 1),
        [Part::Number(first, 1..=2), Part::Number(second, digits @ 1..=2)] => {
            let (day, month) = in_order(*first, *second);
            valid(this_year(), month, day).or_else(|| {
                // `1/45` is January 1945, but `1/0` is not that of 2000.
                let year = whole_year(*second, *digits).filter(|_| *second > 0)?;
                valid(year, *first, 1)
            })
        }
        [Part::Number(day, 1..=2), Part::Month(month, _), Part::Number(year, digits)] => {
            valid(whole_year(*year, *digits)?, *month, *day)
        }
        [Part::Number(day, 1..=2), Part::Month(month, _)] => valid(this_year(), *month, *day),
        [Part::Month(month, true), Part::Number(day, 1..=2), Part::Number(year, 4)] => {
            valid(*year as i32, *month, *day)
        }
        [Part::Month(month, is_usual), Part::Number(number, digits)] => (month_first && *is_usual)
            .then(|| valid(this_year(), *month, *number).filter(|_| *digits <= 2))
            .flatten()
            .or_else(|| valid(whole_year(*number, *digits)?, *month, 1)),
        _ => None,
    }
}

/// The date and the time in a text, either of them first. `None` when it has neither.
pub(crate) fn typed_date_and_time(
    text: &str,
    date: impl Fn(&str) -> Option<f64>,
) -> Option<(Option<f64>, f64)> {
    let text = text.trim();
    if let Some(time) = typed_time(text) {
        return Some((None, time));
    }
    if let Some(date) = date(text) {
        return Some((Some(date), 0.0));
    }
    text.char_indices()
        .filter(|(_, c)| c.is_whitespace())
        .find_map(|(at, _)| {
            let (first, second) = text.split_at(at);
            let of = |day: &str, clock: &str| Some((Some(date(day.trim())?), typed_time(clock)?));
            of(first, second).or_else(|| of(second, first))
        })
}

enum Part {
    /// A number and how many digits it has.
    Number(u32, usize),
    Month(u32, bool),
}

/// The numbers and month names of a date, or `None` when it has anything else. A slash or a hyphen
/// separates them. Beside a month name a space, a comma or nothing does too.
fn parts_of(text: &str) -> Option<Vec<Part>> {
    let mut parts: Vec<Part> = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let kind = |c: char| (c.is_ascii_digit(), c.is_alphabetic());
        let first = kind(rest.chars().next()?);
        let end = rest.find(|c| kind(c) != first).unwrap_or(rest.len());
        let part = match first {
            (true, _) => Part::Number(rest[..end].parse().ok()?, end),
            (_, true) => {
                let (month, is_usual) = month_named(&rest[..end])?;
                Part::Month(month, is_usual)
            }
            _ => return None,
        };
        let after = &rest[end..];
        rest = after.trim_start_matches(|c: char| !c.is_alphanumeric());
        let separator = after[..after.len() - rest.len()].trim();
        let beside_a_month =
            matches!(part, Part::Month(..)) || rest.starts_with(|c: char| c.is_alphabetic());
        let separates = match separator {
            "/" | "-" => !rest.is_empty(),
            "" => rest.is_empty() || beside_a_month,
            "," => {
                !rest.is_empty()
                    && (beside_a_month || matches!(parts.last(), Some(Part::Month(..))))
            }
            _ => false,
        };
        // `Jan 5 2024`: a space between the day and the year, after a month.
        let after_a_month = separator.is_empty() && matches!(parts.last(), Some(Part::Month(..)));
        if !separates && !after_a_month {
            return None;
        }
        parts.push(part);
    }
    Some(parts)
}

/// The month of a name or of its first letters, and whether those are all of them or three. Excel
/// takes `5 Sept 2024` and `Sept 2024`, but not `Sept 5, 2024`.
fn month_named(text: &str) -> Option<(u32, bool)> {
    const MONTHS: [&str; 12] = [
        "january",
        "february",
        "march",
        "april",
        "may",
        "june",
        "july",
        "august",
        "september",
        "october",
        "november",
        "december",
    ];
    let text = text.to_lowercase();
    let at = MONTHS
        .iter()
        .position(|month| text.len() >= 3 && month.starts_with(&text))?;
    let is_usual = text.len() == 3 || text == MONTHS[at];
    Some((at as u32 + 1, is_usual))
}

/// A year of one or two digits is from 1930 to 2029. One of three is no year.
fn whole_year(year: u32, digits: usize) -> Option<i32> {
    let year = year as i32;
    match digits {
        1 | 2 if year < 30 => Some(2000 + year),
        1 | 2 => Some(1900 + year),
        4 => Some(year),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Excel's `TIMEVALUE`, or `VALUE` for more than one day, of each.
    #[test]
    fn times() {
        for (text, days) in [
            ("10:30", 0.4375),
            (" 10 : 30 ", 0.4375),
            ("10:", 0.4166666666666667),
            ("10:30:", 0.4375),
            ("25:30", 1.0625),
            ("9999:59", 416.6659722222222),
            ("10:75", 0.46875),
            ("10:100", 0.4861111111111111),
            ("10:59:61", 0.4583449074074074),
            ("10:30:15.5", 0.4376793981481481),
            ("10:30:15.", 0.4376736111111111),
            ("30:15.5", 0.02101273148148148),
            ("12 am", 0.0),
            ("0 pm", 0.5),
            ("12 pm", 0.5),
            ("1 a", 0.041666666666666664),
            ("1:30 p", 0.5625),
            ("1:30:15 Pm", 0.5626736111111111),
            ("11:59:59.9999 PM", 1.0),
        ] {
            let time = typed_time(text).unwrap_or(f64::NAN);
            assert!((time - days).abs() < 1e-12, "{text}: {time} {days}");
        }
        for text in [
            "",
            "abc",
            "10",
            "10.5",
            "10PM",
            "1:30p",
            "13 pm",
            "13:00 PM",
            "1:75 PM",
            "1.30 PM",
            "1:002",
            "001:30",
            "10000:00",
            "-1:00",
            ":30",
            "1:2:3:4",
            "1:30 P.M.",
        ] {
            assert_eq!(typed_time(text), None, "{text}");
        }
    }

    /// Excel's `DATEVALUE` of each in the United Kingdom, then in the United States.
    #[test]
    fn dates() {
        let date = |text: &str, month_first| typed_date(text, month_first).map(|d| d.to_string());
        for (text, expected) in [
            ("5/1/2024", "2024-01-05"),
            ("5-1-2024", "2024-01-05"),
            ("5 / 1 / 2024", "2024-01-05"),
            ("2024/1/5", "2024-01-05"),
            ("5/1/24", "2024-01-05"),
            ("5/1/29", "2029-01-05"),
            ("5/1/30", "1930-01-05"),
            ("24-1-5", "2005-01-24"),
            ("5 Jan 2024", "2024-01-05"),
            ("5-Jan-24", "2024-01-05"),
            ("5/January/24", "2024-01-05"),
            ("5Jan2024", "2024-01-05"),
            ("5 January, 2024", "2024-01-05"),
            ("Jan 5, 2024", "2024-01-05"),
            ("Jan 2024", "2024-01-01"),
            ("Jan-2024", "2024-01-01"),
            ("jan-24", "2024-01-01"),
            ("5 Sept 2023", "2023-09-05"),
            ("5-Augu-23", "2023-08-05"),
            ("Sept 2023", "2023-09-01"),
            ("Jan 45", "1945-01-01"),
            ("1/2024", "2024-01-01"),
            ("1/45", "1945-01-01"),
        ] {
            assert_eq!(date(text, false).as_deref(), Some(expected), "{text}");
        }
        for (text, expected) in [
            ("5/1/2024", "2024-05-01"),
            ("5/1/24", "2024-05-01"),
            ("5 Jan 2024", "2024-01-05"),
            ("Jan 2024", "2024-01-01"),
            ("Jan 45", "1945-01-01"),
        ] {
            assert_eq!(date(text, true).as_deref(), Some(expected), "{text}");
        }
        for text in [
            "",
            "45292",
            "20240105",
            "1.5",
            "5.1.2024",
            "1 1 2024",
            "Janu 5 2024",
            "5 Ma 2024",
            "5 Augxst 2024",
            "2024 Jan",
            "Jan 124",
            "13/2024",
            "1/0",
            "1/00",
            "31/2",
            "29/2/2023",
            "5/1/124",
            "5/1/10000",
            "5/",
            "/5/1/2024",
            "5 Jan 2024 x",
        ] {
            assert_eq!(date(text, false), None, "{text}");
        }
    }

    #[test]
    fn a_date_with_a_time() {
        let date = |text: &str| typed_date(text, false).map(|date| f64::from(date.day()));
        let both = |text: &str| typed_date_and_time(text, date);
        assert_eq!(both("12:00"), Some((None, 0.5)));
        assert_eq!(both("2024-01-02"), Some((Some(2.0), 0.0)));
        assert_eq!(both("2024-01-02 12:00"), Some((Some(2.0), 0.5)));
        assert_eq!(both("12:00 2024-01-02"), Some((Some(2.0), 0.5)));
        assert_eq!(both("5 Jan 2024 6 PM"), Some((Some(5.0), 0.75)));
        assert_eq!(both("6 PM 5-Jan-24"), Some((Some(5.0), 0.75)));
        assert_eq!(both("5 Jan 2024 x"), None);
    }
}
