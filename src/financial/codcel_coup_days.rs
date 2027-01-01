// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::date_and_time::add_months::{end_of_month, is_end_of_month};
use chrono::{DateTime, Months, NaiveDate, Utc};
use std::error::Error;

/// Calculates the number of days in a coupon period.
///
/// # Arguments
/// * `settlement` - The settlement date.
/// * `maturity` - The maturity date of the bond.
/// * `frequency` - The number of coupon payments per year (1 for annual, 2 for semi-annual, 4 for quarterly).
/// * `basis` - The basis for day count calculation (0 = 30/360, 1 = actual/actual, 2 = actual/360, 3 = actual/365, 4 = 30E/360).
///
/// # Returns
/// The number of days in a coupon period.
pub fn codcel_coup_days(
    settlement: DateTime<Utc>,
    maturity: DateTime<Utc>,
    frequency: i32,
    basis: Option<i32>,
) -> Result<f64, Box<dyn Error + Send + Sync>> {
    // Convert UTC DateTime to NaiveDate for calculations
    let settlement_date = settlement.date_naive();
    let maturity_date = maturity.date_naive();

    // Validate inputs
    if settlement_date >= maturity_date {
        return Err("#NUM! COUPDAYS: Settlement date must be before maturity date".into());
    }

    if ![1, 2, 4].contains(&frequency) {
        return Err(
            "#NUM! COUPDAYS: Frequency must be 1 (annual), 2 (semi-annual), or 4 (quarterly)"
                .into(),
        );
    }

    let basis = basis.unwrap_or(0);
    if !(0..=4).contains(&basis) {
        return Err("#NUM! COUPDAYS: Basis must be between 0 and 4".into());
    }

    match basis {
        0 => Ok(360.0 / frequency as f64), // 30/360 basis
        1 => {
            // Actual/Actual basis - use actual days between coupon dates
            days_of_period(settlement_date, maturity_date, frequency)
        }
        2 => Ok(360.0 / frequency as f64), // Actual/360 basis
        3 => Ok(365.0 / frequency as f64), // Actual/365 basis
        4 => Ok(360.0 / frequency as f64), // European 30/360 basis
        _ => unreachable!(),
    }
}

/// The days of the coupon period that the settlement is in, as Excel counts them for actual/actual.
///
/// The coupon date after the settlement is found by going back from the maturity, each date from the one after it:
/// after a February, a coupon on the 30th stays on the 28th. The one before it is then counted back from that date,
/// where the last day of a month goes to the last day of a month.
fn days_of_period(
    settlement: NaiveDate,
    maturity: NaiveDate,
    frequency: i32,
) -> Result<f64, Box<dyn Error + Send + Sync>> {
    let period = Months::new(12 / frequency as u32);
    let out_of_range = "#NUM! COUPDAYS: The date is out of range";
    let mut next = maturity;
    loop {
        let previous = next.checked_sub_months(period).ok_or(out_of_range)?;
        if previous <= settlement {
            break;
        }
        next = previous;
    }
    loop {
        let previous = next.checked_sub_months(period).ok_or(out_of_range)?;
        let previous = if is_end_of_month(next) {
            end_of_month(previous)
        } else {
            previous
        };
        if previous <= settlement {
            return Ok((next - previous).num_days() as f64);
        }
        next = previous;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn test_coup_days_basic() {
        let settlement = Utc
            .with_ymd_and_hms(2021, 2, 15, 0, 0, 0)
            .single()
            .expect("valid test date");
        let maturity = Utc
            .with_ymd_and_hms(2023, 5, 15, 0, 0, 0)
            .single()
            .expect("valid test date");
        let frequency = 2; // Semi-annual

        // With basis 0 (30/360)
        let result = codcel_coup_days(settlement, maturity, frequency, Some(0)).unwrap();

        // 30/360 basis with semi-annual frequency: 360/2 = 180 days
        assert_eq!(result, 180.0);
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
        let err = codcel_coup_days(d(2024, 1, 1), d(2030, 1, 1), 3, None).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
    }
}
