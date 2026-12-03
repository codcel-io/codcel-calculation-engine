// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::compensated_sum::CompensatedSum;
use std::error::Error;

/// Calculates the natural logarithm of the binomial coefficient C(n,k).
/// Uses the logarithm of factorial to avoid overflow with large numbers.
pub(crate) fn ln_binomial_coefficient(n: i32, k: i32) -> Result<f64, Box<dyn Error + Send + Sync>> {
    if k < 0 || k > n {
        return Err("#NUM! Invalid binomial coefficient parameters".into());
    }

    // Use symmetry to reduce computation: C(n,k) = C(n,n-k)
    let k = if k > n / 2 { n - k } else { k };

    // ln(C(n,k)) = ln(n!) - ln(k!) - ln((n-k)!)
    // To avoid overflow with large numbers, calculate log factorials
    let mut ln_result = CompensatedSum::new();

    // Calculate ln(n! / (n-k)!) = ln(n) + ln(n-1) + ... + ln(n-k+1)
    for i in (n - k + 1)..=n {
        ln_result.add(crate::portable_math::ln(i as f64));
    }

    // Subtract ln(k!)
    for i in 2..=k {
        ln_result.add(-crate::portable_math::ln(i as f64));
    }

    Ok(ln_result.total())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::excel_error::ExcelError;

    #[test]
    fn test_ln_binomial_coefficient_error_kind() {
        // k > n, as for =BINOM.DIST(3,2,0.5,FALSE)
        let err = ln_binomial_coefficient(2, 3).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
    }
}
