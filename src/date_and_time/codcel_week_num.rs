// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use super::calendar_day::week_of_year;
use chrono::{DateTime, Datelike, Utc};
use std::error::Error;

/// Excel-compatible `WEEKNUM` that returns the week number of a date within the year.
/// - `date`: a UTC datetime value.
/// - `return_type`: optional; the day the weeks start on (1 or none = Sunday, 2 = Monday, 11 to 17 = Monday to Sunday),
///   or 21 for ISO weeks.
///   Returns the week number (1–53) according to the specified return type, or an error for invalid types.
pub fn codcel_week_num(
    date: DateTime<Utc>,
    return_type: Option<i32>,
) -> Result<i32, Box<dyn Error + Send + Sync>> {
    let new_year = i64::from(date.weekday().num_days_from_sunday()) - i64::from(date.ordinal0());
    match first_weekday(return_type)? {
        Some(first) => Ok(week_of_year(i64::from(date.ordinal0()), new_year, first)),
        None => Ok(date.iso_week().week() as i32),
    }
}

/// The weekday on which the weeks of a `return_type` start (0 is Sunday); None for ISO weeks (21).
pub(crate) fn first_weekday(
    return_type: Option<i32>,
) -> Result<Option<i64>, Box<dyn Error + Send + Sync>> {
    match return_type.unwrap_or(1) {
        1 => Ok(Some(0)),
        2 => Ok(Some(1)),
        // Monday (11), ..., Sunday (17).
        given @ 11..=17 => Ok(Some(i64::from(given - 10) % 7)),
        21 => Ok(None),
        _ => Err("#NUM! WEEKNUM: Invalid return_type. Must be 1, 2, 11-17 or 21.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn create_date(year: i32, month: u32, day: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(year, month, day, 0, 0, 0)
            .single()
            .expect("valid test date")
    }

    #[test]
    fn test_week_num_default() {
        // =WEEKNUM("2023-05-15") in US format
        // =WEEKNUM("2023-05-15") in German format
        let date = create_date(2023, 5, 15);
        let result = codcel_week_num(date, None).unwrap();
        println!("{result}");
        assert_eq!(result, 20); // Weeks start on Sunday
    }

    #[test]
    fn test_week_num_type_1() {
        // =WEEKNUM("2023-05-15", 1) in US format
        // =WEEKNUM("2023-05-15"; 1) in German format
        let date = create_date(2023, 5, 15);
        let result = codcel_week_num(date, Some(1)).unwrap();
        println!("{result}");
        assert_eq!(result, 20); // Weeks start on Sunday
    }

    #[test]
    fn test_week_num_type_2() {
        // =WEEKNUM("2023-05-15", 2) in US format
        // =WEEKNUM("2023-05-15"; 2) in German format
        let date = create_date(2023, 5, 15);
        let result = codcel_week_num(date, Some(2)).unwrap();
        println!("{result}");
        assert_eq!(result, 21); // Weeks start on Monday
    }

    #[test]
    fn test_week_num_sunday() {
        // =WEEKNUM("2023-05-21", 1) in US format
        // =WEEKNUM("2023-05-21"; 1) in German format
        let date = create_date(2023, 5, 21); // Sunday
        let result = codcel_week_num(date, Some(1)).unwrap();
        println!("{result}");
        assert_eq!(result, 21); // Week 21 when week starts on Sunday
    }

    #[test]
    fn test_week_num_start_of_year() {
        // =WEEKNUM("2023-01-01", 1) in US format
        // =WEEKNUM("2023-01-01"; 1) in German format
        let date = create_date(2023, 1, 1); // Sunday, January 1
        let result = codcel_week_num(date, Some(1)).unwrap();
        println!("{result}");
        assert_eq!(result, 1); // First week of the year
    }

    #[test]
    fn test_week_num_end_of_year() {
        // =WEEKNUM("2023-12-31", 1) in US format
        // =WEEKNUM("2023-12-31"; 1) in German format
        let date = create_date(2023, 12, 31); // Sunday, December 31
        let result = codcel_week_num(date, Some(1)).unwrap();
        println!("{result}");
        assert_eq!(result, 53); // Last week of the year
    }

    #[test]
    fn test_week_num_type_11() {
        // =WEEKNUM("2023-05-15", 11) in US format
        // =WEEKNUM("2023-05-15"; 11) in German format
        let date = create_date(2023, 5, 15); // Monday
        let result = codcel_week_num(date, Some(11)).unwrap();
        println!("{result}");
        assert_eq!(result, 21); // Weeks start on Monday
    }

    #[test]
    fn test_week_num_type_17() {
        // =WEEKNUM("2023-05-21", 17) in US format
        // =WEEKNUM("2023-05-21"; 17) in German format
        let date = create_date(2023, 5, 21); // Sunday
        let result = codcel_week_num(date, Some(17)).unwrap();
        println!("{result}");
        assert_eq!(result, 21); // Weeks start on Sunday
    }

    #[test]
    fn test_week_num_invalid_type() {
        // =WEEKNUM("2023-05-15", 22) in US format
        // =WEEKNUM("2023-05-15"; 22) in German format
        let date = create_date(2023, 5, 15);
        let result = codcel_week_num(date, Some(22));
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
        let err = codcel_week_num(d(2024, 1, 1), Some(0)).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
    }
}
