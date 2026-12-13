// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::compatibility::binomial_coefficient::binomial_coefficient;
use std::error::Error;

/// Helper function to compute the probability mass function (PMF) of the negative binomial distribution.
pub(crate) fn neg_binom_pmf(
    failures: u32,
    successes: u32,
    probability: f64,
) -> Result<f64, Box<dyn Error + Send + Sync>> {
    // Calculate combinations: (failures + successes - 1) choose (successes - 1).
    // Excel requires at least one success (#NUM! otherwise).
    let at_least_one = successes
        .checked_sub(1)
        .ok_or("#NUM! The number of successes must be at least 1")?;
    let total = failures
        .checked_add(at_least_one)
        .ok_or("#NUM! Too many trials")?;
    let combinations = binomial_coefficient(total, at_least_one)?;

    // Compute the probability: P(X = failures)
    let prob = combinations
        * probability.powi(successes as i32)
        * (1.0 - probability).powi(failures as i32);

    Ok(prob)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_successes_is_an_error_not_a_panic() {
        assert!(neg_binom_pmf(0, 0, 0.5).is_err());
        assert!(neg_binom_pmf(10, 5, 0.25).is_ok());
    }
}
