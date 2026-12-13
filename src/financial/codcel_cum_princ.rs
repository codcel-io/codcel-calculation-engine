// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::compensated_sum::CompensatedSum;
use crate::financial::helpers::principal;
use std::error::Error;

/// Calculates the cumulative principal paid between start_period and end_period.
///
/// # Arguments
/// * `rate` - The interest rate per period.
/// * `nper` - The total number of payment periods.
/// * `pv` - The present value.
/// * `start_period` - The first period to include in the calculation.
/// * `end_period` - The last period to include in the calculation.
/// * `payment_type` - When payments are due (0 = end of period, 1 = beginning of period).
///
/// # Returns
/// The cumulative principal paid between start_period and end_period.
pub fn codcel_cum_princ(
    rate: f64,
    nper: i32,
    pv: f64,
    start_period: i32,
    end_period: i32,
    payment_type: i32,
) -> Result<f64, Box<dyn Error + Send + Sync>> {
    // Validate input parameters
    if rate <= 0.0 {
        return Err("#NUM! CUMPRINC: Rate must be greater than 0".into());
    }
    if nper <= 0 {
        return Err("#NUM! CUMPRINC: Number of periods must be greater than 0".into());
    }
    if pv <= 0.0 {
        return Err("#NUM! CUMPRINC: Present value must be greater than 0".into());
    }
    if start_period < 1 || start_period > end_period {
        return Err(
            "#NUM! CUMPRINC: Start period must be greater than 0 and less than or equal to end period"
                .into(),
        );
    }
    if end_period > nper {
        return Err(
            "#NUM! CUMPRINC: End period cannot be greater than total number of periods".into(),
        );
    }
    if payment_type != 0 && payment_type != 1 {
        return Err(
            "#NUM! CUMPRINC: Payment type must be 0 (end of period) or 1 (beginning of period)"
                .into(),
        );
    }

    let mut total_principal = CompensatedSum::new();
    for period in start_period..=end_period {
        total_principal.add(principal(
            rate,
            period as f64,
            nper as f64,
            pv,
            0.0,
            payment_type == 1,
        ));
    }

    Ok(total_principal.total())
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
        let err = codcel_cum_princ(0.0, 10, 1000.0, 1, 2, 0).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
        // =CUMPRINC(0.004, 360, 200000, 1, 12, 0.5) is #NUM! in Excel
        use crate::value::Value;
        let vf = crate::value_format::ValueFormat::default();
        let err = crate::financial_base::cum_princ(
            Value::F64(0.004),
            Value::F64(360.0),
            Value::F64(200000.0),
            Value::F64(1.0),
            Value::F64(12.0),
            Value::F64(0.5),
            &vf,
        )
        .unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
    }

    #[test]
    fn matches_excel() {
        // =CUMPRINC(0.004, 360, 200000, 1, 12, 0) is -3058.677404964691 in Excel
        let got = codcel_cum_princ(0.004, 360, 200000.0, 1, 12, 0).unwrap();
        assert!((got - -3058.677404964691).abs() <= 1e-14 * 3058.7, "{got}");
        // =CUMPRINC(0.5, 360, 200000, 1, 12, 0) is -1.0421053374546434E-56 in Excel
        let got = codcel_cum_princ(0.5, 360, 200000.0, 1, 12, 0).unwrap();
        assert!(
            (got - -1.0421053374546434e-56).abs() <= 1e-14 * 1.0421e-56,
            "{got}"
        );
    }
}
