// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

/// Excel-compatible `ENCODEURL` that returns a text as part of a web address: the bytes of its
/// UTF-8 as `%20`, except letters, digits, `-`, `_` and `.`.
pub fn codcel_encode_url(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.') {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_but_letters_digits_and_three_marks_is_encoded() {
        // =ENCODEURL("a b")
        assert_eq!(codcel_encode_url("a b"), "a%20b");
        assert_eq!(codcel_encode_url("-_.~!*'()"), "-_.%7E%21%2A%27%28%29");
        assert_eq!(
            codcel_encode_url("http://x.org/?q=1&r=a+b"),
            "http%3A%2F%2Fx.org%2F%3Fq%3D1%26r%3Da%2Bb"
        );
        assert_eq!(
            codcel_encode_url("\u{e9}\u{20ac}\u{1f600}"),
            "%C3%A9%E2%82%AC%F0%9F%98%80"
        );
        assert_eq!(codcel_encode_url(""), "");
    }
}
