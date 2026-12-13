// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use std::error::Error;

/// Calculate the straight-line depreciation of an asset for a single period.
///
/// # Arguments
/// * `cost` - The initial cost of the asset.
/// * `salvage` - The salvage value at the end of the depreciation.
/// * `life` - The number of periods over which the asset is depreciated.
///
/// # Returns
/// The depreciation allowance for a single period.
pub fn codcel_sln(cost: f64, salvage: f64, life: f64) -> Result<f64, Box<dyn Error + Send + Sync>> {
    // Excel only rejects a life of 0 (#DIV/0!): a negative or fractional life, a negative
    // cost or salvage, and a salvage above the cost are all calculated.
    if life == 0.0 {
        return Err("#DIV/0! SLN: The useful life (life) must not be zero.".into());
    }

    // Straight-line depreciation formula: SLN = (cost - salvage) / life
    let sln = (cost - salvage) / life;

    Ok(sln)
}

/// Vector version of codcel_sln for compatibility with array inputs.
///
/// # Arguments
/// * `inputs` - A vector containing [cost, salvage, life].
///
/// # Returns
/// The depreciation allowance for a single period.
pub fn codcel_sln_vec(inputs: Vec<f64>) -> Result<f64, Box<dyn Error + Send + Sync>> {
    if inputs.len() != 3 {
        return Err("SLN: Must have 3 parameters".into());
    }

    codcel_sln(inputs[0], inputs[1], inputs[2])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sln_basic() {
        // Test with cost = 10000, salvage = 1000, life = 10
        // This should give a depreciation of 900 per period
        let result = codcel_sln(10000.0, 1000.0, 10.0).unwrap();
        assert_eq!(result, 900.0);
    }

    #[test]
    fn test_sln_vec() {
        // Test vector version
        let result = codcel_sln_vec(vec![10000.0, 1000.0, 10.0]).unwrap();
        assert_eq!(result, 900.0);
    }

    #[test]
    fn excel_calculates_negative_and_out_of_order_inputs() {
        // =SLN(-1, 1000, 5) is -200.2 in Excel
        assert_eq!(codcel_sln(-1.0, 1000.0, 5.0).unwrap(), -200.2);
        // =SLN(0, 1000, 5) is -200 in Excel
        assert_eq!(codcel_sln(0.0, 1000.0, 5.0).unwrap(), -200.0);
        // =SLN(10000, -1, 5) is 2000.2 in Excel
        assert_eq!(codcel_sln(10000.0, -1.0, 5.0).unwrap(), 2000.2);
        // =SLN(10000, 1000, -1) is -9000 in Excel
        assert_eq!(codcel_sln(10000.0, 1000.0, -1.0).unwrap(), -9000.0);
    }

    #[test]
    fn test_sln_error_cases() {
        // Test vector with wrong number of parameters
        let result = codcel_sln_vec(vec![10000.0, 1000.0]);
        assert!(result.is_err());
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
        let err = codcel_sln(100.0, 10.0, 0.0).unwrap_err();
        assert_eq!(
            ExcelError::from_err(err.as_ref()),
            ExcelError::Div0,
            "{err}"
        );
    }
}
