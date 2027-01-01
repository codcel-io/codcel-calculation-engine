// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use std::error::Error;

/// Excel-compatible `MULTINOMIAL` that returns the multinomial of a set of numbers.
/// - `numbers`: a list of non-negative integers.
///
/// Returns (sum of numbers)! / (product of factorials) or an error for invalid inputs.
pub fn codcel_multinomial(numbers: Vec<i32>) -> Result<f64, Box<dyn Error + Send + Sync>> {
    // Check if the input array is empty
    if numbers.is_empty() {
        return Err("MULTINOMIAL: Input array cannot be empty".into());
    }

    // Check for negative numbers
    if numbers.iter().any(|&n| n < 0) {
        return Err("#NUM! MULTINOMIAL: Negative numbers are not allowed".into());
    }

    // The product of binomial coefficients C(n1 + ... + nk, nk), built one factor at a time:
    // every partial product is a whole number, so in u128 it is exact (Excel returns
    // 6.845116392948165E+35 for MULTINOMIAL(1..5, 2..10), far past i32). Past u128, in f64.
    // Excel calculates it from the factorials, the largest of which is 170!
    if numbers.iter().map(|&n| i64::from(n)).sum::<i64>() > 170 {
        return Err("#NUM! MULTINOMIAL: The factorial of the sum is too large".into());
    }
    let mut exact: Option<u128> = Some(1);
    let mut approximate = 1.0_f64;
    let mut total: u32 = 0;
    for &n in &numbers {
        for j in 1..=n.unsigned_abs() {
            total += 1;
            exact = exact
                .and_then(|r| r.checked_mul(u128::from(total)))
                .map(|r| r / u128::from(j));
            approximate = approximate * f64::from(total) / f64::from(j);
        }
    }
    let result = match exact {
        Some(r) => r as f64,
        None => approximate,
    };
    if !result.is_finite() {
        return Err("#NUM! MULTINOMIAL: The result is too large".into());
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_result_is_not_an_integer_overflow() {
        // 45! / (1! 2! 3! 4! 5! 2! 4! 6! 8! 10!) = 684511639294828654611080636457600000 exactly.
        // Excel shows 6.845116392948165E+35, off in the 13th digit; this is the exact value.
        let result = codcel_multinomial(vec![1, 2, 3, 4, 5, 2, 4, 6, 8, 10]).unwrap();
        assert_eq!(
            result,
            684_511_639_294_828_654_611_080_636_457_600_000_u128 as f64
        );
    }

    #[test]
    fn test_multinomial_single_number() {
        // =MULTINOMIAL(5) in US format
        // =MULTINOMIAL(5) in German format
        let result = codcel_multinomial(vec![5]).unwrap();
        assert_eq!(result, 1.0); // Multinomial of a single number is always 1
    }

    #[test]
    fn test_multinomial_two_numbers() {
        // =MULTINOMIAL(2, 3) in US format
        // =MULTINOMIAL(2; 3) in German format
        let result = codcel_multinomial(vec![2, 3]).unwrap();
        assert_eq!(result, 10.0); // (2+3)! / (2! * 3!) = 5! / (2! * 3!) = 10
    }

    #[test]
    fn test_multinomial_three_numbers() {
        // =MULTINOMIAL(2, 3, 4) in US format
        // =MULTINOMIAL(2; 3; 4) in German format
        let result = codcel_multinomial(vec![2, 3, 4]).unwrap();
        assert_eq!(result, 1260.0); // (2+3+4)! / (2! * 3! * 4!) = 9! / (2! * 3! * 4!) = 1260
    }

    #[test]
    fn test_multinomial_with_zeros() {
        // =MULTINOMIAL(2, 0, 3) in US format
        // =MULTINOMIAL(2; 0; 3) in German format
        let result = codcel_multinomial(vec![2, 0, 3]).unwrap();
        assert_eq!(result, 10.0); // (2+0+3)! / (2! * 0! * 3!) = 5! / (2! * 1 * 3!) = 10
    }

    #[test]
    fn test_multinomial_all_ones() {
        // =MULTINOMIAL(1, 1, 1, 1) in US format
        // =MULTINOMIAL(1; 1; 1; 1) in German format
        let result = codcel_multinomial(vec![1, 1, 1, 1]).unwrap();
        assert_eq!(result, 24.0); // (1+1+1+1)! / (1! * 1! * 1! * 1!) = 4! / (1 * 1 * 1 * 1) = 24
    }

    #[test]
    fn test_multinomial_empty_array() {
        // Empty array should return an error
        let result = codcel_multinomial(vec![]);
        assert!(result.is_err());
    }

    #[test]
    fn test_multinomial_negative_number() {
        // =MULTINOMIAL(2, -3, 4) in US format - should return an error
        // =MULTINOMIAL(2; -3; 4) in German format - should return an error
        let result = codcel_multinomial(vec![2, -3, 4]);
        assert!(result.is_err());
    }

    #[test]
    fn test_multinomial_larger_numbers() {
        // =MULTINOMIAL(5, 5, 5) in US format
        // =MULTINOMIAL(5; 5; 5) in German format
        let result = codcel_multinomial(vec![5, 5, 5]).unwrap();
        assert_eq!(result, 756756.0); // (5+5+5)! / (5! * 5! * 5!) = 15! / (5! * 5! * 5!) = 756756
    }

    #[test]
    fn failing_input_gives_the_excel_error_kind() {
        use crate::excel_error::ExcelError;
        let err = codcel_multinomial(vec![-1, 2]).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
    }
}
