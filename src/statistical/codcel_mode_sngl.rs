// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use std::error::Error;

/// The key two values share exactly when their `{:?}` forms are equal: the bits, with every
/// NaN as one. Formatting each value as text did the same, but allocated.
/// Excel-compatible `MODE.SNGL` that returns the most frequently occurring value in a data set.
/// - `values`: an array of numeric values.
///
/// Returns the mode (most frequently occurring value),
/// or an error when the input is empty or no value occurs more than once.
pub fn codcel_mode_sngl(values: Vec<f64>) -> Result<f64, Box<dyn Error + Send + Sync>> {
    if values.is_empty() {
        return Err("#N/A MODE.SNGL: Cannot calculate mode of empty dataset".into());
    }

    // Excel's mode is the first value, in the order given, of those that occur most often, and
    // there is none when no value repeats: MODE.SNGL(3, 1, 3, 1) is 3 and MODE.SNGL(1, 2, 3)
    // is #N/A. MODE.MULT lists those values in that order.
    crate::statistical::codcel_mode_mult::codcel_mode_mult(values)
        .map_err(|_| "#N/A MODE.SNGL: No value occurs more than once".into())
        .map(|modes| modes[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mode_sngl_basic() {
        // =MODE.SNGL({1,2,3,3,4,5}) in US format
        // =MODE.SNGL({1;2;3;3;4;5}) in German format
        let values = vec![1.0, 2.0, 3.0, 3.0, 4.0, 5.0];
        let result = codcel_mode_sngl(values).unwrap();
        assert_eq!(result, 3.0);
    }

    #[test]
    fn test_mode_sngl_multiple_modes() {
        // =MODE.SNGL({1,2,2,3,3,4}) in US format
        // =MODE.SNGL({1;2;2;3;3;4}) in German format
        // When there are multiple modes, Excel returns the smallest value
        let values = vec![1.0, 2.0, 2.0, 3.0, 3.0, 4.0];
        let result = codcel_mode_sngl(values).unwrap();
        assert_eq!(result, 2.0);
    }

    #[test]
    fn test_mode_sngl_all_same() {
        // =MODE.SNGL({5,5,5,5,5}) in US format
        // =MODE.SNGL({5;5;5;5;5}) in German format
        let values = vec![5.0, 5.0, 5.0, 5.0, 5.0];
        let result = codcel_mode_sngl(values).unwrap();
        assert_eq!(result, 5.0);
    }

    #[test]
    fn test_mode_sngl_all_different() {
        // =MODE.SNGL({1,2,3,4,5}) in US format
        // =MODE.SNGL({1;2;3;4;5}) in German format
        // is #N/A in Excel: no value repeats
        let values = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        let err = codcel_mode_sngl(values).unwrap_err();
        assert_eq!(
            crate::excel_error::ExcelError::from_err(err.as_ref()),
            crate::excel_error::ExcelError::Na
        );
    }

    #[test]
    fn test_mode_sngl_negative_values() {
        // =MODE.SNGL({-5,-4,-3,-3,-2,-1}) in US format
        // =MODE.SNGL({-5;-4;-3;-3;-2;-1}) in German format
        let values = vec![-5.0, -4.0, -3.0, -3.0, -2.0, -1.0];
        let result = codcel_mode_sngl(values).unwrap();
        assert_eq!(result, -3.0);
    }

    #[test]
    fn test_mode_sngl_decimal_values() {
        // =MODE.SNGL({1.1,2.2,2.2,3.3,4.4}) in US format
        // =MODE.SNGL({1,1;2,2;2,2;3,3;4,4}) in German format
        let values = vec![1.1, 2.2, 2.2, 3.3, 4.4];
        let result = codcel_mode_sngl(values).unwrap();
        assert_eq!(result, 2.2);
    }

    #[test]
    fn test_mode_sngl_single_value() {
        // =MODE.SNGL({42}) in US format
        // =MODE.SNGL({42}) in German format
        // is #N/A in Excel: no value repeats
        let err = codcel_mode_sngl(vec![42.0]).unwrap_err();
        assert_eq!(
            crate::excel_error::ExcelError::from_err(err.as_ref()),
            crate::excel_error::ExcelError::Na
        );
    }

    #[test]
    fn test_mode_sngl_empty_dataset() {
        // Empty dataset should return an error
        let values: Vec<f64> = vec![];
        let result = codcel_mode_sngl(values);
        assert!(result.is_err());
    }

    #[test]
    fn test_mode_sngl_unsorted_data() {
        // =MODE.SNGL({5,3,3,1,4,2}) in US format
        // =MODE.SNGL({5;3;3;1;4;2}) in German format
        let values = vec![5.0, 3.0, 3.0, 1.0, 4.0, 2.0];
        let result = codcel_mode_sngl(values).unwrap();
        assert_eq!(result, 3.0);
    }

    #[test]
    fn the_first_of_tied_modes() {
        // =MODE.SNGL(3, 1, 3, 1) is 3 in Excel, and =MODE.SNGL(1, 2, 3, 4, 3, 2) is 2
        assert_eq!(codcel_mode_sngl(vec![3.0, 1.0, 3.0, 1.0]).unwrap(), 3.0);
        assert_eq!(
            codcel_mode_sngl(vec![1.0, 2.0, 3.0, 4.0, 3.0, 2.0]).unwrap(),
            2.0
        );
    }

    #[test]
    fn test_mode_sngl_error_kinds() {
        use crate::excel_error::ExcelError;
        // =MODE.SNGL of an empty range
        let err = codcel_mode_sngl(vec![]).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Na, "{err}");
    }
}
