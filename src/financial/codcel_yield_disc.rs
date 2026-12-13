// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::date_and_time::codcel_year_frac::codcel_year_frac;
use chrono::{DateTime, Utc};
use std::error::Error;

/// Calculates the annual yield for a discounted security.
///
/// # Arguments
/// * `settlement` - The settlement date of the security.
/// * `maturity` - The maturity date of the security.
/// * `price` - The price per $100 face value of the security.
/// * `redemption` - The redemption value per $100 face value of the security.
/// * `basis` - The day count basis to use (0-4, optional, defaults to 0).
///
/// # Returns
/// The annual yield of the discounted security.
pub fn codcel_yield_disc(
    settlement: DateTime<Utc>,
    maturity: DateTime<Utc>,
    price: f64,
    redemption: f64,
    basis: Option<i32>,
) -> Result<f64, Box<dyn Error + Send + Sync>> {
    // Validate inputs
    if price <= 0.0 {
        return Err("#NUM! YIELDDISC: Price must be greater than 0.".into());
    }
    if redemption <= 0.0 {
        return Err("#NUM! YIELDDISC: Redemption must be greater than 0.".into());
    }
    if maturity <= settlement {
        return Err("#NUM! YIELDDISC: Maturity must be later than settlement.".into());
    }

    let basis_val = basis.unwrap_or(0);
    if !(0..=4).contains(&basis_val) {
        return Err("#NUM! YIELDDISC: Basis must be between 0 and 4.".into());
    }

    let year_frac = codcel_year_frac(settlement, maturity, Some(basis_val))?;
    if year_frac <= 0.0 {
        return Err("#NUM! YIELDDISC: Invalid date range".into());
    }

    // Calculate the discount yield using Excel's formula:
    // YIELDDISC = ((redemption - price) / price) / YEARFRAC(settlement, maturity, basis)
    let yield_disc = ((redemption - price) / price) / year_frac;

    Ok(yield_disc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn test_yield_disc_basic() {
        let settlement = Utc
            .with_ymd_and_hms(2022, 1, 1, 0, 0, 0)
            .single()
            .expect("valid test date");
        let maturity = Utc
            .with_ymd_and_hms(2023, 1, 1, 0, 0, 0)
            .single()
            .expect("valid test date");
        let result = codcel_yield_disc(settlement, maturity, 95.0, 100.0, Some(0)).unwrap();
        assert!(result > 0.0);
    }

    #[test]
    fn test_yield_disc_error_cases() {
        let settlement = Utc
            .with_ymd_and_hms(2022, 1, 1, 0, 0, 0)
            .single()
            .expect("valid test date");
        let maturity = Utc
            .with_ymd_and_hms(2022, 1, 1, 0, 0, 0)
            .single()
            .expect("valid test date");

        // Maturity date must be after settlement date
        assert!(codcel_yield_disc(settlement, maturity, 95.0, 100.0, Some(0)).is_err());

        // Price must be greater than 0
        let maturity = Utc
            .with_ymd_and_hms(2023, 1, 1, 0, 0, 0)
            .single()
            .expect("valid test date");
        assert!(codcel_yield_disc(settlement, maturity, 0.0, 100.0, Some(0)).is_err());

        // Redemption must be greater than 0
        assert!(codcel_yield_disc(settlement, maturity, 95.0, 0.0, Some(0)).is_err());

        // Basis must be between 0 and 4
        assert!(codcel_yield_disc(settlement, maturity, 95.0, 100.0, Some(5)).is_err());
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
        let err = codcel_yield_disc(d(2024, 1, 1), d(2025, 1, 1), 0.0, 100.0, None).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
    }
}
