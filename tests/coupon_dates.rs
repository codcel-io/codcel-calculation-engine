// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

//! Excel's results for securities that mature at the end of a month or near it.

use chrono::{DateTime, TimeZone, Utc};
use codcel_calculation_engine::financial::codcel_coup_day_bs::codcel_coup_day_bs;
use codcel_calculation_engine::financial::codcel_coup_days_nc::codcel_coup_days_nc;
use codcel_calculation_engine::financial::codcel_coup_ncd::codcel_coup_ncd;
use codcel_calculation_engine::financial::codcel_coup_num::codcel_coup_num;
use codcel_calculation_engine::financial::codcel_coup_pcd::codcel_coup_pcd;
use codcel_calculation_engine::financial::codcel_duration::codcel_duration;
use codcel_calculation_engine::financial::codcel_price::codcel_price;

type Day = (i32, u32, u32);

fn date((year, month, day): Day) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(year, month, day, 0, 0, 0)
        .single()
        .unwrap()
}

fn serial(date: DateTime<Utc>) -> f64 {
    (date - self::date((1899, 12, 30))).num_days() as f64
}

/// A coupon rate of 5% and a yield of 6%.
fn result(function: &str, from: Day, to: Day, frequency: i32, basis: i32) -> f64 {
    let (from, to, basis) = (date(from), date(to), Some(basis));
    match function {
        "COUPPCD" => serial(codcel_coup_pcd(from, to, frequency, basis).unwrap()),
        "COUPNCD" => serial(codcel_coup_ncd(from, to, frequency, basis).unwrap()),
        "COUPNUM" => f64::from(codcel_coup_num(from, to, frequency, basis).unwrap()),
        "COUPDAYBS" => f64::from(codcel_coup_day_bs(from, to, frequency, basis).unwrap()),
        "COUPDAYSNC" => codcel_coup_days_nc(from, to, frequency, basis).unwrap(),
        "PRICE" => codcel_price(from, to, 0.05, 0.06, 100.0, frequency, basis).unwrap(),
        _ => codcel_duration(from, to, 0.05, 0.06, frequency, basis).unwrap(),
    }
}

#[test]
fn coupons_at_the_end_of_a_month_are_excel_s() {
    #[rustfmt::skip]
    let cases = [
        ("COUPPCD", (2023, 8, 29), (2026, 12, 30), 2, 0, 45107.0),
        ("COUPPCD", (2024, 3, 30), (2028, 2, 29), 1, 0, 45351.0),
        ("COUPPCD", (2024, 5, 15), (2025, 8, 30), 2, 0, 45351.0),
        ("COUPPCD", (2023, 2, 27), (2026, 8, 31), 4, 0, 44895.0),
        ("COUPPCD", (2024, 2, 29), (2026, 5, 31), 2, 0, 45260.0),
        ("COUPPCD", (2024, 1, 10), (2028, 2, 29), 2, 0, 45169.0),
        ("COUPNCD", (2025, 3, 31), (2025, 8, 30), 4, 0, 45807.0),
        ("COUPNCD", (2023, 8, 29), (2026, 5, 31), 1, 0, 45443.0),
        ("COUPNCD", (2023, 2, 27), (2025, 10, 28), 2, 0, 45044.0),
        ("COUPNCD", (2023, 8, 29), (2025, 8, 30), 2, 0, 45168.0),
        ("COUPNCD", (2024, 3, 30), (2025, 10, 28), 2, 0, 45410.0),
        ("COUPNCD", (2023, 2, 27), (2026, 12, 30), 4, 0, 45015.0),
        ("COUPNUM", (2024, 10, 30), (2025, 11, 30), 2, 0, 3.0),
        ("COUPNUM", (2025, 3, 31), (2025, 10, 28), 2, 0, 2.0),
        ("COUPNUM", (2023, 12, 31), (2025, 10, 28), 2, 0, 4.0),
        ("COUPNUM", (2024, 3, 30), (2025, 4, 30), 4, 0, 5.0),
        ("COUPNUM", (2023, 2, 28), (2025, 10, 28), 4, 0, 11.0),
        ("COUPNUM", (2023, 2, 27), (2028, 2, 28), 4, 0, 21.0),
        ("COUPDAYBS", (2024, 4, 30), (2028, 2, 29), 4, 1, 61.0),
        ("COUPDAYBS", (2023, 2, 27), (2026, 8, 31), 4, 4, 87.0),
        ("COUPDAYBS", (2024, 1, 10), (2028, 2, 29), 4, 0, 40.0),
        ("COUPDAYBS", (2025, 3, 31), (2025, 4, 30), 2, 4, 150.0),
        ("COUPDAYBS", (2023, 2, 27), (2025, 10, 28), 2, 0, 119.0),
        ("COUPDAYBS", (2024, 2, 29), (2025, 8, 30), 1, 1, 183.0),
        ("COUPDAYSNC", (2024, 2, 28), (2026, 5, 31), 2, 1, 93.0),
        ("COUPDAYSNC", (2024, 10, 30), (2025, 4, 30), 1, 4, 180.0),
        ("COUPDAYSNC", (2024, 5, 15), (2026, 12, 30), 2, 0, 45.0),
        ("COUPDAYSNC", (2024, 1, 10), (2026, 12, 30), 1, 0, 350.0),
        ("COUPDAYSNC", (2023, 2, 28), (2025, 10, 28), 4, 4, 60.0),
        ("COUPDAYSNC", (2024, 10, 30), (2027, 3, 31), 1, 0, 150.0),
        ("PRICE", (2024, 1, 10), (2026, 5, 31), 4, 4, 97.78750183741766),
        ("PRICE", (2023, 2, 28), (2026, 12, 30), 4, 1, 96.59612675419503),
        ("PRICE", (2023, 12, 31), (2025, 8, 29), 2, 4, 98.43047716440219),
        ("PRICE", (2024, 5, 15), (2025, 10, 28), 2, 4, 98.62518592607223),
        ("PRICE", (2024, 10, 30), (2025, 8, 30), 4, 4, 99.19097499613196),
        ("PRICE", (2024, 4, 30), (2026, 12, 30), 1, 0, 97.56917831739605),
        ("DURATION", (2023, 12, 31), (2026, 8, 31), 1, 0, 2.5240141019226234),
        ("DURATION", (2024, 8, 31), (2028, 2, 28), 4, 0, 3.2188473548137697),
        ("DURATION", (2023, 2, 27), (2025, 11, 30), 2, 1, 2.5754970980821215),
        ("DURATION", (2023, 12, 31), (2028, 2, 28), 2, 1, 3.735318731450106),
        ("DURATION", (2024, 2, 28), (2026, 5, 31), 2, 4, 2.1349174541598184),
        ("DURATION", (2024, 4, 30), (2026, 1, 29), 4, 0, 1.6830781238163017),
    ];
    for (function, from, to, frequency, basis, expected) in cases {
        let result = result(function, from, to, frequency, basis);
        assert!(
            (result - expected).abs() < 1e-9,
            "{function}({from:?}, {to:?}, {frequency}, {basis}) is {result}, not {expected}"
        );
    }
}
