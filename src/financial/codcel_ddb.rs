// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use std::error::Error;

/// Calculates the depreciation of an asset using the double-declining balance method.
///
/// # Arguments
/// * `cost` - The initial cost of the asset.
/// * `salvage` - The salvage value of the asset at the end of its useful life.
/// * `life` - The useful life of the asset in years.
/// * `period` - The period for which to calculate the depreciation.
/// * `factor` - Optional. The rate at which the balance declines. If omitted, 2 is used (double-declining).
///
/// # Returns
/// The depreciation of the asset for the specified period.
pub fn codcel_ddb(
    cost: f64,
    salvage: f64,
    life: f64,
    period: f64,
    factor: Option<f64>,
) -> Result<f64, Box<dyn Error + Send + Sync>> {
    // Excel rejects a negative cost or salvage, a life or period that is not positive, and a
    // period past the life; a cost of 0, or below the salvage, depreciates by 0.
    let factor = factor.unwrap_or(2.0);
    if cost < 0.0 || salvage < 0.0 || life <= 0.0 || period <= 0.0 || factor <= 0.0 {
        return Err("#NUM! DDB: Invalid input parameters".into());
    }
    if period > life {
        return Err("#NUM! DDB: The period must not be after the end of the life.".into());
    }

    // Excel's closed form: the period's depreciation is the book value before it,
    // cost × (1 − rate)^(period − 1), less the book value after it, but no lower than the
    // salvage and never below 0. A period below 1 is period 1 (=DDB(10000, 1000, 5, 0.5) is
    // 4000) and a fractional one above it is calculated as it is (=DDB(10000, 1000, 5, 1.5) is
    // 3098.38667…). A rate of 1 or more depreciates everything in the first period.
    let period = period.max(1.0);
    let mut rate = factor / life;
    let old_value = if rate >= 1.0 {
        rate = 1.0;
        if period == 1.0 {
            cost
        } else {
            0.0
        }
    } else {
        cost * crate::portable_math::powf(1.0 - rate, period - 1.0)
    };
    let new_value = cost * crate::portable_math::powf(1.0 - rate, period);
    let depreciation = if new_value < salvage {
        old_value - salvage
    } else {
        old_value - new_value
    };
    Ok(depreciation.max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ddb_basic() {
        // Example: $10,000 asset with $1,000 salvage value over 5 years
        let cost = 10000.0;
        let salvage = 1000.0;
        let life = 5.0;

        // First year depreciation (40% of cost)
        let result1 = codcel_ddb(cost, salvage, life, 1.0, None).unwrap();
        assert!((result1 - 4000.0).abs() < 0.01);

        // Second year depreciation (40% of remaining book value)
        let result2 = codcel_ddb(cost, salvage, life, 2.0, None).unwrap();
        assert!((result2 - 2400.0).abs() < 0.01);
    }

    #[test]
    fn test_ddb_custom_factor() {
        // Test with custom factor (1.5 instead of 2)
        let result = codcel_ddb(10000.0, 1000.0, 5.0, 1.0, Some(1.5)).unwrap();
        assert!((result - 3000.0).abs() < 0.01); // 30% of cost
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
        let err = codcel_ddb(1000.0, 100.0, 0.0, 1.0, None).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
        // =DDB(10000, 1000, 0.5, 1) is #NUM! in Excel
        let err = codcel_ddb(10000.0, 1000.0, 0.5, 1.0, None).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
    }

    #[test]
    fn matches_excel_for_edge_inputs() {
        // =DDB(0, 1000, 5, 1) is 0 in Excel
        assert_eq!(codcel_ddb(0.0, 1000.0, 5.0, 1.0, None).unwrap(), 0.0);
        // =DDB(0.5, 1000, 5, 1) is 0 in Excel
        assert_eq!(codcel_ddb(0.5, 1000.0, 5.0, 1.0, None).unwrap(), 0.0);
        // =DDB(10000, 1000, 5, 0.5) is 4000 in Excel
        assert_eq!(codcel_ddb(10000.0, 1000.0, 5.0, 0.5, None).unwrap(), 4000.0);
        // =DDB(10000, 1000, 5, 1.5) is 3098.3867 and =DDB(10000, 1000, 5, 4.5) 669.2515 in Excel
        assert!((codcel_ddb(10000.0, 1000.0, 5.0, 1.5, None).unwrap() - 3098.3867).abs() < 1e-4);
        assert!((codcel_ddb(10000.0, 1000.0, 5.0, 4.5, None).unwrap() - 669.2515).abs() < 1e-4);
        // =DDB(10000, 1000, 4.5, 4.5) is 278.0453 and =DDB(10000, 1000, 1, 1, 3) 9000 in Excel
        assert!((codcel_ddb(10000.0, 1000.0, 4.5, 4.5, None).unwrap() - 278.0453).abs() < 1e-4);
        assert_eq!(
            codcel_ddb(10000.0, 1000.0, 1.0, 1.0, Some(3.0)).unwrap(),
            9000.0
        );
        // a huge period is calculated at once: =DDB(10000, 1000, 1E+300, 1E+300) is 0
        assert_eq!(
            codcel_ddb(10000.0, 1000.0, 1e300, 1e300, None).unwrap(),
            0.0
        );
        // the last period stops at the salvage: =DDB(10000, 1000, 5, 5) is 296 in Excel
        assert!((codcel_ddb(10000.0, 1000.0, 5.0, 5.0, None).unwrap() - 296.0).abs() < 1e-9);
    }
}
