// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use super::calendar_day::CalendarDay;
use crate::date_system::DateSemantics;
use crate::date_time_base::excel_to_date_time;
use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use std::error::Error;

/// Excel-compatible `DATE` that constructs a date from year, month, and day components.
/// - `year`: the year; 1900 is added to one before 1900 (24 is 1924).
/// - `month`: the month component (values outside 1–12 roll over into adjacent years).
/// - `day`: the day component (values outside valid range roll over into adjacent months).
///   Returns a UTC `DateTime` at midnight or an error if the date isn't from 1900 to 9999.
pub fn codcel_date(
    year: i32,
    month: i32,
    day: i32,
) -> Result<DateTime<Utc>, Box<dyn Error + Send + Sync>> {
    let number = date_number(year, month, day)?;
    excel_to_date_time(number as f64, DateSemantics::EXCEL_1900)
}

/// The number of the day in Excel: 0 is the day before 1 January 1900, and 60 is 29 February 1900.
pub(crate) fn date_number(
    year: i32,
    month: i32,
    day: i32,
) -> Result<i64, Box<dyn Error + Send + Sync>> {
    let out_of_range = || "#NUM! DATE: the date must be from 1900 to 9999";
    if year > 9999 {
        return Err(out_of_range().into());
    }
    let year = i64::from(year) + if year < 1900 { 1900 } else { 0 };
    let months = i64::from(month) - 1;
    let year = year + months.div_euclid(12);
    if !(1900..=9999).contains(&year) {
        return Err(out_of_range().into());
    }
    let first = NaiveDate::from_ymd_opt(year as i32, months.rem_euclid(12) as u32 + 1, 1)
        .ok_or_else(out_of_range)?;
    let first = CalendarDay::from(first.and_time(NaiveTime::MIN).and_utc());
    // Excel takes no more than 32,767 days.
    let number = first.number + i64::from(day.min(32_767)) - 1;
    if !(0..=LAST_DAY).contains(&number) {
        return Err(out_of_range().into());
    }
    Ok(number)
}

/// The number of 31 December 9999.
const LAST_DAY: i64 = 2_958_465;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_date_basic() {
        // =DATE(2023, 5, 15) in US format
        // =DATE(2023; 5; 15) in German format
        let result = codcel_date(2023, 5, 15).unwrap();
        println!("{result}");
        // Expected: 2023-05-15T00:00:00Z
        assert_eq!(result.to_string(), "2023-05-15 00:00:00 UTC");
    }

    #[test]
    fn test_date_month_overflow() {
        // =DATE(2023, 14, 15) in US format
        // =DATE(2023; 14; 15) in German format
        let result = codcel_date(2023, 14, 15).unwrap();
        println!("{result}");
        // Expected: 2024-02-15T00:00:00Z
        assert_eq!(result.to_string(), "2024-02-15 00:00:00 UTC");
    }

    #[test]
    fn test_date_month_underflow() {
        // =DATE(2023, 0, 15) in US format
        // =DATE(2023; 0; 15) in German format
        let result = codcel_date(2023, 0, 15).unwrap();
        println!("{result}");
        // Expected: 2022-12-15T00:00:00Z
        assert_eq!(result.to_string(), "2022-12-15 00:00:00 UTC");
    }

    #[test]
    fn test_date_day_overflow() {
        // =DATE(2023, 2, 30) in US format
        // =DATE(2023; 2; 30) in German format
        let result = codcel_date(2023, 2, 30).unwrap();
        println!("{result}");
        // Expected: 2023-03-02T00:00:00Z
        assert_eq!(result.to_string(), "2023-03-02 00:00:00 UTC");
    }

    #[test]
    fn test_date_day_underflow() {
        // =DATE(2023, 3, 0) in US format
        // =DATE(2023; 3; 0) in German format
        let result = codcel_date(2023, 3, 0).unwrap();
        println!("{result}");
        // Expected: 2023-02-28T00:00:00Z
        assert_eq!(result.to_string(), "2023-02-28 00:00:00 UTC");
    }

    #[test]
    fn test_date_leap_year() {
        // =DATE(2024, 2, 29) in US format
        // =DATE(2024; 2; 29) in German format
        let result = codcel_date(2024, 2, 29).unwrap();
        println!("{result}");
        // Expected: 2024-02-29T00:00:00Z
        assert_eq!(result.to_string(), "2024-02-29 00:00:00 UTC");
    }

    #[test]
    fn test_date_invalid_year() {
        // =DATE(10000, 5, 15) in US format
        // =DATE(10000; 5; 15) in German format
        let result = codcel_date(10000, 5, 15);
        assert!(result.is_err());
    }

    #[test]
    fn invalid_input_returns_the_excel_error_kind() {
        use crate::excel_error::ExcelError;
        #[allow(dead_code)]
        fn d(y: i32, m: u32, day: u32) -> chrono::DateTime<chrono::Utc> {
            use chrono::TimeZone;
            chrono::Utc
                .with_ymd_and_hms(y, m, day, 0, 0, 0)
                .single()
                .expect("valid test date")
        }
        let err = codcel_date(10000, 1, 1).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
    }
}
