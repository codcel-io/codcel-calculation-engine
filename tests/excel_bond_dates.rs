// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

//! Excel's results of `ACCRINT` and `COUPDAYS` for dates all over the month, most of them at its end.
//! The files have a formula's arguments and its result in each row, with dates as Excel's serial numbers.

use chrono::{DateTime, Duration, TimeZone, Utc};
use codcel_calculation_engine::financial::codcel_accr_int::codcel_accr_int;
use codcel_calculation_engine::financial::codcel_coup_days::codcel_coup_days;

fn date(serial: f64) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(1899, 12, 30, 0, 0, 0)
        .single()
        .unwrap()
        + Duration::days(serial as i64)
}

/// The rows whose last column is not what `result` gives for the others.
fn wrong_rows(rows: &str, result: impl Fn(&[f64]) -> f64) -> Vec<String> {
    rows.lines()
        .skip(1)
        .filter_map(|row| {
            let numbers: Vec<f64> = row.split(',').map(|n| n.parse().unwrap()).collect();
            let (excel, arguments) = numbers.split_last().unwrap();
            let result = result(arguments);
            let is_same = (result - excel).abs() < 1e-9 * excel.abs().max(1.0);
            (!is_same).then(|| format!("{row}: {result}"))
        })
        .collect()
}

#[test]
fn accrued_interest_is_excel_s() {
    let wrong = wrong_rows(include_str!("excel_results/accrint.csv"), |row| {
        let (frequency, basis) = (row[3], Some(row[4] as i32));
        codcel_accr_int(
            date(row[0]),
            date(row[1]),
            date(row[2]),
            frequency,
            1.0,
            frequency as i32,
            basis,
            Some(row[5] != 0.0),
        )
        .unwrap()
    });
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn days_of_a_coupon_period_are_excel_s() {
    let wrong = wrong_rows(include_str!("excel_results/coupdays.csv"), |row| {
        codcel_coup_days(date(row[0]), date(row[1]), row[2] as i32, Some(1)).unwrap()
    });
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
