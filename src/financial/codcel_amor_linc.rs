// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::date_time_base::{calculate_360_days, calculate_actual_days, is_leap_year};
use chrono::{DateTime, Datelike, Utc};
use std::error::Error;

/// Calculates the depreciation for each accounting period using the linear depreciation method
///
/// # Arguments
///
/// * `cost` - The cost of the asset
/// * `date_purchased` - The date the asset was purchased
/// * `first_period_end` - The date of the end of the first period
/// * `salvage` - The salvage value of the asset
/// * `period` - The period for which to calculate depreciation
/// * `rate` - The rate of depreciation
/// * `basis` - The day count basis to use (0-4)
#[allow(clippy::too_many_arguments)]
pub fn codcel_amor_linc(
    cost: f64,
    date_purchased: DateTime<Utc>,
    first_period_end: DateTime<Utc>,
    salvage: f64,
    period: i32,
    rate: f64,
    basis: Option<i32>,
) -> Result<f64, Box<dyn Error + Send + Sync>> {
    // Validate inputs
    if cost <= 0.0 {
        return Err("#NUM! AMORLINC: Cost must be positive".into());
    }
    if salvage < 0.0 {
        return Err("#NUM! AMORLINC: Salvage value cannot be negative".into());
    }
    // =AMORLINC(0.5, DATE(2024,1,1), DATE(2024,12,31), 300, 1, 0.15) is #NUM! in Excel.
    if salvage > cost {
        return Err("#NUM! AMORLINC: Salvage value cannot be greater than the cost".into());
    }
    if rate <= 0.0 {
        return Err("#NUM! AMORLINC: Rate must be positive".into());
    }
    if period < 0 {
        return Err("#NUM! AMORLINC: Period must be non-negative".into());
    }
    if date_purchased > first_period_end {
        return Err(
            "#NUM! AMORLINC: Purchase date must be before or equal to first period end date".into(),
        );
    }

    // Handle basis (default is 0 for 30/360 basis)
    let basis = basis.unwrap_or(0);
    if !matches!(basis, 0..=4) {
        return Err("#NUM! AMORLINC: Invalid basis. Must be 0, 1, 2, 3, or 4".into());
    }

    // Calculate days in first period
    let days_in_first_period = match basis {
        0 => calculate_360_days(date_purchased, first_period_end),
        1 => (first_period_end - date_purchased).num_days() as i32,
        3 => 365, // Always use 365 days
        4 => 360, // Always use 360 days
        _ => calculate_actual_days(date_purchased, first_period_end),
    };

    // Calculate days in year based on basis
    let days_in_year = match basis {
        0 | 4 => 360,
        1 => {
            if is_leap_year(first_period_end.year()) {
                366
            } else {
                365
            }
        }
        2 => 360,
        3 => 365,
        _ => unreachable!(),
    };

    // Excel: the first period depreciates cost × rate for its fraction of a year, each later
    // one cost × rate, until the last one takes what is left above the salvage.
    // =AMORLINC(2400, DATE(2024,1,1), DATE(2024,12,31), 300, 0, 0.15) is 360 and
    // =AMORLINC(2400, DATE(2024,1,1), DATE(2024,12,31), 300, 1, 0.5) is 2100 − 1200 = 900.
    let one_rate = cost * rate;
    let cost_delta = cost - salvage;
    let first_rate = (days_in_first_period as f64 / days_in_year as f64) * rate * cost;
    let full_periods = ((cost_delta - first_rate) / one_rate).trunc();
    let period = period as f64;

    if period == 0.0 {
        Ok(first_rate.min(cost_delta))
    } else if period <= full_periods {
        Ok(one_rate)
    } else if period == full_periods + 1.0 {
        Ok((cost_delta - one_rate * full_periods - first_rate).max(0.0))
    } else {
        Ok(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn test_amor_linc_first_period() {
        let cost = 2400.0;
        let date_purchased = Utc
            .with_ymd_and_hms(2020, 1, 1, 0, 0, 0)
            .single()
            .expect("valid test date");
        let first_period_end = Utc
            .with_ymd_and_hms(2020, 12, 31, 0, 0, 0)
            .single()
            .expect("valid test date");
        let salvage = 300.0;
        let rate = 0.2;

        // Period 0 (first period)
        let result = codcel_amor_linc(
            cost,
            date_purchased,
            first_period_end,
            salvage,
            0,
            rate,
            Some(0),
        )
        .unwrap();

        // First period depreciation: 2400 * 0.2 * (360/360) = 480
        // (=AMORLINC(2400, DATE(2024,1,1), DATE(2024,12,31), 300, 0, 0.15) is 360 in Excel)
        assert!((result - 480.0).abs() < 0.01);
    }

    #[test]
    fn test_amor_linc_regular_period() {
        let cost = 2400.0;
        let date_purchased = Utc
            .with_ymd_and_hms(2020, 1, 1, 0, 0, 0)
            .single()
            .expect("valid test date");
        let first_period_end = Utc
            .with_ymd_and_hms(2020, 12, 31, 0, 0, 0)
            .single()
            .expect("valid test date");
        let salvage = 300.0;
        let rate = 0.2;

        // Period 1 (second period)
        let result = codcel_amor_linc(
            cost,
            date_purchased,
            first_period_end,
            salvage,
            1,
            rate,
            Some(0),
        )
        .unwrap();

        // Regular period depreciation: 2400 * 0.2 = 480
        assert!((result - 480.0).abs() < 0.01);
    }

    #[test]
    fn test_amor_linc_after_life() {
        let cost = 2400.0;
        let date_purchased = Utc
            .with_ymd_and_hms(2020, 1, 1, 0, 0, 0)
            .single()
            .expect("valid test date");
        let first_period_end = Utc
            .with_ymd_and_hms(2020, 12, 31, 0, 0, 0)
            .single()
            .expect("valid test date");
        let salvage = 300.0;
        let rate = 0.2;

        // Life in years: 1/0.2 = 5
        // Period 6 (after life)
        let result = codcel_amor_linc(
            cost,
            date_purchased,
            first_period_end,
            salvage,
            6,
            rate,
            Some(0),
        )
        .unwrap();

        // No depreciation after end of life
        assert!((result - 0.0).abs() < 0.01);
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
        let err =
            codcel_amor_linc(0.0, d(2024, 1, 1), d(2024, 12, 31), 0.0, 1, 0.15, None).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
        // =AMORLINC(0.5, DATE(2024,1,1), DATE(2024,12,31), 300, 1, 0.15) is #NUM! in Excel
        let err = codcel_amor_linc(0.5, d(2024, 1, 1), d(2024, 12, 31), 300.0, 1, 0.15, None)
            .unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
    }

    #[test]
    fn matches_excel() {
        fn d(y: i32, m: u32, day: u32) -> chrono::DateTime<chrono::Utc> {
            chrono::Utc
                .with_ymd_and_hms(y, m, day, 0, 0, 0)
                .single()
                .expect("valid test date")
        }
        // =AMORLINC(2400, DATE(2024,1,1), DATE(2024,12,31), 300, 0, 0.15) is 360 in Excel
        assert_eq!(
            codcel_amor_linc(2400.0, d(2024, 1, 1), d(2024, 12, 31), 300.0, 0, 0.15, None).unwrap(),
            360.0
        );
        // =AMORLINC(2400, DATE(2024,1,1), DATE(2024,12,31), 300, 1, 0.5) is 900 in Excel
        assert_eq!(
            codcel_amor_linc(2400.0, d(2024, 1, 1), d(2024, 12, 31), 300.0, 1, 0.5, None).unwrap(),
            900.0
        );
        // =AMORLINC(2400, DATE(2024,1,1), DATE(2024,12,31), 300, 1, 0.15) is 360 in Excel
        assert_eq!(
            codcel_amor_linc(2400.0, d(2024, 1, 1), d(2024, 12, 31), 300.0, 1, 0.15, None).unwrap(),
            360.0
        );
        // =AMORLINC(2400, DATE(2008,8,19), DATE(2008,12,31), 300, 0, 0.15, 1) is 131.803278688525
        // and period 6 is 168.196721311475 (the rest), period 7 0 in Excel
        let r = |p| {
            codcel_amor_linc(
                2400.0,
                d(2008, 8, 19),
                d(2008, 12, 31),
                300.0,
                p,
                0.15,
                Some(1),
            )
            .unwrap()
        };
        assert!((r(0) - 131.803278688525).abs() < 1e-9);
        assert!((r(6) - 168.196721311475).abs() < 1e-9);
        assert_eq!(r(7), 0.0);
    }
}
