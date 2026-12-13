// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use std::error::Error;

/// Excel-compatible `COMBIN` that returns the number of combinations for a given number of items.
/// - `number`: the total number of items (n).
/// - `number_chosen`: the number of items to choose (k).
///
/// Returns n! / (k! × (n-k)!) or an error when k > n.
pub fn codcel_combin(number: i32, number_chosen: i32) -> Result<f64, Box<dyn Error + Send + Sync>> {
    if number < 0 || number_chosen < 0 {
        return Err("#NUM! COMBIN: Number and number chosen must not be negative".into());
    }
    if number_chosen > number {
        return Err("#NUM! COMBIN: Number chosen (k) cannot be greater than number (n)".into());
    }
    binomial(number as u64, number_chosen as u64)
}

/// C(n, k), built one factor at a time: every partial product is a whole number, so in u128 it
/// is exact (C(40, 20) = 137846528820, past i32); past u128, in f64. `#NUM!` if it overflows f64.
pub(crate) fn binomial(n: u64, k: u64) -> Result<f64, Box<dyn Error + Send + Sync>> {
    let k = k.min(n - k);
    let mut exact: Option<u128> = Some(1);
    let mut approximate = 1.0_f64;
    for i in 0..k {
        exact = exact
            .and_then(|r| r.checked_mul(u128::from(n - i)))
            .map(|r| r / u128::from(i + 1));
        approximate = approximate * (n - i) as f64 / (i + 1) as f64;
        if !approximate.is_finite() {
            break;
        }
    }
    let result = match exact {
        Some(r) if approximate.is_finite() => r as f64,
        _ => approximate,
    };
    if result.is_finite() {
        Ok(result)
    } else {
        Err("#NUM! COMBIN: The result is too large".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_results_and_negatives() {
        // =COMBIN(40, 20) is 137846528820 in Excel (an i32 saturated at 2147483647).
        assert_eq!(codcel_combin(40, 20).unwrap(), 137_846_528_820.0);
        assert!(codcel_combin(-1, 0).is_err());
    }

    #[test]
    fn test_combin_basic() {
        // =COMBIN(5, 2) in US format
        // =COMBIN(5; 2) in German format
        let result = codcel_combin(5, 2).unwrap();
        assert_eq!(result, 10.0);
    }

    #[test]
    fn test_combin_all_items() {
        // =COMBIN(5, 5) in US format
        // =COMBIN(5; 5) in German format
        let result = codcel_combin(5, 5).unwrap();
        assert_eq!(result, 1.0);
    }

    #[test]
    fn test_combin_no_items() {
        // =COMBIN(5, 0) in US format
        // =COMBIN(5; 0) in German format
        let result = codcel_combin(5, 0).unwrap();
        assert_eq!(result, 1.0);
    }

    #[test]
    fn test_combin_one_item() {
        // =COMBIN(5, 1) in US format
        // =COMBIN(5; 1) in German format
        let result = codcel_combin(5, 1).unwrap();
        assert_eq!(result, 5.0);
    }

    #[test]
    fn test_combin_larger_numbers() {
        // =COMBIN(10, 3) in US format
        // =COMBIN(10; 3) in German format
        let result = codcel_combin(10, 3).unwrap();
        assert_eq!(result, 120.0);
    }

    #[test]
    fn test_combin_symmetry() {
        // =COMBIN(8, 3) in US format
        // =COMBIN(8; 3) in German format
        let result1 = codcel_combin(8, 3).unwrap();

        // =COMBIN(8, 5) in US format
        // =COMBIN(8; 5) in German format
        let result2 = codcel_combin(8, 5).unwrap();

        // These should be equal due to the symmetry property of combinations
        assert_eq!(result1, result2);
    }

    #[test]
    fn test_combin_invalid_input() {
        // =COMBIN(3, 5) in US format - should return an error
        // =COMBIN(3; 5) in German format - should return an error
        let result = codcel_combin(3, 5);
        assert!(result.is_err());
    }

    #[test]
    fn failing_input_gives_the_excel_error_kind() {
        use crate::excel_error::ExcelError;
        let err = codcel_combin(2, 3).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
    }
}
