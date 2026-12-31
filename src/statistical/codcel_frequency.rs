// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use std::cmp::Ordering;
use std::error::Error;

/// Excel-compatible `FREQUENCY` that calculates how often values occur within a range of values.
/// - `data_array`: an array of values for which to count frequencies.
/// - `bins_array`: an array of intervals (bins) into which to group the values, in any order.
///
/// Returns a vertical array of frequencies, with one more element than the bins array
/// (the last element counts values greater than the highest bin).
///
/// A value is counted in the smallest bin that is not below it. The counts are in the order of the
/// bins, and a bin that is there more than once has its count the first time and 0 after that, so
/// `SUM(--(FREQUENCY(A1:A9,A1:A9)>0))` counts the different values. Without data the counts are 0,
/// and no bins are one bin of 0.
pub fn codcel_frequency(
    data_array: Vec<f64>,
    mut bins_array: Vec<f64>,
) -> Result<Vec<i32>, Box<dyn Error + Send + Sync>> {
    if bins_array.is_empty() {
        bins_array.push(0.0);
    }

    // The places of the bins from the lowest to the highest. The sort keeps the order of equal ones.
    let mut sorted: Vec<usize> = (0..bins_array.len()).collect();
    sorted.sort_by(|&a, &b| {
        bins_array[a]
            .partial_cmp(&bins_array[b])
            .unwrap_or(Ordering::Equal)
    });

    let mut frequency = vec![0; bins_array.len() + 1]; // +1 for values above the highest bin
    for value in data_array {
        let place = sorted.partition_point(|&bin| bins_array[bin] < value);
        frequency[sorted.get(place).copied().unwrap_or(bins_array.len())] += 1;
    }

    Ok(frequency)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_frequency_basic() {
        // =FREQUENCY({1,2,3,4,5,6,7,8,9,10},{5,10}) in US format
        // =FREQUENCY({1;2;3;4;5;6;7;8;9;10};{5;10}) in German format
        let data_array = vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0];
        let bins_array = vec![5.0, 10.0];
        let result = codcel_frequency(data_array, bins_array).unwrap();
        println!("{result:?}");
        assert_eq!(result, vec![5, 5, 0]); // 5 values <= 5, 5 values <= 10 but > 5, 0 values > 10
    }

    #[test]
    fn test_frequency_with_values_above_highest_bin() {
        // =FREQUENCY({1,2,3,4,5,6,7,8,9,10},{3,6}) in US format
        // =FREQUENCY({1;2;3;4;5;6;7;8;9;10};{3;6}) in German format
        let data_array = vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0];
        let bins_array = vec![3.0, 6.0];
        let result = codcel_frequency(data_array, bins_array).unwrap();
        println!("{result:?}");
        assert_eq!(result, vec![3, 3, 4]); // 3 values <= 3, 3 values <= 6 but > 3, 4 values > 6
    }

    #[test]
    fn test_frequency_with_duplicate_values() {
        // =FREQUENCY({1,2,2,3,3,3,4,4,4,4},{2,4}) in US format
        // =FREQUENCY({1;2;2;3;3;3;4;4;4;4};{2;4}) in German format
        let data_array = vec![1.0, 2.0, 2.0, 3.0, 3.0, 3.0, 4.0, 4.0, 4.0, 4.0];
        let bins_array = vec![2.0, 4.0];
        let result = codcel_frequency(data_array, bins_array).unwrap();
        println!("{result:?}");
        assert_eq!(result, vec![3, 7, 0]); // 3 values <= 2, 3 values <= 4 but > 2, 4 values > 4
    }

    #[test]
    fn test_frequency_with_negative_values() {
        // =FREQUENCY({-5,-4,-3,-2,-1,0,1,2,3,4,5},{-3,0,3}) in US format
        // =FREQUENCY({-5;-4;-3;-2;-1;0;1;2;3;4;5};{-3;0;3}) in German format
        let data_array = vec![-5.0, -4.0, -3.0, -2.0, -1.0, 0.0, 1.0, 2.0, 3.0, 4.0, 5.0];
        let bins_array = vec![-3.0, 0.0, 3.0];
        let result = codcel_frequency(data_array, bins_array).unwrap();
        println!("{result:?}");
        assert_eq!(result, vec![3, 3, 3, 2]); // 3 values <= -3, 3 values <= 0 but > -3, 3 values <= 3 but > 0, 2 values > 3
    }

    /// Results of Excel, with bins that are not in order or are there more than once.
    #[test]
    fn test_frequency_with_unsorted_bins() {
        let one_to_six = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
        let values = [4.0, 7.0, 4.0, 2.0, 9.0, 7.0, 4.0, 12.0];
        let cases: [(&[f64], &[f64], &[i32]); 6] = [
            (&one_to_six, &[4.0, 2.0], &[2, 2, 2]),
            (&one_to_six, &[2.0, 4.0, 2.0], &[2, 2, 0, 2]),
            (&one_to_six, &[4.0, 2.0, 4.0, 2.0], &[2, 2, 0, 0, 2]),
            (&[1.0, 1.0, 2.0], &[1.0, 1.0, 2.0, 2.0], &[2, 0, 1, 0, 0]),
            (&[-1.0, 0.0, 1.0], &[0.0, -1.0], &[1, 1, 1]),
            (&values, &values, &[3, 2, 0, 1, 1, 0, 0, 1, 0]),
        ];
        for (data, bins, expected) in cases {
            assert_eq!(
                codcel_frequency(data.to_vec(), bins.to_vec()).unwrap(),
                expected,
                "{data:?} in {bins:?}"
            );
        }
    }

    #[test]
    fn test_frequency_empty_data_array() {
        assert_eq!(
            codcel_frequency(vec![], vec![5.0, 10.0]).unwrap(),
            vec![0, 0, 0]
        );
    }

    #[test]
    fn test_frequency_empty_bins_array() {
        // As one bin of 0.
        let data_array = vec![-2.0, -1.0, 0.0, 1.0, 5.0];
        assert_eq!(codcel_frequency(data_array, vec![]).unwrap(), vec![3, 2]);
        assert_eq!(codcel_frequency(vec![], vec![]).unwrap(), vec![0, 0]);
    }

    #[test]
    fn test_frequency_single_bin() {
        // =FREQUENCY({1,2,3,4,5,6,7,8,9,10},{5}) in US format
        // =FREQUENCY({1;2;3;4;5;6;7;8;9;10};{5}) in German format
        let data_array = vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0];
        let bins_array = vec![5.0];
        let result = codcel_frequency(data_array, bins_array).unwrap();
        println!("{result:?}");
        assert_eq!(result, vec![5, 5]); // 5 values <= 5, 5 values > 5
    }
}
