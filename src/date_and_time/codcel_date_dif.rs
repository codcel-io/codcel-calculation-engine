// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use super::calendar_day::CalendarDay;
use super::days_in_month::days_in_month;
use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use std::error::Error;

/// Excel-compatible `DATEDIF` that calculates the difference between two dates.
/// - `start_date`: the starting date (must be before or equal to end_date).
/// - `end_date`: the ending date.
/// - `unit`: the unit of time to return (`"Y"` years, `"M"` months, `"D"` days, `"MD"` days ignoring months/years, `"YM"` months ignoring years, `"YD"` days ignoring years).
///   Returns the difference as an integer or an error for invalid unit or reversed dates.
pub fn codcel_date_dif<S: AsRef<str>>(
    start_date: DateTime<Utc>,
    end_date: DateTime<Utc>,
    unit: S,
) -> Result<i32, Box<dyn Error + Send + Sync>> {
    date_dif_of(start_date.into(), end_date.into(), unit.as_ref())
}

pub(crate) fn date_dif_of(
    start: CalendarDay,
    end: CalendarDay,
    unit: &str,
) -> Result<i32, Box<dyn Error + Send + Sync>> {
    if end.number < start.number {
        return Err("#NUM! DATEDIF: end_date must be greater than or equal to start_date".into());
    }
    let years = end.year - start.year;
    let months = years * 12 + end.month as i32 - start.month as i32;
    // The last month isn't complete.
    let months = months - i32::from(end.day < start.day);

    match unit.to_uppercase().as_str() {
        "Y" => Ok(years - i32::from(end.month_and_day() < start.month_and_day())),
        "M" => Ok(months),
        "D" => Ok((end.number - start.number) as i32),
        // Days since the last complete month: those of the month before `end` count as they are.
        "MD" => days_of_month(start, end),
        "YM" => Ok(months.rem_euclid(12)),
        // The complete months after `start`, in its own year, then the days of "MD".
        "YD" => {
            let month = start.month as i32 - 1 + months.rem_euclid(12);
            let (year, month) = (start.year + month / 12, month % 12 + 1);
            let first = NaiveDate::from_ymd_opt(year, month as u32, 1)
                .ok_or("#NUM! DATEDIF: a date is out of range")?;
            let first = CalendarDay::from(first.and_time(NaiveTime::MIN).and_utc());
            let whole = first.number + i64::from(start.day) - 1 - start.number;
            Ok(whole as i32 + days_of_month(start, end)?)
        }
        _ => Err(
            "#NUM! DATEDIF: Invalid unit. Supported units are 'Y', 'M', 'D', 'MD', 'YM', 'YD'."
                .into(),
        ),
    }
}

/// The days of `end` since the last complete month, less than 0 after a month that has no day like
/// that of `start`: Excel gives -1 for 31 January to 1 March 2024.
fn days_of_month(
    start: CalendarDay,
    end: CalendarDay,
) -> Result<i32, Box<dyn Error + Send + Sync>> {
    let rest = end.day as i32 - start.day as i32;
    if rest >= 0 {
        return Ok(rest);
    }
    let (year, month) = match end.month {
        1 => (end.year - 1, 12),
        month => (end.year, month - 1),
    };
    Ok(rest + days_in_month("DATEDIF", year, month)? as i32)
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
    fn test_date_dif_years() {
        // =DATEDIF("2020-01-15", "2023-05-20", "Y") in US format
        // =DATEDIF("2020-01-15"; "2023-05-20"; "Y") in German format
        let start_date = create_date(2020, 1, 15);
        let end_date = create_date(2023, 5, 20);
        let result = codcel_date_dif(start_date, end_date, "Y").unwrap();
        println!("{result}");
        // Expected: 3
        assert_eq!(result, 3);
    }

    #[test]
    fn test_date_dif_months() {
        // =DATEDIF("2020-01-15", "2023-05-20", "M") in US format
        // =DATEDIF("2020-01-15"; "2023-05-20"; "M") in German format
        let start_date = create_date(2020, 1, 15);
        let end_date = create_date(2023, 5, 20);
        let result = codcel_date_dif(start_date, end_date, "M").unwrap();
        println!("{result}");
        // Expected: 40
        assert_eq!(result, 40);
    }

    #[test]
    fn test_date_dif_days() {
        // =DATEDIF("2020-01-15", "2023-05-20", "D") in US format
        // =DATEDIF("2020-01-15"; "2023-05-20"; "D") in German format
        let start_date = create_date(2020, 1, 15);
        let end_date = create_date(2023, 5, 20);
        let result = codcel_date_dif(start_date, end_date, "D").unwrap();
        println!("{result}");
        // Expected: 1221
        assert_eq!(result, 1221);
    }

    #[test]
    fn test_date_dif_md_end_date_in_january() {
        // =DATEDIF("2023-03-20", "2024-01-05", "MD")
        // Regression: the rollover branch used to compute month `prev_month + 1` == 13 and
        // unwrap the resulting `None`, so every January end date with end.day < start.day
        // aborted the process instead of returning a number.
        let start_date = create_date(2023, 3, 20);
        let end_date = create_date(2024, 1, 5);
        let result = codcel_date_dif(start_date, end_date, "MD").unwrap();
        println!("{result}");
        // December 2023 has 31 days: 5 + 31 - 20
        assert_eq!(result, 16);
    }

    #[test]
    fn test_date_dif_md_rollover_into_february() {
        // =DATEDIF("2023-01-28", "2024-03-05", "MD") — February 2024 has 29 days.
        let result =
            codcel_date_dif(create_date(2023, 1, 28), create_date(2024, 3, 5), "MD").unwrap();
        assert_eq!(result, 6);

        // =DATEDIF("2022-01-28", "2023-03-05", "MD") — February 2023 has 28 days.
        let result =
            codcel_date_dif(create_date(2022, 1, 28), create_date(2023, 3, 5), "MD").unwrap();
        assert_eq!(result, 5);
    }

    #[test]
    fn test_date_dif_days_ignoring_months_years() {
        // =DATEDIF("2020-01-15", "2023-05-20", "MD") in US format
        // =DATEDIF("2020-01-15"; "2023-05-20"; "MD") in German format
        let start_date = create_date(2020, 1, 15);
        let end_date = create_date(2023, 5, 20);
        let result = codcel_date_dif(start_date, end_date, "MD").unwrap();
        println!("{result}");
        // Expected: 5
        assert_eq!(result, 5);
    }

    #[test]
    fn test_date_dif_months_ignoring_years() {
        // =DATEDIF("2020-01-15", "2023-05-20", "YM") in US format
        // =DATEDIF("2020-01-15"; "2023-05-20"; "YM") in German format
        let start_date = create_date(2020, 1, 15);
        let end_date = create_date(2023, 5, 20);
        let result = codcel_date_dif(start_date, end_date, "YM").unwrap();
        println!("{result}");
        // Expected: 4
        assert_eq!(result, 4);
    }

    #[test]
    fn test_date_dif_days_ignoring_years() {
        // =DATEDIF("2020-01-15", "2023-05-20", "YD") in US format
        // =DATEDIF("2020-01-15"; "2023-05-20"; "YD") in German format
        let start_date = create_date(2020, 1, 15);
        let end_date = create_date(2023, 5, 20);
        let result = codcel_date_dif(start_date, end_date, "YD").unwrap();
        println!("{result}");
        // Expected: 126
        assert_eq!(result, 126);
    }

    #[test]
    fn test_date_dif_invalid_unit() {
        // =DATEDIF("2020-01-15", "2023-05-20", "X") in US format
        // =DATEDIF("2020-01-15"; "2023-05-20"; "X") in German format
        let start_date = create_date(2020, 1, 15);
        let end_date = create_date(2023, 5, 20);
        let result = codcel_date_dif(start_date, end_date, "X");
        assert!(result.is_err());
    }

    #[test]
    fn test_date_dif_invalid_dates() {
        // =DATEDIF("2023-05-20", "2020-01-15", "Y") in US format
        // =DATEDIF("2023-05-20"; "2020-01-15"; "Y") in German format
        let start_date = create_date(2023, 5, 20);
        let end_date = create_date(2020, 1, 15);
        let result = codcel_date_dif(start_date, end_date, "Y");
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
        let err = codcel_date_dif(d(2025, 1, 1), d(2024, 1, 1), "D").unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
    }
}
