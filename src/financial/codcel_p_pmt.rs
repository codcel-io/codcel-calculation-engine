// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::financial::codcel_i_pmt::validate_period;
use crate::financial::helpers::principal;
use std::error::Error;

/// Calculate the principal payment for a given period of an annuity.
///
/// # Arguments
/// - `rate`: The interest rate per period.
/// - `per`: The period for which to calculate the principal payment (at least 1, below nper + 1).
/// - `nper`: The total number of payment periods.
/// - `pv`: The present value (the amount of money today).
/// - `fv`: The future value (optional, default is 0.0, final balance after last payment).
/// - `type_`: Payment type (0 = end of period, 1 = beginning of period, default is 0).
///
/// # Returns
/// - Returns the principal payment for the specified period as `f64` or an error if invalid arguments are provided.
pub fn codcel_p_pmt(
    rate: f64,
    per: f64,
    nper: f64,
    pv: f64,
    fv: Option<f64>,
    type_: Option<i32>,
) -> Result<f64, Box<dyn Error + Send + Sync>> {
    validate_period("PPMT", rate, per, nper, type_)?;
    Ok(principal(
        rate,
        per,
        nper,
        pv,
        fv.unwrap_or(0.0),
        type_ == Some(1),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_p_pmt_basic() {
        // Test with rate = 0.01, per = 1, nper = 12, pv = 1000
        let result = codcel_p_pmt(0.01, 1.0, 12.0, 1000.0, None, None).unwrap();

        // First payment should have less principal than later payments
        assert!(result < 0.0); // Principal payment should be negative

        // Test with different period
        let result1 = codcel_p_pmt(0.01, 1.0, 12.0, 1000.0, None, None).unwrap();
        let result12 = codcel_p_pmt(0.01, 12.0, 12.0, 1000.0, None, None).unwrap();

        // Last payment should have more principal than first payment
        assert!(result12.abs() > result1.abs());
    }

    #[test]
    fn matches_excel() {
        use crate::excel_error::ExcelError;
        // =PPMT(-1, 1, 360, 200000) is #NUM! in Excel
        let err = codcel_p_pmt(-1.0, 1.0, 360.0, 200000.0, None, None).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
        // =PPMT(0.004, 1, 0.5, 200000) is -400399.6007980057 in Excel
        let got = codcel_p_pmt(0.004, 1.0, 0.5, 200000.0, None, None).unwrap();
        assert!(
            (got - -400399.6007980057).abs() <= 1e-14 * 400399.6,
            "{got}"
        );
        // =PPMT(0.5, 1, 360, 200000) is -4.047126133948645E-59 in Excel
        let got = codcel_p_pmt(0.5, 1.0, 360.0, 200000.0, None, None).unwrap();
        assert!(
            (got - -4.047126133948645e-59).abs() <= 1e-14 * 4.05e-59,
            "{got}"
        );
    }

    #[test]
    fn test_p_pmt_with_options() {
        // Test with future value
        let result = codcel_p_pmt(0.01, 1.0, 12.0, 1000.0, Some(500.0), None).unwrap();
        assert!(result < 0.0);

        // Test with beginning of period payment
        let result = codcel_p_pmt(0.01, 1.0, 12.0, 1000.0, None, Some(1)).unwrap();
        assert!(result < 0.0);
    }
}
