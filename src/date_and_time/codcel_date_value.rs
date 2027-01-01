// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::date_and_time::try_parse_excel_formats::try_parse_excel_formats;
use crate::date_and_time::try_parse_month_day_formats::try_parse_month_day_formats;
use crate::date_and_time::try_parse_standard_formats::try_parse_standard_formats;
use crate::date_and_time::typed_date_time::{typed_date, typed_date_and_time};
use crate::date_system::DateSemantics;
use crate::date_time_base::date_time_to_excel;
use chrono::{Datelike, NaiveTime, TimeZone, Utc};
use std::error::Error;

/// Excel-compatible `DATEVALUE` that converts a date string to an Excel serial number.
/// - `date_text`: a string representing a date in various formats (ISO, US, Excel, etc.).
/// - `dates`: the serial convention to encode into.
///
/// Returns the Excel serial number or an error if the string cannot be parsed. `1/2/2024` is
/// 1 February; [`codcel_date_value_in`] can read it as in the United States.
pub fn codcel_date_value<S: AsRef<str>>(
    date_text: S,
    dates: DateSemantics,
) -> Result<f64, Box<dyn Error + Send + Sync>> {
    codcel_date_value_in(date_text, dates, false)
}

/// [`codcel_date_value`], with `1/2/2024` as 2 January when `month_first`.
pub fn codcel_date_value_in<S: AsRef<str>>(
    date_text: S,
    dates: DateSemantics,
    month_first: bool,
) -> Result<f64, Box<dyn Error + Send + Sync>> {
    let date_text = date_text.as_ref().trim();

    if date_text.is_empty() {
        return Err("DATEVALUE: Date text is empty".into());
    }

    // A time alone is day 0, and `25:00` after a date is on the next day.
    let day = |text: &str| date_of(text, dates, month_first);
    match typed_date_and_time(date_text, day) {
        Some((day, time)) => Ok((day.unwrap_or(0.0) + time).floor()),
        None => Err(format!("DATEVALUE: Could not parse date string: {date_text}").into()),
    }
}

/// The serial number of a text that is only a date.
pub(crate) fn date_of(date_text: &str, dates: DateSemantics, month_first: bool) -> Option<f64> {
    let dt = typed_date(date_text, month_first)
        .map(|date| Utc.from_utc_datetime(&date.and_time(NaiveTime::MIN)))
        .or_else(|| try_parse_standard_formats(date_text))
        .or_else(|| try_parse_month_day_formats(date_text))
        .or_else(|| try_parse_excel_formats(date_text))
        .filter(|date| (1900..=9999).contains(&date.year()))?;
    date_time_to_excel(&dt, dates).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The existing expectations all pin Excel's own serials, so the tests read
    /// better with the convention bound once rather than repeated per call.
    fn codcel_date_value_excel_1900(date_text: &str) -> Result<f64, Box<dyn Error + Send + Sync>> {
        codcel_date_value(date_text, DateSemantics::EXCEL_1900)
    }

    #[test]
    fn test_date_value_iso_format() {
        // =DATEVALUE("2023-05-20") in US format
        // =DATEVALUE("2023-05-20") in German format
        let result = codcel_date_value_excel_1900("2023-05-20").unwrap();
        println!("{result}");
        assert!((result - 45066.0).abs() < 0.0001);
    }

    #[test]
    fn the_month_can_be_first() {
        let date = |text, month_first| {
            codcel_date_value_in(text, DateSemantics::EXCEL_1900, month_first).unwrap()
        };
        assert_eq!(date("1/2/2024", false), 45323.0);
        assert_eq!(date("1/2/2024", true), 45293.0);
        assert_eq!(date("20/5/2023", true), 45066.0);
    }

    #[test]
    fn test_date_value_us_format() {
        // =DATEVALUE("5/20/2023") in US format
        // =DATEVALUE("5/20/2023") in German format
        let result = codcel_date_value_excel_1900("5/20/2023").unwrap();
        println!("{result}");
        assert!((result - 45066.0).abs() < 0.0001);
    }

    #[test]
    fn test_date_value_month_day_format() {
        // =DATEVALUE("May 20, 2023") in US format
        // =DATEVALUE("May 20, 2023") in German format
        let result = codcel_date_value_excel_1900("May 20, 2023").unwrap();
        println!("{result}");
        assert!((result - 45066.0).abs() < 0.0001);
    }

    #[test]
    fn test_date_value_excel_format() {
        // =DATEVALUE("20-May-2023") in US format
        // =DATEVALUE("20-May-2023") in German format
        let result = codcel_date_value_excel_1900("20-May-2023").unwrap();
        println!("{result}");
        assert!((result - 45066.0).abs() < 0.0001);
    }

    #[test]
    fn test_date_value_empty_string() {
        // =DATEVALUE("") in US format
        // =DATEVALUE("") in German format
        let result = codcel_date_value_excel_1900("");
        assert!(result.is_err());
    }

    #[test]
    fn test_date_value_invalid_format() {
        // =DATEVALUE("not a date") in US format
        // =DATEVALUE("not a date") in German format
        let result = codcel_date_value_excel_1900("not a date");
        assert!(result.is_err());
    }
}
