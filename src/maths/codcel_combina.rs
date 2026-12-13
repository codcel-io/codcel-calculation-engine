// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use std::error::Error;

/// Excel-compatible `COMBINA` that returns the number of combinations with repetitions.
/// - `number`: the total number of items (n).
/// - `number_chosen`: the number of items to choose (k).
///
/// Returns (n+k-1)! / (k! × (n-1)!) or an error for invalid inputs.
pub fn codcel_combina(
    number: i32,
    number_chosen: i32,
) -> Result<f64, Box<dyn Error + Send + Sync>> {
    if number < 0 || number_chosen < 0 {
        return Err("#NUM! COMBINA: Number and number chosen must not be negative".into());
    }
    if number == 0 && number_chosen == 0 {
        return Ok(1.0);
    }
    if number == 0 {
        return Err(
            "#NUM! COMBINA: For combinations with repetition, n must be greater than 0 if k > 0"
                .into(),
        );
    }
    // C(n + k - 1, k), exactly (factorials in u64 overflowed past 20!: wrong in release builds,
    // a panic in debug ones).
    let n = number as u64 + number_chosen as u64 - 1;
    crate::maths::codcel_combin::binomial(n, number_chosen as u64)
        .map_err(|_| "#NUM! COMBINA: The result is too large".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn past_twenty_factorial() {
        // =COMBINA(10, 15) = C(24, 15) = 1307504; 24! overflowed u64.
        assert_eq!(codcel_combina(10, 15).unwrap(), 1_307_504.0);
        assert!(codcel_combina(i32::MAX, i32::MAX).is_err());
    }

    #[test]
    fn test_combina_basic() {
        // =COMBINA(5, 2) in US format
        // =COMBINA(5; 2) in German format
        let result = codcel_combina(5, 2).unwrap();
        assert_eq!(result, 15.0);
    }

    #[test]
    fn test_combina_all_items() {
        // =COMBINA(5, 5) in US format
        // =COMBINA(5; 5) in German format
        let result = codcel_combina(5, 5).unwrap();
        assert_eq!(result, 126.0);
    }

    #[test]
    fn test_combina_no_items() {
        // =COMBINA(5, 0) in US format
        // =COMBINA(5; 0) in German format
        let result = codcel_combina(5, 0).unwrap();
        assert_eq!(result, 1.0);
    }

    #[test]
    fn test_combina_one_item() {
        // =COMBINA(5, 1) in US format
        // =COMBINA(5; 1) in German format
        let result = codcel_combina(5, 1).unwrap();
        assert_eq!(result, 5.0);
    }

    #[test]
    fn test_combina_larger_numbers() {
        // =COMBINA(10, 3) in US format
        // =COMBINA(10; 3) in German format
        let result = codcel_combina(10, 3).unwrap();
        assert_eq!(result, 220.0);
    }

    #[test]
    fn test_combina_zero_number() {
        // =COMBINA(0, 0) in US format
        // =COMBINA(0; 0) in German format
        let result = codcel_combina(0, 0).unwrap();
        assert_eq!(result, 1.0);
    }

    #[test]
    fn test_combina_invalid_input() {
        // =COMBINA(0, 5) in US format - should return an error
        // =COMBINA(0; 5) in German format - should return an error
        let result = codcel_combina(0, 5);
        assert!(result.is_err());
    }

    #[test]
    fn test_combina_special_case() {
        // =COMBINA(3, 2) in US format
        // =COMBINA(3; 2) in German format
        let result = codcel_combina(3, 2).unwrap();
        assert_eq!(result, 6.0);
    }

    #[test]
    fn failing_input_gives_the_excel_error_kind() {
        use crate::excel_error::ExcelError;
        let err = codcel_combina(0, 1).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
    }
}
