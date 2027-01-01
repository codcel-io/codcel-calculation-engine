// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

//! The rounding functions of Excel work with 15 significant digits, so a binary representation just
//! beside a whole number counts as that number: `INT(19.99*100)` is 1999, though the product is
//! 1998.9999999999998.

/// `value` rounded to the 15 significant digits Excel works with.
pub(crate) fn significant_15(value: f64) -> f64 {
    if !value.is_finite() || value == 0.0 {
        return value;
    }
    format!("{value:.14e}").parse().unwrap_or(value)
}

/// `value` rounded to `places` decimal places by `round`, which gets it as a number of units of the
/// last place. With more places than a number has, it is as it is, and with fewer it is 0.
pub(crate) fn rounded_with(value: f64, places: i32, round: impl Fn(f64) -> f64) -> f64 {
    let multiplier = 10_f64.powi(places);
    let units = significant_15(value) * multiplier;
    if !units.is_finite() || !multiplier.is_finite() {
        return value;
    }
    if multiplier == 0.0 {
        return round(units);
    }
    round(significant_15(units)) / multiplier
}

/// How many times `significance` goes into `number`, to 15 digits.
pub(crate) fn times(number: f64, significance: f64) -> f64 {
    significant_15(number / significance)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_beside_a_whole_one_is_that_number() {
        assert_eq!(rounded_with(0.1 + 0.2, 1, f64::ceil), 0.3);
        assert_eq!(rounded_with(19.99 * 100.0, 0, f64::floor), 1999.0);
        assert_eq!(rounded_with(1.255 * 100.0, 1, f64::trunc), 125.5);
        assert_eq!(times(0.6, 0.2), 3.0);
    }

    #[test]
    fn many_places_change_nothing() {
        assert_eq!(rounded_with(1.5, 400, f64::round), 1.5);
        assert_eq!(rounded_with(1.5, -400, f64::round), 0.0);
        assert_eq!(rounded_with(1e300, 20, f64::trunc), 1e300);
    }
}
