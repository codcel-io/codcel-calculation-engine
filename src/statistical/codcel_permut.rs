// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use std::error::Error;

/// Excel-compatible `PERMUT` that returns the number of permutations for a given number of objects.
/// - `n`: the total number of objects.
/// - `k`: the number of objects in each permutation.
///
/// Returns n! / (n-k)!, or an error when k > n.
pub fn codcel_permut(n: i32, k: i32) -> Result<f64, Box<dyn Error + Send + Sync>> {
    // Excel: a negative n or k is #NUM!.
    if n < 0 || k < 0 {
        return Err("#NUM! PERMUT: n and k must not be negative.".into());
    }
    if k > n {
        return Err("#NUM! PERMUT: k must be less than or equal to n.".into());
    }

    // n! / (n-k)!, in f64: PERMUT(20, 10) is 670442572800, far past i32 (which overflowed).
    let mut result = 1.0_f64;
    for i in 0..k {
        result *= f64::from(n - i);
        if !result.is_finite() {
            return Err("#NUM! PERMUT: The result is too large.".into());
        }
    }

    Ok(result)
}

pub fn codcel_permut_vec(inputs: Vec<i32>) -> Result<f64, Box<dyn Error + Send + Sync>> {
    if inputs.len() != 2 {
        return Err("PERMUT: Must have 2 parameters.".into());
    }

    codcel_permut(inputs[0], inputs[1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negatives_and_large_results() {
        // =PERMUT(5, -1) is #NUM! in Excel; PERMUT(20, 10) is 670442572800.
        assert!(codcel_permut(5, -1).is_err());
        assert_eq!(codcel_permut(20, 10).unwrap(), 670_442_572_800.0);
    }

    #[test]
    fn test_permut_basic() {
        // =PERMUT(3, 2) in US format
        // =PERMUT(3; 2) in German format
        let result = codcel_permut(3, 2).unwrap();
        assert_eq!(result, 6.0);
    }

    #[test]
    fn test_permut_zero_k() {
        // =PERMUT(5, 0) in US format
        // =PERMUT(5; 0) in German format
        let result = codcel_permut(5, 0).unwrap();
        assert_eq!(result, 1.0);
    }

    #[test]
    fn test_permut_equal_n_k() {
        // =PERMUT(4, 4) in US format
        // =PERMUT(4; 4) in German format
        let result = codcel_permut(4, 4).unwrap();
        assert_eq!(result, 24.0);
    }

    #[test]
    fn test_permut_large_numbers() {
        // =PERMUT(10, 3) in US format
        // =PERMUT(10; 3) in German format
        let result = codcel_permut(10, 3).unwrap();
        assert_eq!(result, 720.0);
    }

    #[test]
    fn test_permut_k_greater_than_n() {
        // =PERMUT(3, 4) in US format
        // =PERMUT(3; 4) in German format
        // This should return an error
        let result = codcel_permut(3, 4);
        assert!(result.is_err());
    }

    #[test]
    fn test_permut_vec_valid() {
        // Test the vector version with valid inputs
        let inputs = vec![3, 2];
        let result = codcel_permut_vec(inputs).unwrap();
        assert_eq!(result, 6.0);
    }

    #[test]
    fn test_permut_vec_invalid() {
        // Test the vector version with invalid inputs (wrong number of parameters)
        let inputs = vec![3];
        let result = codcel_permut_vec(inputs);
        assert!(result.is_err());
    }

    #[test]
    fn test_permut_error_kinds() {
        use crate::excel_error::ExcelError;
        // =PERMUT(2,3)
        let err = codcel_permut(2, 3).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
    }
}
