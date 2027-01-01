// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::date_time_base::calculate_30e_360_days;
use crate::financial::helpers::{coupon_days_30_360, coupon_period};
use chrono::{DateTime, Utc};
use std::error::Error;

/// Calculates the number of days from the settlement date to the next coupon date.
///
/// # Arguments
/// * `settlement` - The settlement date.
/// * `maturity` - The maturity date of the bond.
/// * `frequency` - The number of coupon payments per year (1 for annual, 2 for semi-annual, 4 for quarterly).
/// * `basis` - The basis for day count calculation (0 = 30/360, 1 = actual/actual, 2 = actual/360, 3 = actual/365, 4 = 30E/360).
///
/// # Returns
/// The number of days from the settlement date to the next coupon date.
pub fn codcel_coup_days_nc(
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
        return Err("#NUM! COUPDAYSNC: Settlement date must be before maturity date".into());
    }

    if ![1, 2, 4].contains(&frequency) {
        return Err(
            "#NUM! COUPDAYSNC: Frequency must be 1 (annual), 2 (semi-annual), or 4 (quarterly)"
                .into(),
        );
    }

    let basis = basis.unwrap_or(0);
    if !(0..=4).contains(&basis) {
        return Err("#NUM! COUPDAYSNC: Basis must be between 0 and 4".into());
    }

    let period = coupon_period(settlement_date, maturity_date, frequency)?;

    match basis {
        0 => {
            // The days of the coupon period without those before the settlement: Excel does not count
            // the days between the two dates themselves.
            let of_period = coupon_days_30_360(period.previous, period.next, true);
            let before = coupon_days_30_360(period.previous, settlement_date, false);
            Ok(f64::from(of_period - before))
        }
        1..=3 => {
            // Actual days
            Ok((period.next - settlement_date).num_days() as f64)
        }
        4 => {
            // European 30/360: the days themselves, with the end of February as day 28 or 29
            Ok(f64::from(calculate_30e_360_days(
                settlement_date,
                period.next,
            )))
        }
        _ => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn test_coup_days_nc_basic() {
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
        let result = codcel_coup_days_nc(settlement, maturity, frequency, Some(0)).unwrap();

        // Next coupon date would be 2021-05-15
        // Days between 2021-02-15 and 2021-05-15 using 30/360 = 90 days
        assert_eq!(result, 90.0);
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
        let err = codcel_coup_days_nc(d(2024, 1, 1), d(2030, 1, 1), 3, None).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
    }
}
