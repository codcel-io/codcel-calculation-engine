// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::financial::helpers::interest;
use std::error::Error;

/// Calculates the interest payment for a given period of an investment based on periodic, constant payments and a constant interest rate.
///
/// # Arguments
/// * `rate` - The interest rate per period.
/// * `per` - The period for which to calculate the interest: at least 1 and below nper + 1
///   (Excel calculates fractions of periods, =IPMT(0.004, 1, 0.5, 200000) is -800).
/// * `nper` - The total number of payment periods.
/// * `pv` - The present value of the investment.
/// * `fv` - The future value of the investment (optional, defaults to 0).
/// * `type_` - When payments are due (0 = end of period, 1 = beginning of period, optional, defaults to 0).
///
/// # Returns
/// The interest payment for the specified period.
pub fn codcel_i_pmt(
    rate: f64,
    per: f64,
    nper: f64,
    pv: f64,
    fv: Option<f64>,
    type_: Option<i32>,
) -> Result<f64, Box<dyn Error + Send + Sync>> {
    validate_period("IPMT", rate, per, nper, type_)?;
    Ok(interest(
        rate,
        per,
        nper,
        pv,
        fv.unwrap_or(0.0),
        type_ == Some(1),
    ))
}

/// Excel's checks for IPMT and PPMT: a rate above -1 (=IPMT(-1, 1, 360, 200000) is #NUM!), a
/// positive number of periods, and a period of at least 1 and below nper + 1.
pub(crate) fn validate_period(
    function: &str,
    rate: f64,
    per: f64,
    nper: f64,
    type_: Option<i32>,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    if rate <= -1.0 {
        return Err(format!("#NUM! {function}: Rate must be greater than -1").into());
    }
    if nper <= 0.0 {
        return Err(format!("#NUM! {function}: Number of periods must be positive").into());
    }
    if per < 1.0 || per >= nper + 1.0 {
        return Err(format!(
            "#NUM! {function}: Period must be between 1 and total number of periods"
        )
        .into());
    }
    if !matches!(type_.unwrap_or(0), 0 | 1) {
        return Err(format!("{function}: Type must be 0 or 1").into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_i_pmt_basic() {
        // Test with end-of-period payments (type = 0)
        let result = codcel_i_pmt(0.1, 2.0, 3.0, 1000.0, None, Some(0)).unwrap();
        assert!(result < 0.0); // Interest payment should be negative

        // Test with beginning-of-period payments (type = 1)
        let result = codcel_i_pmt(0.1, 2.0, 3.0, 1000.0, None, Some(1)).unwrap();
        assert!(result < 0.0); // Interest payment should be negative
    }

    #[test]
    fn test_i_pmt_first_period() {
        // For first period with type = 1, interest should be 0
        let result = codcel_i_pmt(0.1, 1.0, 3.0, 1000.0, None, Some(1)).unwrap();
        assert_eq!(result, 0.0);

        // For first period with type = 0, interest should be rate * -pv
        let result = codcel_i_pmt(0.1, 1.0, 3.0, 1000.0, None, Some(0)).unwrap();
        assert_eq!(result, 0.1 * -1000.0);
    }

    #[test]
    fn test_i_pmt_error_cases() {
        // Rate must be greater than -1
        assert!(codcel_i_pmt(-1.0, 1.0, 3.0, 1000.0, None, None).is_err());

        // Period must be between 1 and nper
        assert!(codcel_i_pmt(0.1, 0.0, 3.0, 1000.0, None, None).is_err());
        assert!(codcel_i_pmt(0.1, 4.0, 3.0, 1000.0, None, None).is_err());

        // Number of periods must be positive
        assert!(codcel_i_pmt(0.1, 1.0, 0.0, 1000.0, None, None).is_err());

        // Type must be 0 or 1
        assert!(codcel_i_pmt(0.1, 1.0, 3.0, 1000.0, None, Some(2)).is_err());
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
        let err = codcel_i_pmt(0.1, 11.0, 10.0, 1000.0, None, None).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
        // =IPMT(-1, 1, 360, 200000) is #NUM! in Excel
        let err = codcel_i_pmt(-1.0, 1.0, 360.0, 200000.0, None, None).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
        // =IPMT(0.004, 1, 0.5, 200000) is -800 in Excel
        assert_eq!(
            codcel_i_pmt(0.004, 1.0, 0.5, 200000.0, None, None).unwrap(),
            -800.0
        );
    }
}
