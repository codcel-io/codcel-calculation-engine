// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use std::error::Error;

/// Calculates the depreciation of an asset using the declining balance method.
///
/// # Arguments
/// * `cost` - The initial cost of the asset.
/// * `salvage` - The salvage value of the asset at the end of its useful life.
/// * `life` - The useful life of the asset in years.
/// * `period` - The period for which to calculate the depreciation.
/// * `month` - Optional. The number of months in the first year. If omitted, 12 is used.
///
/// # Returns
/// The depreciation of the asset for the specified period.
pub fn codcel_db(
    cost: f64,
    salvage: f64,
    life: f64,
    period: i32,
    month: Option<i32>,
) -> Result<f64, Box<dyn Error + Send + Sync>> {
    let m = month.unwrap_or(12);

    if cost < 0.0 || salvage < 0.0 || life <= 0.0 || period < 1 {
        return Err("#NUM! DB: Invalid input parameters".into());
    }
    if !(1..=12).contains(&m) {
        return Err("#NUM! DB: Month must be between 1 and 12".into());
    }

    let max_period = if m < 12 { life as i32 + 1 } else { life as i32 };
    if period > max_period {
        return Err("#NUM! DB: Invalid input parameters".into());
    }

    // Excel: an asset that cost nothing depreciates by nothing (=DB(0, 1000, 5, 1) is 0).
    if cost == 0.0 {
        return Ok(0.0);
    }

    let rate =
        ((1.0 - crate::portable_math::powf(salvage / cost, 1.0 / life)) * 1000.0).round() / 1000.0;

    let mut book_value = cost;
    for p in 1..=period {
        let dep = if p == 1 {
            cost * rate * m as f64 / 12.0
        } else if p <= life as i32 {
            book_value * rate
        } else {
            book_value * rate * (12 - m) as f64 / 12.0
        };

        if p == period {
            return Ok(dep);
        }
        book_value -= dep;
    }

    Ok(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let err = codcel_db(1000.0, 100.0, 5.0, 1, Some(13)).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
    }

    #[test]
    fn excel_depreciates_a_cost_of_zero_or_below_the_salvage() {
        // =DB(0, 1000, 5, 1) is 0 in Excel
        assert_eq!(codcel_db(0.0, 1000.0, 5.0, 1, None).unwrap(), 0.0);
        // =DB(0.5, 1000, 5, 1) is -1.7865 in Excel
        assert!((codcel_db(0.5, 1000.0, 5.0, 1, None).unwrap() - -1.7865).abs() < 1e-12);
    }

    #[test]
    fn a_fractional_period_is_truncated_to_at_least_1() {
        use crate::value::Value;
        use crate::value_format::ValueFormat;
        let vf = ValueFormat::default();
        // =DB(10000, 1000, 5, 0.5) is 3690 in Excel
        let v = crate::financial_base::db(
            Value::F64(10000.0),
            Value::F64(1000.0),
            Value::F64(5.0),
            Value::F64(0.5),
            Value::None,
            &vf,
        )
        .unwrap();
        assert_eq!(v.f64(&vf).unwrap(), 3690.0);
        // =DB(10000, 1000, 5, 2.5) is 2328.39 in Excel
        let v = crate::financial_base::db(
            Value::F64(10000.0),
            Value::F64(1000.0),
            Value::F64(5.0),
            Value::F64(2.5),
            Value::None,
            &vf,
        )
        .unwrap();
        assert!((v.f64(&vf).unwrap() - 2328.39).abs() < 1e-9);
    }
}
