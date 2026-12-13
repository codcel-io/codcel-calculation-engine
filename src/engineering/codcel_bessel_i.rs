// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::compensated_sum::CompensatedSum;
use crate::engineering::factorial::factorial;
use std::error::Error;

/// Excel-compatible `BESSELI` that returns the modified Bessel function of the first kind I_n(x).
/// - `x`: the value at which to evaluate the function.
/// - `n`: the order of the Bessel function (must be non-negative; a negative order is #NUM! as in Excel).
///   Returns I_n(x), or an error when input is NaN or computation overflows.
pub fn codcel_bessel_i(x: f64, n: i32) -> Result<f64, Box<dyn Error + Send + Sync>> {
    // Handle invalid input
    if x.is_nan() {
        return Err("Input x is NaN".into());
    }
    // Excel: a negative order is #NUM! (it does not use the I_{-n}/J_{-n} symmetry).
    if n < 0 {
        return Err("#NUM! BESSELI: n must be non-negative".into());
    }

    // Special case for x = 0
    if x == 0.0 {
        return if n == 0 { Ok(1.0) } else { Ok(0.0) };
    }

    let n_abs = n;

    // Initialize variables for series calculation
    let mut sum = CompensatedSum::new();
    let mut term: f64 = 1.0;
    let mut k: u32 = 0;
    let mut factorial_k: f64 = 1.0;
    let mut factorial_n_plus_k: f64 = factorial(n_abs as u64)?;
    let x_half: f64 = x / 2.0;
    let x_half_pow_n: f64 = x_half.powi(n_abs);

    // Calculate using series expansion
    // I_n(x) = (x/2)^n * sum_{k=0}^∞ (x^2/4)^k / (k! * (n+k)!)
    while k < 50 && term.abs() > 1e-15 {
        if k > 0 {
            factorial_k *= k as f64;
            factorial_n_plus_k *= (n_abs as u64 + k as u64) as f64;
        }

        term = x_half_pow_n * (x_half * x_half).powi(k as i32) / (factorial_k * factorial_n_plus_k);

        sum.add(term);
        k += 1;

        // Check for overflow
        if sum.total().is_infinite() {
            return Err("#NUM! BESSELI: Computation overflow".into());
        }
    }

    if sum.total().is_nan() {
        return Err("#NUM! BESSELI: Computation resulted in NaN".into());
    }

    Ok(sum.total())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bessel_i_basic() {
        // =BESSELI(1, 0) in US format
        // =BESSELI(1; 0) in German format
        let result = codcel_bessel_i(1.0, 0).unwrap();
        println!("{result}");
        assert!((result - 1.2660658777520084).abs() < 0.0001);
    }

    #[test]
    fn test_bessel_i_order_1() {
        // =BESSELI(1, 1) in US format
        // =BESSELI(1; 1) in German format
        let result = codcel_bessel_i(1.0, 1).unwrap();
        println!("{result}");
        assert!((result - 0.5651591039924851).abs() < 0.0001);
    }

    #[test]
    fn test_bessel_i_order_2() {
        // =BESSELI(1, 2) in US format
        // =BESSELI(1; 2) in German format
        let result = codcel_bessel_i(1.0, 2).unwrap();
        println!("{result}");
        assert!((result - 0.13574766809896144).abs() < 0.0001);
    }

    #[test]
    fn test_bessel_i_negative_order() {
        // =BESSELI(2.5, -1) is #NUM! in Excel
        let err = codcel_bessel_i(2.5, -1).unwrap_err();
        assert_eq!(
            crate::excel_error::ExcelError::from_err(err.as_ref()),
            crate::excel_error::ExcelError::Num
        );
    }

    #[test]
    fn test_bessel_i_zero_x() {
        // =BESSELI(0, 0) in US format
        // =BESSELI(0; 0) in German format
        let result = codcel_bessel_i(0.0, 0).unwrap();
        println!("{result}");
        assert_eq!(result, 1.0);
    }

    #[test]
    fn test_bessel_i_zero_x_nonzero_order() {
        // =BESSELI(0, 1) in US format
        // =BESSELI(0; 1) in German format
        let result = codcel_bessel_i(0.0, 1).unwrap();
        println!("{result}");
        assert_eq!(result, 0.0);
    }

    #[test]
    fn test_bessel_i_negative_x() {
        // =BESSELI(-1, 0) in US format
        // =BESSELI(-1; 0) in German format
        let result = codcel_bessel_i(-1.0, 0).unwrap();
        println!("{result}");
        assert!((result - 1.2660658777520084).abs() < 0.0001);
    }

    #[test]
    fn bessel_i_error_kind() {
        assert_eq!(
            crate::excel_error::ExcelError::from_err(
                super::codcel_bessel_i(f64::INFINITY, 0)
                    .unwrap_err()
                    .as_ref()
            ),
            crate::excel_error::ExcelError::Num
        );
        assert_eq!(
            crate::excel_error::ExcelError::from_err(
                super::codcel_bessel_i(1.0, 200).unwrap_err().as_ref()
            ),
            crate::excel_error::ExcelError::Num
        );
    }
}
