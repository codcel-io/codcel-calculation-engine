// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

//! Days as Excel counts them, with those that no calendar has.

use chrono::{DateTime, Datelike, NaiveDate, Utc};

/// A day as Excel shows it. Day 0, which a blank cell is, is `0 January 1900`, and day 60 is
/// `29 February 1900`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CalendarDay {
    /// Its number in a cell.
    pub(crate) number: i64,
    pub(crate) year: i32,
    pub(crate) month: u32,
    pub(crate) day: u32,
}

/// The number of a real day in Excel, which has a 29 February 1900.
fn number_of(date: NaiveDate) -> i64 {
    let days = i64::from(date.num_days_from_ce()) - 693_594;
    if days < 61 {
        days - 1
    } else {
        days
    }
}

impl CalendarDay {
    /// The day with this number, `date` being what the calendar has for it.
    pub(crate) fn new(number: i64, date: DateTime<Utc>) -> Self {
        let (year, month, day) = match number {
            0 => (1900, 1, 0),
            60 => (1900, 2, 29),
            _ => (date.year(), date.month(), date.day()),
        };
        CalendarDay {
            number,
            year,
            month,
            day,
        }
    }

    pub(crate) fn month_and_day(&self) -> (u32, u32) {
        (self.month, self.day)
    }
}

impl From<DateTime<Utc>> for CalendarDay {
    fn from(date: DateTime<Utc>) -> Self {
        CalendarDay {
            number: number_of(date.date_naive()),
            year: date.year(),
            month: date.month(),
            day: date.day(),
        }
    }
}

/// The week of the year: the first has 1 January, and each other starts on the weekday `first`
/// (0 is Sunday). `before` is the number of days since 1 January, whose weekday is `new_year`.
pub(crate) fn week_of_year(before: i64, new_year: i64, first: i64) -> i32 {
    ((before + (new_year - first).rem_euclid(7)).div_euclid(7) + 1) as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn days_have_excels_numbers() {
        for ((year, month, day), number) in [
            ((1900, 1, 1), 1),
            ((1900, 2, 28), 59),
            ((1900, 3, 1), 61),
            ((2024, 1, 1), 45292),
        ] {
            let date = Utc
                .with_ymd_and_hms(year, month, day, 12, 0, 0)
                .single()
                .unwrap();
            assert_eq!(CalendarDay::from(date).number, number);
        }
    }
}
