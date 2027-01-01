// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use std::error::Error;

pub trait ToF64 {
    fn to_f64(self) -> Result<f64, Box<dyn Error + Send + Sync>>;
}

/// The number a text is. Rust also reads `nan`, `inf` and `infinity`, which are text to Excel, and it
/// reads a number too large for a cell, `1e400`, as infinity.
pub(crate) fn number_in(text: &str) -> Result<f64, Box<dyn Error + Send + Sync>> {
    let number = text.parse::<f64>()?;
    if number.is_finite() {
        Ok(number)
    } else {
        Err("invalid float literal".into())
    }
}

impl ToF64 for &str {
    fn to_f64(self) -> Result<f64, Box<dyn Error + Send + Sync>> {
        match number_in(self) {
            Ok(value) => Ok(value),
            Err(err) => Err(format!("Failed to convert &str to f64: {err}").into()),
        }
    }
}

impl ToF64 for bool {
    fn to_f64(self) -> Result<f64, Box<dyn Error + Send + Sync>> {
        if self {
            Ok(1.0)
        } else {
            Ok(0.0)
        }
    }
}

impl ToF64 for String {
    fn to_f64(self) -> Result<f64, Box<dyn Error + Send + Sync>> {
        match number_in(&self) {
            Ok(value) => Ok(value),
            Err(err) => Err(format!("Failed to convert String to f64: {err}").into()),
        }
    }
}

impl ToF64 for i32 {
    fn to_f64(self) -> Result<f64, Box<dyn Error + Send + Sync>> {
        Ok(self as f64)
    }
}

impl ToF64 for f64 {
    fn to_f64(self) -> Result<f64, Box<dyn Error + Send + Sync>> {
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_that_rust_reads_as_numbers_are_text() {
        for text in ["nan", "NaN", "inf", "-inf", "+infinity", "1e400"] {
            assert!(text.to_f64().is_err(), "{text}");
            assert!(text.to_string().to_f64().is_err(), "{text}");
        }
        assert_eq!("1e300".to_f64().unwrap(), 1e300);
    }
}
