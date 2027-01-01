// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::compensated_sum::CompensatedSum;
use std::error::Error;

/// Calculates the variable declining balance depreciation for an asset.
///
/// # Arguments
/// * `cost` - The initial cost of the asset.
/// * `salvage` - The salvage value of the asset at the end of its useful life.
/// * `life` - The useful life of the asset.
/// * `start_period` - The starting period for which to calculate depreciation.
/// * `end_period` - The ending period for which to calculate depreciation.
/// * `factor` - The rate at which the balance declines (optional, defaults to 2.0).
/// * `no_switch` - Whether to switch to straight-line depreciation when it becomes greater than declining balance (optional, defaults to false).
///
/// # Returns
/// The depreciation of the asset for the specified period.
pub fn codcel_vdb(
    cost: f64,
    salvage: f64,
    life: f64,
    start_period: f64,
    end_period: f64,
    factor: Option<f64>,
    no_switch: Option<bool>,
) -> Result<f64, Box<dyn Error + Send + Sync>> {
    let factor = factor.unwrap_or(2.0);
    let no_switch = no_switch.unwrap_or(false);

    // Validate inputs (in Excel's order: =VDB(10000, 1000, 0, 0, 1) is #NUM!, =VDB(0, 0, 0, 0, 0)
    // #DIV/0!). Excel calculates a cost below the salvage (=VDB(0, 1000, 5, 0, 1) is -1000).
    if end_period > life {
        return Err("#NUM! VDB: End period must not be after the end of the life.".into());
    }
    if life == 0.0 {
        return Err("#DIV/0! VDB: The useful life (life) is zero.".into());
    }
    if life < 0.0 {
        return Err("#NUM! VDB: The useful life (life) must be greater than zero.".into());
    }
    if cost < 0.0 || salvage < 0.0 {
        return Err("#NUM! VDB: Both cost and salvage must be non-negative.".into());
    }
    if start_period < 0.0 || end_period < start_period {
        return Err("#NUM! VDB: Start period must be non-negative, and end period must not be before start period.".into());
    }
    if factor < 0.0 {
        return Err("#NUM! VDB: Factor must not be negative.".into());
    }

    // Excel walks the life in whole periods. The book value at a fractional start period is the
    // value at the whole period before it less that fraction of the period's declining balance
    // depreciation; from the start period the walk goes on in whole periods counted from it
    // (the last one possibly a fraction), each depreciating its fraction of a whole period's
    // depreciation. =VDB(10000, 1000, 5, 0.5, 1) is (10000 − 0.5 × 4000) × 0.4 × 0.5 = 1600 and
    // =VDB(10000, 1000, 5, 1.5, 2.5) is (6000 − 0.5 × 2400) × 0.4 = 1920 in Excel.
    let rate = factor / life;
    let mut book = cost;
    let mut switched_rate: Option<f64> = None;

    // One step of `length` periods from time `t`: its depreciation.
    let step = |book: f64, t: f64, length: f64, switched_rate: &mut Option<f64>| -> f64 {
        if let Some(sl) = *switched_rate {
            return sl * length;
        }
        let declining = book * rate;
        if !no_switch {
            // Straight-line once it depreciates more than the declining balance would.
            let remaining_life = life - t;
            if remaining_life > 0.0 {
                let sl = (book - salvage) / remaining_life;
                if sl > declining {
                    *switched_rate = Some(sl);
                    return sl * length;
                }
            }
        }
        // The declining balance stops at the salvage.
        declining.min(book - salvage) * length
    };

    // The book value at the start period.
    let whole_start = start_period.floor();
    let mut t = 0.0_f64;
    while t < whole_start {
        book -= step(book, t, 1.0, &mut switched_rate);
        t += 1.0;
        if switched_rate.is_some() {
            // Straight-line from here on: the rest of the way to the start in one go.
            book -= step(book, t, whole_start - t, &mut switched_rate);
            t = whole_start;
        }
    }
    if start_period > whole_start {
        book -= (start_period - whole_start) * book * rate;
        switched_rate = None;
    }

    // The depreciation from the start period to the end period.
    let mut depreciation = CompensatedSum::new();
    let mut t = start_period;
    while t < end_period {
        let length = (end_period - t).min(1.0);
        if let Some(sl) = switched_rate {
            depreciation.add(sl * (end_period - t));
            break;
        }
        let amount = step(book, t, length, &mut switched_rate);
        depreciation.add(amount);
        book -= amount;
        t += length;
    }

    Ok(depreciation.total())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vdb_basic() {
        // Test with basic parameters
        let result = codcel_vdb(10000.0, 1000.0, 10.0, 0.0, 1.0, None, None).unwrap();
        assert!(result > 0.0);

        // Test with different factor
        let result = codcel_vdb(10000.0, 1000.0, 10.0, 0.0, 1.0, Some(1.5), None).unwrap();
        assert!(result > 0.0);

        // Test with no_switch = true
        let result = codcel_vdb(10000.0, 1000.0, 10.0, 0.0, 1.0, None, Some(true)).unwrap();
        assert!(result > 0.0);
    }

    #[test]
    fn test_vdb_error_cases() {
        // Life must be greater than zero
        assert!(codcel_vdb(10000.0, 1000.0, 0.0, 0.0, 1.0, None, None).is_err());

        // Cost and salvage must be non-negative
        assert!(codcel_vdb(-10000.0, 1000.0, 10.0, 0.0, 1.0, None, None).is_err());
        assert!(codcel_vdb(10000.0, -1000.0, 10.0, 0.0, 1.0, None, None).is_err());

        // Start period must be non-negative, and end period must be greater than start period
        assert!(codcel_vdb(10000.0, 1000.0, 10.0, -1.0, 1.0, None, None).is_err());
        assert!(codcel_vdb(10000.0, 1000.0, 10.0, 2.0, 1.0, None, None).is_err());

        // Factor must not be negative. One of 0 leaves straight-line depreciation.
        assert!(codcel_vdb(10000.0, 1000.0, 10.0, 0.0, 1.0, Some(-1.0), None).is_err());
        // =VDB(1000,100,5,0,1,0) and =VDB(1000,100,5,1,3,0)
        assert_eq!(
            codcel_vdb(1000.0, 100.0, 5.0, 0.0, 1.0, Some(0.0), None).unwrap(),
            180.0
        );
        assert_eq!(
            codcel_vdb(1000.0, 100.0, 5.0, 1.0, 3.0, Some(0.0), None).unwrap(),
            360.0
        );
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
        let err = codcel_vdb(1000.0, 100.0, -1.0, 0.0, 1.0, None, None).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
        // =VDB(0, 0, 0, 0, 0) is #DIV/0! in Excel.
        let err = codcel_vdb(0.0, 0.0, 0.0, 0.0, 0.0, None, None).unwrap_err();
        assert_eq!(
            ExcelError::from_err(err.as_ref()),
            ExcelError::Div0,
            "{err}"
        );
        // =VDB(10000, 1000, 0, 0, 1) is #NUM! in Excel.
        let err = codcel_vdb(10000.0, 1000.0, 0.0, 0.0, 1.0, None, None).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
    }

    #[test]
    fn matches_excel_for_edge_inputs() {
        // =VDB(0, 1000, 5, 0, 1) is -1000 in Excel
        assert_eq!(
            codcel_vdb(0.0, 1000.0, 5.0, 0.0, 1.0, None, None).unwrap(),
            -1000.0
        );
        // =VDB(0.5, 1000, 5, 0, 1) is -999.5 in Excel
        assert_eq!(
            codcel_vdb(0.5, 1000.0, 5.0, 0.0, 1.0, None, None).unwrap(),
            -999.5
        );
        // =VDB(10000, 1000, 5, 0, 0) is 0 in Excel
        assert_eq!(
            codcel_vdb(10000.0, 1000.0, 5.0, 0.0, 0.0, None, None).unwrap(),
            0.0
        );
        // =VDB(10000, 1000, 5, 0.5, 1) is 1600 in Excel
        assert!(
            (codcel_vdb(10000.0, 1000.0, 5.0, 0.5, 1.0, None, None).unwrap() - 1600.0).abs() < 1e-9
        );
        // =VDB(10000, 1000, 5, 0, 0.5) is 2000 in Excel
        assert!(
            (codcel_vdb(10000.0, 1000.0, 5.0, 0.0, 0.5, None, None).unwrap() - 2000.0).abs() < 1e-9
        );
        // =VDB(2400, 300, 10, 0, 0.875, 1.5) is 315 in Excel
        assert!(
            (codcel_vdb(2400.0, 300.0, 10.0, 0.0, 0.875, Some(1.5), None).unwrap() - 315.0).abs()
                < 1e-9
        );
        // =VDB(2400, 300, 120, 6, 18) is 396.306053264751 in Excel
        assert!(
            (codcel_vdb(2400.0, 300.0, 120.0, 6.0, 18.0, None, None).unwrap() - 396.306053264751)
                .abs()
                < 1e-9
        );
    }
}
#[cfg(test)]
mod fractional_periods {
    use super::*;

    #[test]
    fn fractional_periods_match_excel() {
        // (cost, salvage, life, start, end, factor, no_switch, Excel's VDB)
        type Case = (f64, f64, f64, f64, f64, Option<f64>, Option<bool>, f64);
        let cases: &[Case] = &[
            (10000.0, 1000.0, 5.0, 1.5, 2.5, None, None, 1920.0),
            (10000.0, 1000.0, 5.0, 0.0, 4.5, None, None, 8852.0),
            (10000.0, 1000.0, 5.0, 3.5, 5.0, None, None, 709.6),
            (10000.0, 1000.0, 5.5, 0.0, 5.5, None, None, 8978.2088),
            (2400.0, 300.0, 10.0, 0.3, 7.7, None, None, 1820.7319),
            (
                10000.0,
                1000.0,
                5.0,
                0.5,
                2.5,
                Some(2.0),
                Some(true),
                5120.0,
            ),
            (10000.0, 1000.0, 5.0, 4.2, 4.7, None, None, 96.16),
            (10000.0, 1000.0, 5.0, 3.2, 4.7, None, None, 891.04),
            (10000.0, 1000.0, 5.0, 1.2, 2.7, None, None, 2870.4),
            (10000.0, 1000.0, 5.0, 2.0, 4.0, None, None, 2304.0),
            (10000.0, 1000.0, 5.5, 4.0, 5.5, None, None, 618.1241),
            (0.0, 1000.0, 5.0, 0.0, 3.0, None, None, -1000.0),
            (0.0, 1000.0, 5.0, 1.0, 3.0, None, None, 0.0),
            (10000.0, 1000.0, 5.0, 0.0, 5.0, Some(1.2), None, 9000.0),
            (10000.0, 1000.0, 5.0, 2.2, 5.0, Some(1.2), None, 4498.752),
        ];
        for c in cases {
            let got = codcel_vdb(c.0, c.1, c.2, c.3, c.4, c.5, c.6).unwrap();
            // Excel's values as shown, to 4 decimals.
            assert!(
                (got - c.7).abs() < 1e-4,
                "VDB{:?} is {got}, Excel {}",
                c,
                c.7
            );
        }
    }
}
