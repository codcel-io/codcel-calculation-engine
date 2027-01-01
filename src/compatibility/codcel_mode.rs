// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use std::error::Error;

/// Excel-compatible `MODE` function.
/// Returns the most frequently occurring value in a data set.
/// - `values`: array of numeric values.
///
/// Returns an error when no mode exists (all values unique) or when the input is empty.
pub fn codcel_mode(values: Vec<f64>) -> Result<f64, Box<dyn Error + Send + Sync>> {
    // Check if the input vector is empty
    if values.is_empty() {
        return Err("#N/A MODE: No values provided".into());
    }

    // The same as MODE.SNGL: the first value, in the order given, of those that occur most often.
    crate::statistical::codcel_mode_mult::codcel_mode_mult(values)
        .map_err(|_| "#N/A MODE: No mode found (no value appears more than once)".into())
        .map(|modes| modes[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Excel: `=MODE({1,2,2,1})`.
    #[test]
    fn the_first_of_several_modes_is_the_result() {
        assert_eq!(codcel_mode(vec![1.0, 2.0, 2.0, 1.0]).unwrap(), 1.0);
        assert_eq!(
            codcel_mode(vec![5.0, 3.0, 3.0, 5.0, 1.0, 1.0]).unwrap(),
            5.0
        );
    }

    #[test]
    fn test_mode_basic() {
        // =MODE(1,2,3,4,3,5) in US format
        // =MODE(1;2;3;4;3;5) in German format
        let result = codcel_mode(vec![1.0, 2.0, 3.0, 4.0, 3.0, 5.0]).unwrap();
        println!("{result}");
        assert_eq!(result, 3.0);
    }

    #[test]
    fn test_mode_multiple_modes() {
        // =MODE(1,2,3,3,4,4,5) in US format
        // =MODE(1;2;3;3;4;4;5) in German format
        // Excel returns the first mode encountered
        let result = codcel_mode(vec![1.0, 2.0, 3.0, 3.0, 4.0, 4.0, 5.0]).unwrap();
        println!("{result}");
        assert_eq!(result, 3.0);
    }

    #[test]
    fn test_mode_decimal_values() {
        // =MODE(1.5,2.5,1.5,3.5,4.5) in US format
        // =MODE(1,5;2,5;1,5;3,5;4,5) in German format
        let result = codcel_mode(vec![1.5, 2.5, 1.5, 3.5, 4.5]).unwrap();
        println!("{result}");
        assert_eq!(result, 1.5);
    }

    #[test]
    fn test_mode_empty_input() {
        // =MODE() in US format
        // =MODE() in German format
        let result = codcel_mode(vec![]);
        assert!(result.is_err());
    }

    #[test]
    fn test_mode_no_mode() {
        // =MODE(1,2,3,4,5) in US format
        // =MODE(1;2;3;4;5) in German format
        let result = codcel_mode(vec![1.0, 2.0, 3.0, 4.0, 5.0]);
        assert!(result.is_err());
    }

    #[test]
    fn failing_input_gives_the_excel_error_kind() {
        use crate::excel_error::ExcelError;
        let err = codcel_mode(vec![1.0, 2.0, 3.0]).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Na, "{err}");
    }
}
