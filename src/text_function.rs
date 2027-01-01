// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::date_time_base::excel_to_date_time;
use crate::locale::windows_language::named_in_format;
use crate::locale::Locale;
use crate::value_format::ValueFormat;
use chrono::{Datelike, Weekday};
use std::error::Error;
use std::fmt::Write;

// ---------------------------------------------------------------------------
// Token types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum FormatToken {
    Zero,                  // '0' — digit or zero
    Hash,                  // '#' — digit or nothing
    Question,              // '?' — digit or space
    DecimalPoint,          // '.'
    ThousandsSep,          // ',' between digit placeholders
    ScaleComma,            // trailing ',' — divide by 1000 each
    Percent,               // '%'
    Exponent(bool, usize), // E+/E- with zero count
    FractionSlash,         // '/' in fraction context
    Year(usize),           // 2 or 4
    Month(usize),          // 1-5
    Day(usize),            // 1-4
    Hour(usize, bool),     // count, is_12hour
    Minute(usize),         // 1 or 2
    Second(usize),         // 1 or 2
    SecondDecimals(usize), // `.00` after the seconds
    AmPm(String),          // "AM/PM", "am/pm", "A/P"
    ElapsedHours,
    ElapsedMinutes,
    ElapsedSeconds,
    LiteralText(String),
    LiteralChar(char),
    ColorCode(String),
    /// `[$€-407]` — the currency symbol from a currency format code.
    CurrencyPrefix(String),
    /// `[$-407]` — the language of the month and weekday names.
    Language(&'static Locale),
    AtSign,
    Asterisk(char),
    Underscore(char),
}

#[derive(Debug, Clone)]
struct FormatSection {
    tokens: Vec<FormatToken>,
    is_date_time: bool,
    has_fraction: bool,
    /// `[>100]`: the numbers it is for.
    condition: Option<Condition>,
}

/// The condition of a section, `[>=100]`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Condition {
    /// Whether a number below, at or above the limit fits.
    fits: [bool; 3],
    limit: f64,
}

impl Condition {
    const fn new(below: bool, at: bool, above: bool, limit: f64) -> Condition {
        Condition {
            fits: [below, at, above],
            limit,
        }
    }

    /// Of what is between the brackets; None for a colour.
    fn of(text: &str) -> Option<Condition> {
        let end = text
            .find(|c| !matches!(c, '<' | '=' | '>'))
            .unwrap_or(text.len());
        let (below, at, above) = match &text[..end] {
            "<" => (true, false, false),
            "<=" => (true, true, false),
            "=" => (false, true, false),
            ">=" => (false, true, true),
            ">" => (false, false, true),
            "<>" => (true, false, true),
            _ => return None,
        };
        text[end..]
            .trim()
            .parse()
            .ok()
            .map(|limit| Condition::new(below, at, above, limit))
    }

    fn is_met(&self, value: f64) -> bool {
        self.fits[if value < self.limit {
            0
        } else if value == self.limit {
            1
        } else {
            2
        }]
    }

    /// Whether it is met by numbers below 0 only.
    fn is_of_negatives(&self) -> bool {
        !self.fits[2]
            && if self.fits[1] {
                self.limit < 0.0
            } else {
                self.limit <= 0.0
            }
    }

    /// Whether Excel leaves out the minus of a number that isn't met by it, in a format of two
    /// sections: the second is then the one for negative numbers.
    fn leaves_negatives(&self) -> bool {
        match self.fits {
            [true, _, false] => true,
            [false, _, true] => self.limit <= 0.0,
            [true, false, true] => self.limit < 0.0,
            _ => false,
        }
    }
}

const POSITIVE: Condition = Condition::new(false, false, true, 0.0);
const NEGATIVE: Condition = Condition::new(true, false, false, 0.0);

#[derive(Debug, Clone)]
struct ParsedFormat {
    sections: Vec<FormatSection>,
}

// ---------------------------------------------------------------------------
// Unified entry point
// ---------------------------------------------------------------------------

pub(crate) fn format_value(
    value: f64,
    format: &str,
    value_format: &ValueFormat,
) -> Result<String, Box<dyn Error + Send + Sync>> {
    // Special cases
    if format.is_empty() {
        return Ok(String::new());
    }
    if format == "General" {
        return Ok(crate::number_text::general(value).replace('.', &value_format.decimal_separator));
    }
    if format == "@" {
        return Ok(crate::number_text::general(value).replace('.', &value_format.decimal_separator));
    }

    // The section with `@` is for texts: numbers have the others.
    if format.contains('@') {
        let sections = split_sections(format);
        match text_section(&sections)? {
            Some(0) => return format_value(value, "General", value_format),
            Some(last) if last < 3 => {
                return format_value(value, &sections[..last].join(";"), value_format)
            }
            _ => {}
        }
    }

    let parsed = parse_format(&general_as_text(format));

    let Some((section, shows_minus)) = select_section(&parsed, value) else {
        return match parsed.sections.len() {
            1 => Ok(
                crate::number_text::general(value).replace('.', &value_format.decimal_separator)
            ),
            _ => Err("no section of the format is for this number".into()),
        };
    };
    let fmt_value = if shows_minus { value } else { value.abs() };

    // Check if section is text-only (@)
    let is_text_section = section
        .tokens
        .iter()
        .any(|t| matches!(t, FormatToken::AtSign))
        && !section.tokens.iter().any(|t| {
            matches!(
                t,
                FormatToken::Zero
                    | FormatToken::Hash
                    | FormatToken::Question
                    | FormatToken::DecimalPoint
                    | FormatToken::Percent
                    | FormatToken::Year(_)
                    | FormatToken::Month(_)
                    | FormatToken::Day(_)
                    | FormatToken::Hour(_, _)
                    | FormatToken::Minute(_)
                    | FormatToken::Second(_)
            )
        });

    if is_text_section {
        // Replace @ with the value representation
        let value_str =
            crate::number_text::general(fmt_value).replace('.', &value_format.decimal_separator);
        let mut result = String::new();
        for token in &section.tokens {
            match token {
                FormatToken::AtSign => result.push_str(&value_str),
                FormatToken::LiteralText(text) => result.push_str(text),
                FormatToken::LiteralChar(ch) => result.push(*ch),
                _ => {}
            }
        }
        return Ok(result);
    }

    if section.is_date_time {
        format_date_time_section(value, section, value_format)
    } else {
        let (text, is_zero) = format_number_section(fmt_value, section, value_format)?;
        if is_zero && shows_minus {
            // Nothing is left of the number to have a minus: it shows as one above 0 does.
            return format_value(value.abs(), format, value_format);
        }
        Ok(text)
    }
}

/// Which of a format's sections has `@`, the last one; an error when another has it.
fn text_section(sections: &[String]) -> Result<Option<usize>, Box<dyn Error + Send + Sync>> {
    let has_text = |section: &String| {
        tokenize(section)
            .iter()
            .any(|t| matches!(t, FormatToken::AtSign))
    };
    match sections.iter().position(has_text) {
        Some(at) if at + 1 < sections.len() => Err("only the last section can have @".into()),
        at => Ok(at),
    }
}

/// A text in a number format: `"kg: "@` puts words around it, and without a section for texts it
/// stays as it is.
pub(crate) fn format_text(
    text: &str,
    format: &str,
) -> Result<String, Box<dyn Error + Send + Sync>> {
    let sections = split_sections(format);
    let at = match text_section(&sections)? {
        None if sections.len() == 4 => 3,
        None => return Ok(text.to_string()),
        Some(at) => at,
    };
    let mut result = String::new();
    for token in tokenize(&sections[at]) {
        match token {
            FormatToken::AtSign => result.push_str(text),
            FormatToken::LiteralText(words) => result.push_str(&words),
            FormatToken::LiteralChar(c) => result.push(c),
            FormatToken::Underscore(_) => result.push(' '),
            _ => {}
        }
    }
    Ok(result)
}

/// A format with `General` in it (`General "kg"`): the word outside quotes is the number as `@` gives it.
fn general_as_text(format: &str) -> String {
    let parts = format.split('"').enumerate().map(|(index, part)| {
        let lower = part.to_ascii_lowercase();
        if index % 2 == 1 || !lower.contains("general") {
            return part.to_string();
        }
        let mut out = String::new();
        let mut from = 0;
        for (at, word) in lower.match_indices("general") {
            out.push_str(&part[from..at]);
            out.push('@');
            from = at + word.len();
        }
        out + &part[from..]
    });
    parts.collect::<Vec<_>>().join("\"")
}

/// The section of a format for a number, and whether the number's minus shows before what it gives;
/// None when no section is for it.
fn select_section(parsed: &ParsedFormat, value: f64) -> Option<(&FormatSection, bool)> {
    let is_negative = value < 0.0;
    let sections = &parsed.sections[..parsed.sections.len().min(3)];
    let given = |at: usize| sections.get(at).and_then(|section| section.condition);
    match sections {
        [] => None,
        [only] => match only.condition {
            Some(condition) if !condition.is_met(value) => None,
            Some(condition) => Some((only, is_negative && !condition.is_of_negatives())),
            None => Some((only, is_negative)),
        },
        [first, second] => match (given(0), given(1)) {
            (None, None) if is_negative => Some((second, false)),
            (None, None) => Some((first, false)),
            (Some(one), None) if !one.is_met(value) => {
                Some((second, is_negative && !one.leaves_negatives()))
            }
            (one, two) => {
                let one = one.unwrap_or(POSITIVE);
                if one.is_met(value) {
                    return Some((first, is_negative && !one.is_of_negatives()));
                }
                let two = two.filter(|two| two.is_met(value))?;
                Some((second, is_negative && !two.is_of_negatives()))
            }
        },
        [first, second, third, ..] => {
            for (section, condition) in [
                (first, given(0).unwrap_or(POSITIVE)),
                (second, given(1).unwrap_or(NEGATIVE)),
            ] {
                if condition.is_met(value) {
                    return Some((section, is_negative && !condition.is_of_negatives()));
                }
            }
            Some((third, is_negative))
        }
    }
}

// ---------------------------------------------------------------------------
// Format string parser
// ---------------------------------------------------------------------------

fn parse_format(format: &str) -> ParsedFormat {
    let section_strs = split_sections(format);
    let sections: Vec<FormatSection> = section_strs
        .iter()
        .map(|s| {
            let mut tokens = tokenize(s);
            resolve_minutes(&mut tokens);
            resolve_12hour(&mut tokens);
            let is_date_time = tokens.iter().any(|t| {
                matches!(
                    t,
                    FormatToken::Year(_)
                        | FormatToken::Month(_)
                        | FormatToken::Day(_)
                        | FormatToken::Hour(_, _)
                        | FormatToken::Minute(_)
                        | FormatToken::Second(_)
                        | FormatToken::AmPm(_)
                        | FormatToken::ElapsedHours
                        | FormatToken::ElapsedMinutes
                        | FormatToken::ElapsedSeconds
                )
            });
            let tokens_condition = tokens.iter().find_map(|t| match t {
                FormatToken::ColorCode(text) => Condition::of(text),
                _ => None,
            });
            let has_fraction = tokens
                .iter()
                .any(|t| matches!(t, FormatToken::FractionSlash));

            // In date/time formats, commas between non-digit tokens are literals, not separators
            if is_date_time {
                for token in tokens.iter_mut() {
                    if matches!(token, FormatToken::ThousandsSep) {
                        *token = FormatToken::LiteralChar(',');
                    }
                }
                resolve_second_decimals(&mut tokens);
            }

            FormatSection {
                tokens,
                is_date_time,
                has_fraction,
                condition: tokens_condition,
            }
        })
        .collect();
    ParsedFormat { sections }
}

fn split_sections(format: &str) -> Vec<String> {
    let mut sections = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut in_brackets = false;
    let chars: Vec<char> = format.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '"' && !in_brackets {
            in_quotes = !in_quotes;
            current.push(c);
        } else if c == '[' && !in_quotes {
            in_brackets = true;
            current.push(c);
        } else if c == ']' && !in_quotes {
            in_brackets = false;
            current.push(c);
        } else if c == ';' && !in_quotes && !in_brackets {
            sections.push(current.clone());
            current.clear();
        } else {
            current.push(c);
        }
        i += 1;
    }
    sections.push(current);
    sections
}

fn tokenize(section: &str) -> Vec<FormatToken> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = section.chars().collect();
    let len = chars.len();
    let mut i = 0;

    while i < len {
        let c = chars[i];
        match c {
            '"' => {
                i += 1;
                let mut text = String::new();
                while i < len && chars[i] != '"' {
                    text.push(chars[i]);
                    i += 1;
                }
                if i < len {
                    i += 1;
                }
                tokens.push(FormatToken::LiteralText(text));
            }
            '\\' => {
                i += 1;
                if i < len {
                    tokens.push(FormatToken::LiteralChar(chars[i]));
                    i += 1;
                }
            }
            '[' => {
                i += 1;
                let mut content = String::new();
                while i < len && chars[i] != ']' {
                    content.push(chars[i]);
                    i += 1;
                }
                if i < len {
                    i += 1;
                }
                let lower = content.to_lowercase();
                if lower == "h" || lower == "hh" {
                    tokens.push(FormatToken::ElapsedHours);
                } else if lower == "m" || lower == "mm" {
                    tokens.push(FormatToken::ElapsedMinutes);
                } else if lower == "s" || lower == "ss" {
                    tokens.push(FormatToken::ElapsedSeconds);
                } else if let Some(rest) = content.strip_prefix('$') {
                    // `[$SYMBOL-LCID]`, `[$SYMBOL]` or a bare `[$-LCID]`.
                    // Everything up to the first `-` is the symbol; a leading
                    // `-` means the code carries a locale id and no symbol.
                    let symbol = rest.split('-').next().unwrap_or_default();
                    if !symbol.is_empty() {
                        tokens.push(FormatToken::CurrencyPrefix(symbol.to_string()));
                    }
                    let language = rest.split_once('-').and_then(|(_, id)| named_in_format(id));
                    tokens.extend(language.map(FormatToken::Language));
                } else {
                    tokens.push(FormatToken::ColorCode(content));
                }
            }
            'y' | 'Y' => {
                let mut count = 0;
                while i < len && (chars[i] == 'y' || chars[i] == 'Y') {
                    count += 1;
                    i += 1;
                }
                tokens.push(FormatToken::Year(if count >= 4 { 4 } else { 2 }));
            }
            'm' | 'M' => {
                let mut count = 0;
                while i < len && (chars[i] == 'm' || chars[i] == 'M') {
                    count += 1;
                    i += 1;
                }
                tokens.push(FormatToken::Month(count.min(5)));
            }
            'd' | 'D' => {
                let mut count = 0;
                while i < len && (chars[i] == 'd' || chars[i] == 'D') {
                    count += 1;
                    i += 1;
                }
                tokens.push(FormatToken::Day(count.min(4)));
            }
            'h' | 'H' => {
                let mut count = 0;
                while i < len && (chars[i] == 'h' || chars[i] == 'H') {
                    count += 1;
                    i += 1;
                }
                tokens.push(FormatToken::Hour(count.min(2), false));
            }
            's' | 'S' => {
                let mut count = 0;
                while i < len && (chars[i] == 's' || chars[i] == 'S') {
                    count += 1;
                    i += 1;
                }
                tokens.push(FormatToken::Second(count.min(2)));
            }
            'A' | 'a' => {
                let remaining: String = chars[i..].iter().collect();
                if remaining.starts_with("AM/PM") || remaining.starts_with("am/pm") {
                    let matched: String = chars[i..i + 5].iter().collect();
                    tokens.push(FormatToken::AmPm(matched));
                    i += 5;
                } else if remaining.starts_with("A/P") || remaining.starts_with("a/p") {
                    let matched: String = chars[i..i + 3].iter().collect();
                    tokens.push(FormatToken::AmPm(matched));
                    i += 3;
                } else {
                    tokens.push(FormatToken::LiteralChar(c));
                    i += 1;
                }
            }
            '0' => {
                tokens.push(FormatToken::Zero);
                i += 1;
            }
            '#' => {
                tokens.push(FormatToken::Hash);
                i += 1;
            }
            '?' => {
                tokens.push(FormatToken::Question);
                i += 1;
            }
            '.' => {
                tokens.push(FormatToken::DecimalPoint);
                i += 1;
            }
            ',' => {
                tokens.push(FormatToken::ThousandsSep);
                i += 1;
            }
            '%' => {
                tokens.push(FormatToken::Percent);
                i += 1;
            }
            'E' | 'e' => {
                if i + 1 < len && (chars[i + 1] == '+' || chars[i + 1] == '-') {
                    let is_plus = chars[i + 1] == '+';
                    i += 2;
                    let mut zero_count = 0;
                    while i < len && chars[i] == '0' {
                        zero_count += 1;
                        i += 1;
                    }
                    if zero_count > 0 {
                        tokens.push(FormatToken::Exponent(is_plus, zero_count));
                    } else {
                        tokens.push(FormatToken::LiteralChar('E'));
                    }
                } else {
                    tokens.push(FormatToken::LiteralChar(c));
                    i += 1;
                }
            }
            '/' => {
                let has_num_before = tokens.iter().rev().any(|t| {
                    matches!(
                        t,
                        FormatToken::Zero | FormatToken::Hash | FormatToken::Question
                    )
                });
                let has_num_after = i + 1 < len
                    && (chars[i + 1] == '?'
                        || chars[i + 1] == '#'
                        || chars[i + 1] == '0'
                        || chars[i + 1].is_ascii_digit());
                if has_num_before && has_num_after {
                    tokens.push(FormatToken::FractionSlash);
                } else {
                    tokens.push(FormatToken::LiteralChar(c));
                }
                i += 1;
            }
            '@' => {
                tokens.push(FormatToken::AtSign);
                i += 1;
            }
            '*' => {
                i += 1;
                if i < len {
                    tokens.push(FormatToken::Asterisk(chars[i]));
                    i += 1;
                }
            }
            '_' => {
                i += 1;
                if i < len {
                    tokens.push(FormatToken::Underscore(chars[i]));
                    i += 1;
                }
            }
            '$' | '£' | '¥' | '€' | '-' | '+' | '(' | ')' | ' ' | ':' => {
                tokens.push(FormatToken::LiteralChar(c));
                i += 1;
            }
            _ => {
                tokens.push(FormatToken::LiteralChar(c));
                i += 1;
            }
        }
    }

    // Resolve commas: determine which are thousands separators and which are scale commas
    resolve_commas(&mut tokens);
    tokens
}

fn resolve_commas(tokens: &mut [FormatToken]) {
    let first_digit_idx = tokens.iter().position(|t| {
        matches!(
            t,
            FormatToken::Zero | FormatToken::Hash | FormatToken::Question
        )
    });

    let decimal_pos = tokens
        .iter()
        .position(|t| matches!(t, FormatToken::DecimalPoint));

    let Some(first) = first_digit_idx else {
        // No digit placeholders — all commas become literals
        for token in tokens.iter_mut() {
            if matches!(token, FormatToken::ThousandsSep) {
                *token = FormatToken::LiteralChar(',');
            }
        }
        return;
    };
    let int_end = decimal_pos.unwrap_or(tokens.len());

    for i in 0..tokens.len() {
        if matches!(tokens[i], FormatToken::ThousandsSep) {
            let is_scale = i > int_end
                && tokens[i + 1..].iter().all(|t| {
                    !matches!(
                        t,
                        FormatToken::Zero | FormatToken::Hash | FormatToken::Question
                    )
                })
                && matches!(
                    tokens[i - 1],
                    FormatToken::Zero
                        | FormatToken::Hash
                        | FormatToken::Question
                        | FormatToken::ScaleComma
                );
            if is_scale {
                tokens[i] = FormatToken::ScaleComma;
            } else if i < first || i >= int_end {
                // Outside integer digit range — literal
                tokens[i] = FormatToken::LiteralChar(',');
            } else {
                // Check if there's a digit placeholder after this comma (in the integer part)
                let has_digit_after = tokens[i + 1..int_end].iter().any(|t| {
                    matches!(
                        t,
                        FormatToken::Zero | FormatToken::Hash | FormatToken::Question
                    )
                });
                if has_digit_after {
                    // Thousands separator — keep as is
                } else {
                    // Trailing comma — scale comma (divide by 1000)
                    tokens[i] = FormatToken::ScaleComma;
                }
            }
        }
    }
}

fn resolve_minutes(tokens: &mut [FormatToken]) {
    let len = tokens.len();
    for i in 0..len {
        if let FormatToken::Month(n) = tokens[i] {
            if n <= 2 {
                // Check if preceded by Hour/ElapsedHours (ignoring ':', spaces, and literal text)
                let mut found = false;
                if i > 0 {
                    let mut j = i - 1;
                    loop {
                        match &tokens[j] {
                            FormatToken::LiteralChar(':')
                            | FormatToken::LiteralChar(' ')
                            | FormatToken::LiteralText(_) => {}
                            FormatToken::Hour(_, _) | FormatToken::ElapsedHours => {
                                found = true;
                                break;
                            }
                            _ => break,
                        }
                        if j == 0 {
                            break;
                        }
                        j -= 1;
                    }
                }
                // Check if followed by Second/ElapsedSeconds (ignoring ':', spaces, and literal text)
                if !found {
                    let mut j = i + 1;
                    while j < len {
                        match &tokens[j] {
                            FormatToken::LiteralChar(':')
                            | FormatToken::LiteralChar(' ')
                            | FormatToken::LiteralText(_) => {
                                j += 1;
                            }
                            FormatToken::Second(_) | FormatToken::ElapsedSeconds => {
                                found = true;
                                break;
                            }
                            _ => break,
                        }
                    }
                }
                if found {
                    tokens[i] = FormatToken::Minute(n);
                }
            }
        }
    }
}

/// In a date, `.00` after the seconds is their decimals, and any other point is written as it is.
fn resolve_second_decimals(tokens: &mut Vec<FormatToken>) {
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i] == FormatToken::DecimalPoint {
            let is_after_seconds = i > 0
                && matches!(
                    tokens[i - 1],
                    FormatToken::Second(_) | FormatToken::ElapsedSeconds
                );
            let zeros = tokens[i + 1..]
                .iter()
                .take_while(|t| **t == FormatToken::Zero)
                .count();
            if is_after_seconds && zeros > 0 {
                tokens.splice(i..=i + zeros, [FormatToken::SecondDecimals(zeros)]);
            } else {
                tokens[i] = FormatToken::LiteralChar('.');
            }
        }
        i += 1;
    }
}

fn resolve_12hour(tokens: &mut [FormatToken]) {
    let has_ampm = tokens.iter().any(|t| matches!(t, FormatToken::AmPm(_)));
    if has_ampm {
        for token in tokens.iter_mut() {
            if let FormatToken::Hour(n, _) = token {
                *token = FormatToken::Hour(*n, true);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Number formatting
// ---------------------------------------------------------------------------

/// The text of a number in a section, and whether all of its digits are 0.
fn format_number_section(
    value: f64,
    section: &FormatSection,
    value_format: &ValueFormat,
) -> Result<(String, bool), Box<dyn Error + Send + Sync>> {
    let is_digit = |t: &FormatToken| {
        matches!(
            t,
            FormatToken::Zero | FormatToken::Hash | FormatToken::Question
        )
    };
    let count = |token: &FormatToken| section.tokens.iter().filter(|t| *t == token).count();

    // Check for @ (text placeholder) mixed with number formats
    if count(&FormatToken::AtSign) > 0 {
        let value_str =
            crate::number_text::general(value).replace('.', &value_format.decimal_separator);
        let mut result = String::new();
        for token in &section.tokens {
            match token {
                FormatToken::AtSign => result.push_str(&value_str),
                FormatToken::LiteralText(text) => result.push_str(text),
                FormatToken::LiteralChar(ch) => result.push(*ch),
                _ => {}
            }
        }
        return Ok((result, false));
    }

    if section.has_fraction {
        return format_fraction(value, section, value_format).map(|text| (text, false));
    }

    if section
        .tokens
        .iter()
        .any(|t| matches!(t, FormatToken::Exponent(_, _)))
    {
        return format_scientific(value, section, value_format).map(|text| (text, false));
    }

    let point = section
        .tokens
        .iter()
        .position(|t| matches!(t, FormatToken::DecimalPoint))
        .unwrap_or(section.tokens.len());
    let (before, after) = section.tokens.split_at(point);
    let before_places = before.iter().filter(|t| is_digit(t)).count();
    let after_places: Vec<&FormatToken> = after.iter().filter(|t| is_digit(t)).collect();
    let has_thousands = before.contains(&FormatToken::ThousandsSep);

    // Each `%` is two places to the left, and each comma at the end three to the right.
    let power =
        2 * count(&FormatToken::Percent) as i32 - 3 * count(&FormatToken::ScaleComma) as i32;
    let (whole, decimals) = crate::number_text::rounded(value, power, after_places.len());
    let whole: Vec<char> = whole.chars().collect();
    let decimals: Vec<char> = decimals.chars().collect();
    // The decimals that show: up to the last one that isn't 0, or has a `0` in the format.
    let shown_decimals = (0..decimals.len())
        .rev()
        .find(|at| decimals[*at] != '0' || *after_places[*at] == FormatToken::Zero)
        .map_or(0, |last| last + 1);
    let has_places = before_places + after_places.len() > 0;
    let is_zero = has_places && whole.is_empty() && decimals.iter().all(|digit| *digit == '0');

    // The digits before the point for the places from `from` (counted from the point) to the end.
    let separator = &value_format.thousands_separator;
    let digits = |from: usize, to: usize, token: Option<&FormatToken>| {
        let mut text = String::new();
        for place in (to..=from).rev() {
            let is_pad = place >= whole.len();
            match (is_pad, token) {
                (false, _) => text.push(whole[whole.len() - 1 - place]),
                (true, Some(FormatToken::Zero)) => text.push('0'),
                (true, Some(FormatToken::Question)) => text.push(' '),
                _ => continue,
            }
            if has_thousands && place > 0 && place % 3 == 0 {
                let is_blank = is_pad && token == Some(&FormatToken::Question);
                text.push_str(if is_blank { " " } else { separator });
            }
        }
        text
    };

    let locale = value_format.locale();
    let mut result = String::new();
    if value < 0.0 {
        result.push_str(locale.numbers.minus_sign);
    }
    let (mut whole_place, mut decimal_place) = (before_places, 0);
    for (index, token) in section.tokens.iter().enumerate() {
        match token {
            FormatToken::Zero | FormatToken::Hash | FormatToken::Question if index < point => {
                whole_place -= 1;
                // The first place takes all the digits there is no other place for.
                let is_first = whole_place + 1 == before_places;
                let from = if is_first {
                    whole_place.max(whole.len().saturating_sub(1))
                } else {
                    whole_place
                };
                result.push_str(&digits(from, whole_place, Some(token)));
            }
            FormatToken::Zero | FormatToken::Hash | FormatToken::Question => {
                if decimal_place < shown_decimals {
                    result.push(decimals[decimal_place]);
                } else if *token == FormatToken::Question {
                    result.push(' ');
                }
                decimal_place += 1;
            }
            FormatToken::DecimalPoint if index == point => {
                if before_places == 0 && !whole.is_empty() {
                    result.push_str(&digits(whole.len() - 1, 0, None));
                }
                result.push_str(&value_format.decimal_separator);
            }
            FormatToken::Percent => result.push_str(locale.numbers.percent_sign),
            FormatToken::LiteralText(text) => result.push_str(text),
            FormatToken::LiteralChar(ch) => result.push(*ch),
            FormatToken::CurrencyPrefix(symbol) => result.push_str(symbol),
            FormatToken::Underscore(_) => result.push(' '),
            _ => {}
        }
    }

    Ok((result, is_zero))
}

fn format_scientific(
    value: f64,
    section: &FormatSection,
    value_format: &ValueFormat,
) -> Result<String, Box<dyn Error + Send + Sync>> {
    let (is_plus, exp_zeros) = section
        .tokens
        .iter()
        .find_map(|t| {
            if let FormatToken::Exponent(p, z) = t {
                Some((*p, *z))
            } else {
                None
            }
        })
        .unwrap_or((true, 2));

    let decimal_pos = section
        .tokens
        .iter()
        .position(|t| matches!(t, FormatToken::DecimalPoint));
    let exp_pos = section
        .tokens
        .iter()
        .position(|t| matches!(t, FormatToken::Exponent(_, _)));
    let dec_places = if let (Some(dp), Some(ep)) = (decimal_pos, exp_pos) {
        section.tokens[dp + 1..ep]
            .iter()
            .filter(|t| matches!(t, FormatToken::Zero | FormatToken::Hash))
            .count()
    } else {
        0
    };

    let abs_value = value.abs();
    let (mantissa, exponent) = if abs_value == 0.0 {
        (0.0, 0i32)
    } else {
        let exp = crate::portable_math::log10(abs_value).floor() as i32;
        let man = abs_value / 10f64.powi(exp);
        // 9.995 in `0.00E+00` is 1.00E+01.
        if crate::number_text::rounded(man, 0, dec_places).0.len() > 1 {
            (1.0, exp + 1)
        } else {
            (man, exp)
        }
    };

    let locale = value_format.locale();
    let (whole, decimals) = crate::number_text::rounded(mantissa, 0, dec_places);
    let whole = if whole.is_empty() {
        "0".to_string()
    } else {
        whole
    };
    let mantissa_str = if decimals.is_empty() {
        whole
    } else {
        format!("{whole}.{decimals}")
    };
    let exp_sign = if exponent >= 0 {
        if is_plus {
            locale.numbers.plus_sign
        } else {
            ""
        }
    } else {
        locale.numbers.minus_sign
    };
    let exp_str = format!("{:0>width$}", exponent.abs(), width = exp_zeros);

    let mut result = String::new();
    if value < 0.0 {
        result.push_str(locale.numbers.minus_sign);
    }
    write!(
        result,
        "{}{}{}{}",
        mantissa_str, locale.numbers.exponential, exp_sign, exp_str
    )?;
    if value_format.decimal_separator != "." {
        result = result.replace('.', &value_format.decimal_separator);
    }
    Ok(result)
}

fn format_fraction(
    value: f64,
    section: &FormatSection,
    _value_format: &ValueFormat,
) -> Result<String, Box<dyn Error + Send + Sync>> {
    let is_negative = value < 0.0;
    let abs_value = value.abs();

    let slash_pos = section
        .tokens
        .iter()
        .position(|t| matches!(t, FormatToken::FractionSlash))
        .ok_or("Fraction format section has no '/' placeholder")?;

    // Count numerator placeholders (? or # or 0 immediately before the slash)
    let num_placeholders: Vec<&FormatToken> = section.tokens[..slash_pos]
        .iter()
        .rev()
        .take_while(|t| {
            matches!(
                t,
                FormatToken::Zero | FormatToken::Hash | FormatToken::Question
            )
        })
        .collect();
    let num_width = num_placeholders.len();

    // Find the start position of the numerator placeholders
    let num_start_pos = slash_pos - num_width;

    // Check if there are whole number placeholders before the numerator
    let has_whole = num_start_pos > 0
        && section.tokens[..num_start_pos].iter().any(|t| {
            matches!(
                t,
                FormatToken::Hash | FormatToken::Zero | FormatToken::Question
            )
        });

    let whole = if has_whole {
        abs_value.floor() as i64
    } else {
        0
    };
    let frac = if has_whole {
        abs_value - whole as f64
    } else {
        abs_value
    };

    // Determine the denominator format (after the slash)
    let after_slash = &section.tokens[slash_pos + 1..];

    // Check if denominator contains fixed digits.
    // In the format "??/100", the tokenizer produces LiteralChar('1'), Zero, Zero
    // because '0' is always tokenized as FormatToken::Zero.
    // First, check if we have any literal digit chars — if so, treat all
    // subsequent Zero tokens as part of the fixed denominator number.
    let has_literal_digit_after_slash = after_slash
        .iter()
        .any(|t| matches!(t, FormatToken::LiteralChar(c) if c.is_ascii_digit()));

    let mut fixed_denom_str = String::new();
    let mut denom_placeholder_count = 0;
    for t in after_slash {
        match t {
            FormatToken::LiteralChar(c) if c.is_ascii_digit() => {
                fixed_denom_str.push(*c);
            }
            FormatToken::Zero if has_literal_digit_after_slash => {
                // In fixed denominator context, '0' is part of the number
                fixed_denom_str.push('0');
            }
            FormatToken::Zero | FormatToken::Hash | FormatToken::Question
                if !has_literal_digit_after_slash =>
            {
                denom_placeholder_count += 1;
            }
            _ => break,
        }
    }

    let denom_width = if !fixed_denom_str.is_empty() {
        fixed_denom_str.len()
    } else {
        denom_placeholder_count
    };

    let (numerator, denominator) = if !fixed_denom_str.is_empty() {
        let denom: i64 = fixed_denom_str.parse().unwrap_or(1);
        let num = (frac * denom as f64).round() as i64;
        (num, denom)
    } else {
        let max_denom = 10i64.pow(denom_placeholder_count.max(1) as u32) - 1;
        best_fraction(frac, max_denom)
    };
    if numerator >= i64::from(i32::MAX) {
        return Err("the fraction is too long".into());
    }
    // 2.999 in `# ?/?` is 3.
    let (whole, numerator) = if has_whole && numerator == denominator {
        (whole + 1, 0)
    } else {
        (whole, numerator)
    };
    let has_zero = |tokens: &[FormatToken]| tokens.iter().any(|t| matches!(t, FormatToken::Zero));
    let shows_no_fraction = numerator == 0 && !has_zero(&section.tokens[num_start_pos..slash_pos]);

    let mut result = String::new();
    if is_negative && (has_whole || numerator != 0) {
        result.push('-');
    }

    // Emit any leading literal tokens before the first placeholder
    let first_placeholder_pos = section
        .tokens
        .iter()
        .position(|t| {
            matches!(
                t,
                FormatToken::Zero
                    | FormatToken::Hash
                    | FormatToken::Question
                    | FormatToken::FractionSlash
            )
        })
        .unwrap_or(0);

    for token in &section.tokens[..first_placeholder_pos] {
        match token {
            FormatToken::LiteralChar(ch) => result.push(*ch),
            FormatToken::LiteralText(text) => result.push_str(text),
            FormatToken::ColorCode(_) | FormatToken::Asterisk(_) => {}
            FormatToken::Underscore(_) => result.push(' '),
            _ => {}
        }
    }

    if has_whole {
        if whole > 0 || numerator == 0 || has_zero(&section.tokens[..num_start_pos]) {
            write!(result, "{}", whole)?;
        }

        if shows_no_fraction {
            // Whole number only — pad to fill the fraction space
            // Space between whole and fraction + numerator width + "/" + denominator width
            let sep_width = 1; // the space between whole and fraction
            let frac_width = num_width + 1 + denom_width;
            let total_pad = sep_width + frac_width;
            for _ in 0..total_pad {
                result.push(' ');
            }
        } else {
            // Emit the separator between whole and numerator
            // Walk tokens between whole placeholders and numerator to find literal separators
            let whole_end = section.tokens[..num_start_pos]
                .iter()
                .rposition(|t| {
                    matches!(
                        t,
                        FormatToken::Hash | FormatToken::Zero | FormatToken::Question
                    )
                })
                .map(|p| p + 1)
                .unwrap_or(0);

            for token in &section.tokens[whole_end..num_start_pos] {
                match token {
                    FormatToken::LiteralChar(ch) => result.push(*ch),
                    FormatToken::LiteralText(text) => result.push_str(text),
                    _ => {}
                }
            }

            let num_str = format!("{:>width$}", numerator, width = num_width);
            let denom_display = if !fixed_denom_str.is_empty() {
                fixed_denom_str.clone()
            } else {
                format!("{:<width$}", denominator, width = denom_width)
            };
            write!(result, "{}/{}", num_str, denom_display)?;
        }
    } else {
        // No whole part — just numerator/denominator
        let num_str = format!("{:>width$}", numerator, width = num_width);
        let denom_display = if !fixed_denom_str.is_empty() {
            fixed_denom_str.clone()
        } else {
            format!("{:<width$}", denominator, width = denom_width)
        };
        write!(result, "{}/{}", num_str, denom_display)?;
    }

    Ok(result)
}

/// The fraction Excel shows: the last one of the number's continued fraction with a denominator up to
/// `max_denom`. Excel doesn't allow for the errors of its arithmetic, so 0.9 in `?/?` is 8/9.
fn best_fraction(frac: f64, max_denom: i64) -> (i64, i64) {
    let (mut last, mut now) = ((0i64, 1i64), (1i64, 0i64));
    let mut rest = frac;
    loop {
        let whole = rest.floor();
        if now.1 > 0 && whole > max_denom as f64 {
            return now;
        }
        let found = (whole as i64 * now.0 + last.0, whole as i64 * now.1 + last.1);
        if found.1 > max_denom {
            return now;
        }
        (last, now) = (now, found);
        rest -= whole;
        if rest == 0.0 {
            return now;
        }
        rest = 1.0 / rest;
    }
}

// ---------------------------------------------------------------------------
// Date/time formatting
// ---------------------------------------------------------------------------

fn format_date_time_section(
    excel_serial: f64,
    section: &FormatSection,
    value_format: &ValueFormat,
) -> Result<String, Box<dyn Error + Send + Sync>> {
    // Excel has no dates below 0 or after the year 9999.
    if !(0.0..2_958_466.0).contains(&excel_serial) {
        return Err("there is no such date".into());
    }
    // To the nearest second, or the last of its decimals, as Excel writes it: 23:59:59.7 is the
    // next day.
    let decimals = section.tokens.iter().find_map(|token| match token {
        FormatToken::SecondDecimals(decimals) => Some((*decimals).min(3) as i32),
        _ => None,
    });
    let parts = 10_f64.powi(decimals.unwrap_or(0));
    let ticks = (excel_serial * 86400.0 * parts).round();
    let decimals_of_second = (ticks % parts) / parts;
    let excel_serial = (ticks / parts).floor() / 86400.0;

    // Unconditional: serials always reach here in the 1900 system, because a 1904
    // workbook is rebased as it is loaded.
    let dates = value_format.date_semantics();
    let dt = excel_to_date_time(excel_serial, dates)?;
    let (year, month, day, weekday) = if excel_serial < 1.0 {
        // Excel serial 0 = January 0, 1900.
        (1900i32, 1u32, 0u32, chrono::Weekday::Sat)
    } else if excel_serial < 61.0 && dates.lotus_1900_bug {
        // Excel has a 29 February 1900, and the days before it are one weekday off.
        if excel_serial < 60.0 {
            (dt.year(), dt.month(), dt.day(), dt.weekday().pred())
        } else {
            (1900, 2, 29, chrono::Weekday::Wed)
        }
    } else {
        (dt.year(), dt.month(), dt.day(), dt.weekday())
    };

    // Extract time from fractional part directly (more reliable than DateTime for edge cases)
    let frac = excel_serial.fract().abs();
    let total_seconds_of_day = (frac * 86400.0).round() as u32;
    let hour24 = total_seconds_of_day / 3600;
    let minute = (total_seconds_of_day % 3600) / 60;
    let second = total_seconds_of_day % 60;

    let language = section.tokens.iter().find_map(|token| match token {
        FormatToken::Language(locale) => Some(*locale),
        _ => None,
    });
    let locale = language.unwrap_or_else(|| value_format.locale());

    // Check for AM/PM
    let has_ampm = section
        .tokens
        .iter()
        .any(|t| matches!(t, FormatToken::AmPm(_)));
    let (hour_display, am_pm): (u32, std::borrow::Cow<'_, str>) = if has_ampm {
        let h = if hour24 == 0 {
            12
        } else if hour24 > 12 {
            hour24 - 12
        } else {
            hour24
        };
        let period = am_pm_marker(locale, hour24 < 12);
        (h, period)
    } else {
        (hour24, std::borrow::Cow::Borrowed(""))
    };

    // Less than a second, for whole hours a float holds as a little less.
    const ROUNDING: f64 = 1e-5;
    let mut result = String::new();

    for token in &section.tokens {
        match token {
            FormatToken::Year(2) => write!(result, "{:02}", year % 100)?,
            FormatToken::Year(_) => write!(result, "{:04}", year)?,
            FormatToken::Month(1) => write!(result, "{}", month)?,
            FormatToken::Month(2) => write!(result, "{:02}", month)?,
            FormatToken::Month(3) => result.push_str(month_abbrev(locale, month)),
            FormatToken::Month(4) => result.push_str(month_name(locale, month)),
            FormatToken::Month(5) => result.push_str(month_letter(locale, month)),
            FormatToken::Month(_) => write!(result, "{:02}", month)?,
            FormatToken::Day(1) => write!(result, "{}", day)?,
            FormatToken::Day(2) => write!(result, "{:02}", day)?,
            FormatToken::Day(3) => result.push_str(weekday_abbrev(locale, weekday)),
            FormatToken::Day(4) => result.push_str(weekday_name(locale, weekday)),
            FormatToken::Day(_) => write!(result, "{:02}", day)?,
            FormatToken::Hour(1, true) => write!(result, "{}", hour_display)?,
            FormatToken::Hour(_, true) => write!(result, "{:02}", hour_display)?,
            FormatToken::Hour(1, false) => write!(result, "{}", hour24)?,
            FormatToken::Hour(_, false) => write!(result, "{:02}", hour24)?,
            FormatToken::Minute(1) => write!(result, "{}", minute)?,
            FormatToken::Minute(_) => write!(result, "{:02}", minute)?,
            FormatToken::Second(1) => write!(result, "{}", second)?,
            FormatToken::Second(_) => write!(result, "{:02}", second)?,
            FormatToken::SecondDecimals(count) => {
                let decimals = format!("{decimals_of_second:.count$}");
                result.push_str(&value_format.decimal_separator);
                result.push_str(&decimals[2..]);
            }
            FormatToken::AmPm(_) => {
                // Excel ignores the case the format code was written in and
                // emits the locale's own markers, so `am/pm` under an English
                // format still gives `AM`.
                result.push_str(&am_pm);
            }
            FormatToken::ElapsedHours => {
                let total_hours = (excel_serial * 24.0 + ROUNDING).floor() as i64;
                write!(result, "{}", total_hours)?;
            }
            FormatToken::ElapsedMinutes => {
                let total_minutes = (excel_serial * 1440.0 + ROUNDING).floor() as i64;
                write!(result, "{}", total_minutes)?;
            }
            FormatToken::ElapsedSeconds => {
                let total_seconds = (excel_serial * 86400.0 + ROUNDING).floor() as i64;
                write!(result, "{}", total_seconds)?;
            }
            FormatToken::LiteralText(text) => result.push_str(text),
            FormatToken::LiteralChar(':') => {
                // A format code always stores `:`; Excel substitutes the
                // locale's time separator when it renders.
                result.push_str(locale.numbers.time_separator);
            }
            FormatToken::LiteralChar(ch) => result.push(*ch),
            FormatToken::CurrencyPrefix(symbol) => result.push_str(symbol),
            FormatToken::ColorCode(_) | FormatToken::Asterisk(_) => {}
            FormatToken::Underscore(_) => result.push(' '),
            _ => {}
        }
    }

    Ok(result)
}

/// The AM or PM marker for `locale`.
///
/// CLDR presents the Latin-script markers in lower case (`am`, `pm`) but Excel
/// takes them from Windows, which upper-cases them — a British Excel renders
/// `TEXT(t, "h:mm AM/PM")` as `2:30 PM`, not `2:30 pm`. Scripts with their own
/// markers are left exactly as CLDR gives them, so Japanese still reads 午後 and
/// Arabic م.
fn am_pm_marker(locale: &'static Locale, is_am: bool) -> std::borrow::Cow<'static, str> {
    let marker = if is_am {
        locale.dates.am_pm[0]
    } else {
        locale.dates.am_pm[1]
    };
    if marker.is_ascii() {
        std::borrow::Cow::Owned(marker.to_ascii_uppercase())
    } else {
        std::borrow::Cow::Borrowed(marker)
    }
}

/// Excel `mmm`. Out-of-range months cannot arrive from `chrono`, but the
/// crate denies indexing panics, so they degrade rather than abort.
fn month_abbrev(locale: &'static Locale, m: u32) -> &'static str {
    locale
        .dates
        .months_short
        .get((m as usize).wrapping_sub(1))
        .copied()
        .unwrap_or("???")
}

/// Excel `mmmm`.
fn month_name(locale: &'static Locale, m: u32) -> &'static str {
    locale
        .dates
        .months
        .get((m as usize).wrapping_sub(1))
        .copied()
        .unwrap_or("???")
}

/// Excel `mmmmm` — the single-letter month. Not simply the first character of
/// the full name: CLDR gives Japanese and Chinese a digit here, and several
/// locales disambiguate months that would otherwise share a letter.
fn month_letter(locale: &'static Locale, m: u32) -> &'static str {
    locale
        .dates
        .months_letter
        .get((m as usize).wrapping_sub(1))
        .copied()
        .unwrap_or("?")
}

/// Excel `ddd`. `day_names_short` is Sunday-first, as CLDR orders it.
fn weekday_abbrev(locale: &'static Locale, wd: Weekday) -> &'static str {
    locale
        .dates
        .day_names_short
        .get(wd.num_days_from_sunday() as usize)
        .copied()
        .unwrap_or("???")
}

/// Excel `dddd`.
fn weekday_name(locale: &'static Locale, wd: Weekday) -> &'static str {
    locale
        .dates
        .day_names
        .get(wd.num_days_from_sunday() as usize)
        .copied()
        .unwrap_or("???")
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    // Literals such as 3.14159 and 1.41421 are Excel-visible values under test,
    // not stand-ins for std::f64::consts.
    #![allow(clippy::approx_constant)]
    use super::*;

    fn vf() -> ValueFormat {
        ValueFormat {
            use_excel_rounding: true,
            ..Default::default()
        }
    }

    #[test]
    fn test_basic_decimal() {
        assert_eq!(format_value(123.45, "0.00", &vf()).unwrap(), "123.45");
        assert_eq!(format_value(123.4, "0.00", &vf()).unwrap(), "123.40");
        assert_eq!(format_value(0.5, "0.00", &vf()).unwrap(), "0.50");
    }

    #[test]
    fn test_rounding() {
        assert_eq!(format_value(999.999, "0.00", &vf()).unwrap(), "1000.00");
        assert_eq!(format_value(1.999, "0.00", &vf()).unwrap(), "2.00");
        assert_eq!(format_value(1.995, "0.00", &vf()).unwrap(), "2.00");
        assert_eq!(
            format_value(6789.83945, "#,##0.00", &vf()).unwrap(),
            "6,789.84"
        );
    }

    #[test]
    fn test_thousands() {
        assert_eq!(format_value(1234.0, "#,##0", &vf()).unwrap(), "1,234");
        assert_eq!(
            format_value(1234567.89, "#,##0.00", &vf()).unwrap(),
            "1,234,567.89"
        );
    }

    #[test]
    fn test_currency() {
        assert_eq!(
            format_value(1234.5678, "$#,##0.00", &vf()).unwrap(),
            "$1,234.57"
        );
    }

    #[test]
    fn test_percentage() {
        assert_eq!(format_value(0.456, "0.0%", &vf()).unwrap(), "45.6%");
        assert_eq!(format_value(0.1575, "0.0%", &vf()).unwrap(), "15.8%");
    }

    #[test]
    fn test_multi_section() {
        assert_eq!(
            format_value(-100.0, "#,##0;(#,##0)", &vf()).unwrap(),
            "(100)"
        );
        assert_eq!(format_value(100.0, "#,##0;(#,##0)", &vf()).unwrap(), "100");
        assert_eq!(
            format_value(0.0, "#,##0;(#,##0);\"Zero\"", &vf()).unwrap(),
            "Zero"
        );
    }

    #[test]
    fn test_date_weekday() {
        // 45658 = Jan 1, 2025 = Wednesday
        assert_eq!(format_value(45658.0, "dddd", &vf()).unwrap(), "Wednesday");
        assert_eq!(format_value(45658.0, "ddd", &vf()).unwrap(), "Wed");
    }

    #[test]
    fn test_date_short() {
        assert_eq!(format_value(45658.0, "m/d/yy", &vf()).unwrap(), "1/1/25");
        assert_eq!(
            format_value(45658.0, "mmmm d, yyyy", &vf()).unwrap(),
            "January 1, 2025"
        );
    }

    /// Excel's TEXT of 2024-01-31 23:59:59.7, and of times that round up.
    /// Excel's `TEXT` of each.
    #[test]
    fn seconds_can_have_decimals() {
        for (value, format, text) in [
            (45000.123456, "hh:mm:ss.000", "02:57:46.598"),
            (45000.123456, "ss.00", "46.60"),
            (45000.123456, "mm:ss.0", "57:46.6"),
            (45000.123456, "[ss].00", "3888010666.60"),
            (45000.999999999, "hh:mm:ss.0", "00:00:00.0"),
            (45000.0, "dd.mm.yyyy", "15.03.2023"),
        ] {
            assert_eq!(
                format_value(value, format, &vf()).unwrap(),
                text,
                "{format}"
            );
        }
    }

    #[test]
    fn dates_round_to_the_second() {
        for (value, format, expected) in [
            (45_322.999_997, "yyyy-mm-dd hh:mm:ss", "2024-02-01 00:00:00"),
            (45_322.999_997, "dddd d mmm", "Thursday 1 Feb"),
            (45_322.999_9, "yyyy-mm-dd hh:mm", "2024-01-31 23:59"),
            (1.999_999_9, "[h]:mm:ss", "48:00:00"),
            (0.5 + 0.3 / 86_400.0, "[s]", "43200"),
        ] {
            assert_eq!(format_value(value, format, &vf()).unwrap(), expected);
        }
    }

    #[test]
    fn test_time_ampm() {
        // 0.75 = 18:00
        assert_eq!(format_value(0.75, "h:mm AM/PM", &vf()).unwrap(), "6:00 PM");
    }

    #[test]
    fn test_elapsed_hours() {
        // 2.75 days = 66 hours
        assert_eq!(format_value(2.75, "[h]", &vf()).unwrap(), "66");
    }

    #[test]
    fn test_literal_text_in_format() {
        assert_eq!(
            format_value(0.75, "hh\"h \"mm\"m \"ss\"s\"", &vf()).unwrap(),
            "18h 00m 00s"
        );
    }

    #[test]
    fn test_zero_padded() {
        assert_eq!(format_value(1.0, "000", &vf()).unwrap(), "001");
        assert_eq!(format_value(42.0, "00000", &vf()).unwrap(), "00042");
    }

    #[test]
    fn test_color_code_stripped() {
        assert_eq!(
            format_value(-5678.9, "[Red]#,##0;[Blue](#,##0)", &vf()).unwrap(),
            "(5,679)"
        );
    }

    #[test]
    fn test_scientific() {
        assert_eq!(format_value(1234.0, "0.00E+00", &vf()).unwrap(), "1.23E+03");
    }

    #[test]
    fn test_pattern_ssn() {
        assert_eq!(
            format_value(123456789.0, "###-##-####", &vf()).unwrap(),
            "123-45-6789"
        );
    }

    #[test]
    fn test_pattern_phone() {
        assert_eq!(
            format_value(5551234567.0, "(###) ###-####", &vf()).unwrap(),
            "(555) 123-4567"
        );
    }

    #[test]
    fn test_general() {
        assert_eq!(format_value(1234.0, "General", &vf()).unwrap(), "1234");
        assert_eq!(
            format_value(-2.0 / 3.0, "General \"General\"", &vf()).unwrap(),
            "-0.666666667 General"
        );
        assert_eq!(
            format_value(-1.5, "General;(General)", &vf()).unwrap(),
            "(1.5)"
        );
    }

    #[test]
    fn test_at_sign() {
        assert_eq!(format_value(1234.0, "@", &vf()).unwrap(), "1234");
    }

    #[test]
    fn test_at_sign_with_text() {
        assert_eq!(
            format_value(1234.0, "0\" units\"", &vf()).unwrap(),
            "1234 units"
        );
    }

    #[test]
    fn test_no_decimal_hash() {
        assert_eq!(format_value(3.14159, "#", &vf()).unwrap(), "3");
        assert_eq!(format_value(3.14159, "0", &vf()).unwrap(), "3");
    }

    #[test]
    fn test_fraction_simple() {
        assert_eq!(format_value(0.5, " ?/?", &vf()).unwrap(), " 1/2");
        assert_eq!(format_value(0.25, " ?/?", &vf()).unwrap(), " 1/4");
    }

    #[test]
    fn test_fraction_with_whole() {
        // # ?/? with value 0.5 → leading space + fraction (no whole shown)
        assert_eq!(format_value(0.5, "# ?/?", &vf()).unwrap(), " 1/2");
        assert_eq!(format_value(0.25, "# ?/?", &vf()).unwrap(), " 1/4");
        // With whole number
        assert_eq!(format_value(3.5, "# ?/?", &vf()).unwrap(), "3 1/2");
        // Zero value
        assert_eq!(format_value(0.0, "# ?/?", &vf()).unwrap(), "0    ");
    }

    #[test]
    fn test_fraction_fixed_denom() {
        // # ?/8 with 0.875 → " 7/8"
        assert_eq!(format_value(0.875, "# ?/8", &vf()).unwrap(), " 7/8");
        // # ??/8 with 0.25 → "  2/8"
        assert_eq!(format_value(0.25, "# ??/8", &vf()).unwrap(), "  2/8");
        // # ??/16 with 0.25 → "  4/16"
        assert_eq!(format_value(0.25, "# ??/16", &vf()).unwrap(), "  4/16");
        // # ??/100 with 0.14159 → " 14/100"
        assert_eq!(format_value(0.14159, "# ??/100", &vf()).unwrap(), " 14/100");
    }

    #[test]
    fn test_fraction_three_digit() {
        // # ???/??? with 3.14159 → "3  16/113"
        assert_eq!(
            format_value(3.14159265358979, "# ???/???", &vf()).unwrap(),
            "3  16/113"
        );
    }

    #[test]
    fn test_ampm_always_uppercase() {
        // h:mm am/pm should still output uppercase AM/PM
        assert_eq!(format_value(0.75, "h:mm am/pm", &vf()).unwrap(), "6:00 PM");
        assert_eq!(format_value(0.25, "h:mm am/pm", &vf()).unwrap(), "6:00 AM");
    }

    #[test]
    fn test_date_serial_less_than_one() {
        // mm format with serial < 1 should give month=1 (January)
        assert_eq!(format_value(0.354166666666667, "mm", &vf()).unwrap(), "01");
    }

    #[test]
    fn test_question_mark_padding() {
        // ??.00 with 1.0 → " 1.00"
        assert_eq!(format_value(1.0, "??.00", &vf()).unwrap(), " 1.00");
    }

    #[test]
    fn test_neg_paren_multi_section() {
        assert_eq!(format_value(-42.0, "0;(0)", &vf()).unwrap(), "(42)");
    }

    #[test]
    fn test_scale_comma() {
        // Trailing comma divides by 1000
        assert_eq!(format_value(1500000.0, "#,##0,", &vf()).unwrap(), "1,500");
    }

    #[test]
    fn test_date_with_comma() {
        // Comma in date format should be literal, not thousands separator
        assert_eq!(
            format_value(45658.0, "dddd, mmmm d, yyyy", &vf()).unwrap(),
            "Wednesday, January 1, 2025"
        );
    }

    #[test]
    fn test_leading_zeros() {
        assert_eq!(format_value(42.0, "000000", &vf()).unwrap(), "000042");
        assert_eq!(format_value(1234.0, "00000", &vf()).unwrap(), "01234");
    }

    /// Every number in every format of a grid that Excel calculated.
    #[test]
    fn numbers_look_as_they_do_in_excel() {
        let grid = include_str!("text/data/text_in_excel.tsv");
        let mut numbers: Vec<f64> = Vec::new();
        let settings = ValueFormat::default();
        let mut wrong = Vec::new();
        for line in grid
            .lines()
            .skip(1)
            .map(|line| line.split('\t').collect::<Vec<_>>())
        {
            if line[0].is_empty() {
                numbers = line[2..].iter().map(|n| n.parse().unwrap()).collect();
                continue;
            }
            for (number, expected) in numbers.iter().zip(&line[2..]) {
                let text = match line[0] {
                    "TEXT" => format_value(*number, line[1], &settings),
                    _ => crate::text::codcel_fixed::codcel_fixed(
                        *number,
                        line[1].parse().ok(),
                        Some(true),
                        ",",
                        ".",
                    ),
                };
                let text = text.unwrap_or_else(|_| "#VALUE!".to_string());
                if text != *expected {
                    wrong.push(format!(
                        "{} {} of {number}: {text:?}, Excel {expected:?}",
                        line[0], line[1]
                    ));
                }
            }
        }
        assert!(
            wrong.is_empty(),
            "{} wrong:\n{}",
            wrong.len(),
            wrong.join("\n")
        );
    }

    /// `TEXT` of texts, as Excel has them.
    #[test]
    fn texts_look_as_they_do_in_excel() {
        let settings = ValueFormat::default();
        let mut wrong = Vec::new();
        for line in include_str!("text/data/texts_in_excel.tsv").lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            let [text, format, expected] = parts[..] else {
                panic!("{line}");
            };
            let given = [text, format].map(|part| crate::value::Value::String(part.to_string()));
            let [text_value, format_value] = given;
            let result = crate::text_base::text(text_value, format_value, &settings);
            let result = result.and_then(|value| value.string(&settings));
            let result = result.unwrap_or_else(|_| "#VALUE!".to_string());
            if result != expected {
                wrong.push(format!("{text:?} {format}: {result:?}, Excel {expected:?}"));
            }
        }
        assert!(
            wrong.is_empty(),
            "{} wrong:\n{}",
            wrong.len(),
            wrong.join("\n")
        );
    }
}
