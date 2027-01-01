// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::arithmetic_base::{boolean, float, float_to_string, integer};
use crate::date_time_base::{
    date_time_to_excel, date_time_to_iso, date_time_to_time, excel_to_date_time, excel_to_time,
    force_string_to_date_time, force_string_to_time, time_to_date_time, time_to_excel, time_to_iso,
};
use crate::excel_error::{coercion_error, err_to_box, ExcelError};
use crate::text_base::typed_date_or_time;
use crate::to_f64::number_in;
use crate::value_format::ValueFormat;
use chrono::{DateTime, NaiveTime, Utc};
use serde::{Deserialize, Serialize};
use std::error::Error;
use std::hash::{Hash, Hasher};

#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum Value {
    F64(f64),
    I32(i32),
    String(String),
    Bool(bool),
    OptionF64(Option<f64>),
    OptionI32(Option<i32>),
    OptionString(Option<String>),
    OptionBool(Option<bool>),
    VecValue(Vec<Value>),
    OptionVecValue(Option<Vec<Value>>),
    AreaValue(Vec<Vec<Value>>), // The outer Vec are the rows.  The inner Vec are the columns.
    OptionAreaValue(Option<Vec<Vec<Value>>>), // The outer Vec are the rows.  The inner Vec are the columns.
    OptionChronoDateTime(Option<DateTime<Utc>>),
    ChronoDateTime(DateTime<Utc>),
    OptionTime(Option<NaiveTime>),
    Time(NaiveTime),
    None,
    Error(ExcelError),
}

/// The engine-wide fallible result type.
type EngineResult<T> = Result<T, Box<dyn Error + Send + Sync>>;

/// Coerce every element of a flat list, mapping any failure onto the Excel error Excel
/// itself would raise: an in-band `Value::Error` propagates unchanged, and anything else
/// that will not coerce becomes `#VALUE!`.
///
/// This exists because `?` cannot be used inside a `.map()` closure; collecting into a
/// `Result` keeps the first failure instead of aborting the process.
fn coerce_list<T>(
    values: &[Value],
    coerce: impl Fn(&Value) -> EngineResult<T>,
) -> EngineResult<Vec<T>> {
    values
        .iter()
        .map(|val| coerce(val).map_err(|_| coercion_error(val)))
        .collect()
}

/// As [`coerce_list`], over an area. The outer `Vec` are the rows.
fn coerce_area<T>(
    rows: &[Vec<Value>],
    coerce: impl Fn(&Value) -> EngineResult<T>,
) -> EngineResult<Vec<Vec<T>>> {
    rows.iter().map(|row| coerce_list(row, &coerce)).collect()
}

impl PartialOrd for Value {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        match (self, other) {
            (Value::F64(a), Value::F64(b)) => a.partial_cmp(b),
            (Value::I32(a), Value::F64(b)) => (*a as f64).partial_cmp(b),
            (Value::F64(a), Value::I32(b)) => a.partial_cmp(&(*b as f64)),
            (Value::I32(a), Value::I32(b)) => a.partial_cmp(b),
            (Value::String(a), Value::String(b)) => a.partial_cmp(b),
            (Value::Bool(a), Value::Bool(b)) => a.partial_cmp(b),
            (Value::OptionF64(Some(a)), Value::OptionF64(Some(b))) => a.partial_cmp(b),
            (Value::OptionI32(Some(a)), Value::OptionI32(Some(b))) => a.partial_cmp(b),
            (Value::OptionString(Some(a)), Value::OptionString(Some(b))) => a.partial_cmp(b),
            (Value::OptionBool(Some(a)), Value::OptionBool(Some(b))) => a.partial_cmp(b),
            (Value::None, Value::None) => Some(std::cmp::Ordering::Equal),
            (Value::ChronoDateTime(a), Value::ChronoDateTime(b)) => a.partial_cmp(b),
            (Value::OptionChronoDateTime(Some(a)), Value::OptionChronoDateTime(Some(b))) => {
                a.partial_cmp(b)
            }
            (Value::Time(a), Value::Time(b)) => a.partial_cmp(b),
            (Value::OptionTime(Some(a)), Value::OptionTime(Some(b))) => a.partial_cmp(b),

            // Comparisons involving Option types with None values
            (Value::OptionF64(None), _) => Some(std::cmp::Ordering::Less),
            (_, Value::OptionF64(None)) => Some(std::cmp::Ordering::Greater),
            (Value::OptionI32(None), _) => Some(std::cmp::Ordering::Less),
            (_, Value::OptionI32(None)) => Some(std::cmp::Ordering::Greater),
            (Value::OptionString(None), _) => Some(std::cmp::Ordering::Less),
            (_, Value::OptionString(None)) => Some(std::cmp::Ordering::Greater),
            (Value::OptionBool(None), _) => Some(std::cmp::Ordering::Less),
            (_, Value::OptionBool(None)) => Some(std::cmp::Ordering::Greater),
            (Value::OptionChronoDateTime(None), _) => Some(std::cmp::Ordering::Less),
            (_, Value::OptionChronoDateTime(None)) => Some(std::cmp::Ordering::Greater),
            (Value::OptionTime(None), _) => Some(std::cmp::Ordering::Less),
            (_, Value::OptionTime(None)) => Some(std::cmp::Ordering::Greater),

            // Comparisons involving VecValue
            (Value::VecValue(a), Value::VecValue(b)) => a.partial_cmp(b),
            (Value::OptionVecValue(Some(a)), Value::OptionVecValue(Some(b))) => a.partial_cmp(b),
            (Value::OptionVecValue(None), _) => Some(std::cmp::Ordering::Less),
            (_, Value::OptionVecValue(None)) => Some(std::cmp::Ordering::Greater),

            // Comparisons involving AreaValue
            (Value::AreaValue(a), Value::AreaValue(b)) => a.partial_cmp(b),
            (Value::OptionAreaValue(Some(a)), Value::OptionAreaValue(Some(b))) => a.partial_cmp(b),
            (Value::OptionAreaValue(None), _) => Some(std::cmp::Ordering::Less),
            (_, Value::OptionAreaValue(None)) => Some(std::cmp::Ordering::Greater),

            // Errors are incomparable to other values (Excel sorts them last, but we don't
            // need a total ordering — None matches the existing incompatible-types fallback).
            (Value::Error(_), _) | (_, Value::Error(_)) => None,

            // Fallback for mismatched types
            _ => None, // Return None for comparisons between incompatible types
        }
    }
}

// Manual implementation of PartialEq for Value to handle f64 comparisons
impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Value::F64(a), Value::F64(b)) => a == b || (a.is_nan() && b.is_nan()),
            (Value::I32(a), Value::I32(b)) => a == b,
            (Value::String(a), Value::String(b)) => a == b,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::OptionF64(Some(a)), Value::OptionF64(Some(b))) => {
                a == b || (a.is_nan() && b.is_nan())
            }
            (Value::OptionF64(None), Value::OptionF64(None)) => true,
            (Value::OptionI32(Some(a)), Value::OptionI32(Some(b))) => a == b,
            (Value::OptionI32(None), Value::OptionI32(None)) => true,
            (Value::OptionString(Some(a)), Value::OptionString(Some(b))) => a == b,
            (Value::OptionString(None), Value::OptionString(None)) => true,
            (Value::OptionBool(Some(a)), Value::OptionBool(Some(b))) => a == b,
            (Value::OptionBool(None), Value::OptionBool(None)) => true,
            (Value::VecValue(a), Value::VecValue(b)) => a == b,
            (Value::OptionVecValue(Some(a)), Value::OptionVecValue(Some(b))) => a == b,
            (Value::OptionVecValue(None), Value::OptionVecValue(None)) => true,
            (Value::AreaValue(a), Value::AreaValue(b)) => a == b,
            (Value::OptionAreaValue(Some(a)), Value::OptionAreaValue(Some(b))) => a == b,
            (Value::OptionAreaValue(None), Value::OptionAreaValue(None)) => true,
            (Value::None, Value::None) => true,
            (Value::ChronoDateTime(a), Value::ChronoDateTime(b)) => a == b,
            (Value::OptionChronoDateTime(Some(a)), Value::OptionChronoDateTime(Some(b))) => a == b,
            (Value::Time(a), Value::Time(b)) => a == b,
            (Value::OptionTime(Some(a)), Value::OptionTime(Some(b))) => a == b,
            (Value::Error(a), Value::Error(b)) => a == b,
            _ => false,
        }
    }
}

// Implement Eq for Value (Eq requires that PartialEq is implemented)
impl Eq for Value {}

// Implement Hash manually for Value to handle f64 and Option<f64>
impl Hash for Value {
    fn hash<H: Hasher>(&self, state: &mut H) {
        match self {
            Value::F64(v) => {
                if v.is_nan() {
                    // Hash NaN values as a constant
                    0x7ff8000000000000u64.hash(state);
                } else {
                    // Convert the f64 to a u64 and hash it
                    v.to_bits().hash(state);
                }
            }
            Value::I32(v) => v.hash(state),
            Value::String(v) => v.hash(state),
            Value::Bool(v) => v.hash(state),
            Value::OptionF64(Some(v)) => {
                if v.is_nan() {
                    0x7ff8000000000000u64.hash(state);
                } else {
                    v.to_bits().hash(state);
                }
            }
            Value::OptionF64(None) => {
                "None::<f64>".hash(state);
            }
            Value::OptionI32(Some(v)) => v.hash(state),
            Value::OptionI32(None) => None::<i32>.hash(state),
            Value::OptionString(Some(v)) => v.hash(state),
            Value::OptionString(None) => None::<String>.hash(state),
            Value::OptionBool(Some(v)) => v.hash(state),
            Value::OptionBool(None) => None::<bool>.hash(state),
            Value::VecValue(v) => v.hash(state),
            Value::OptionVecValue(Some(v)) => v.hash(state),
            Value::OptionVecValue(None) => None::<Vec<Value>>.hash(state),
            Value::AreaValue(v) => v.hash(state),
            Value::OptionAreaValue(Some(v)) => v.hash(state),
            Value::OptionAreaValue(None) => None::<Vec<Vec<Value>>>.hash(state),
            Value::None => 0_u8.hash(state),
            Value::ChronoDateTime(v) => v.hash(state),
            Value::OptionChronoDateTime(None) => None::<String>.hash(state),
            Value::OptionChronoDateTime(Some(v)) => v.hash(state),
            Value::Time(v) => v.hash(state),
            Value::OptionTime(None) => None::<String>.hash(state),
            Value::OptionTime(Some(v)) => v.hash(state),
            Value::Error(e) => e.hash(state),
        }
    }
}

impl Value {
    /// Returns `true` when the value is cheap to clone (scalars or small collections).
    /// Large vectors/areas should not be stored in per-request caches that clone on read.
    pub fn is_cacheable(&self) -> bool {
        match self {
            Value::VecValue(v) | Value::OptionVecValue(Some(v)) => v.len() <= 100,
            Value::AreaValue(v) | Value::OptionAreaValue(Some(v)) => {
                v.iter().map(|r| r.len()).sum::<usize>() <= 100
            }
            Value::Error(_) => true,
            _ => true, // scalars are always cheap to clone
        }
    }

    pub fn to_string_for_wildcard(&self) -> String {
        match self {
            Value::String(s) => s.clone(),
            Value::OptionString(Some(s)) => s.clone(),
            Value::F64(f) => f.to_string(),
            Value::I32(i) => i.to_string(),
            Value::Bool(b) => {
                if *b {
                    "TRUE".to_string()
                } else {
                    "FALSE".to_string()
                }
            }
            Value::OptionF64(Some(f)) => f.to_string(),
            Value::OptionI32(Some(i)) => i.to_string(),
            Value::OptionBool(Some(b)) => {
                if *b {
                    "TRUE".to_string()
                } else {
                    "FALSE".to_string()
                }
            }
            Value::ChronoDateTime(dt) => dt.to_string(),
            Value::OptionChronoDateTime(Some(dt)) => dt.to_string(),
            Value::Time(t) => time_to_iso(t),
            Value::OptionTime(Some(t)) => time_to_iso(t),
            Value::None => "".to_string(),
            Value::Error(e) => e.display().to_string(),
            _ => format!("{self:?}"), // Fallback for complex types
        }
    }

    /// The value itself, or the first cell of a range (the range itself when it is empty).
    pub fn to_single_value(&self) -> Value {
        // Only the value returned is cloned, not the whole range.
        match self {
            Value::VecValue(value) | Value::OptionVecValue(Some(value)) => {
                value.first().unwrap_or(self).clone()
            }
            Value::AreaValue(value) | Value::OptionAreaValue(Some(value)) => value
                .first()
                .and_then(|row| row.first())
                .unwrap_or(self)
                .clone(),
            _ => self.clone(),
        }
    }

    /// [`to_single_value`](Self::to_single_value), moving the value out instead of copying it.
    pub fn into_single_value(self) -> Value {
        match self {
            Value::VecValue(value) | Value::OptionVecValue(Some(value)) if !value.is_empty() => {
                value.into_iter().next().unwrap_or(Value::None)
            }
            Value::AreaValue(value) | Value::OptionAreaValue(Some(value))
                if value.first().is_some_and(|row| !row.is_empty()) =>
            {
                value
                    .into_iter()
                    .next()
                    .and_then(|row| row.into_iter().next())
                    .unwrap_or(Value::None)
            }
            other => other,
        }
    }

    pub fn is_number_type(&self, other: &Value) -> bool {
        matches!(
            (self, other),
            (Value::F64(_), Value::F64(_))
                | (Value::F64(_), Value::I32(_))
                | (Value::I32(_), Value::I32(_))
                | (Value::I32(_), Value::F64(_))
        )
    }

    pub fn is_count_number_type(&self) -> bool {
        match self {
            // NaN is how #N/A (`NA()`) is held: an error, which COUNT skips.
            Value::F64(value) => !value.is_nan(),
            Value::I32(_) => true,
            Value::OptionF64(value) => value.is_some_and(|value| !value.is_nan()),
            Value::OptionI32(value) => value.is_some(),
            Value::OptionChronoDateTime(value) => value.is_some(),
            Value::ChronoDateTime(_) => true,
            Value::OptionTime(value) => value.is_some(),
            Value::Time(_) => true,
            _ => false,
        }
    }

    pub fn is_excel_single_number(&self) -> bool {
        matches!(
            &self,
            Value::F64(_)
                | Value::I32(_)
                | Value::OptionI32(Some(_))
                | Value::OptionF64(Some(_))
                | Value::ChronoDateTime(_)
                | Value::OptionChronoDateTime(Some(_))
                | Value::Time(_)
                | Value::OptionTime(Some(_))
        )
    }

    pub fn is_excel_single_text(&self) -> bool {
        matches!(&self, Value::String(_) | Value::OptionString(Some(_)))
    }

    pub fn is_excel_single_bool(&self) -> bool {
        matches!(&self, Value::Bool(_) | Value::OptionBool(Some(_)))
    }

    pub fn is_same_type(&self, other: &Value) -> bool {
        matches!(
            (self, other),
            (Value::OptionTime(_), Value::OptionTime(_))
                | (Value::Time(_), Value::Time(_))
                | (
                    Value::OptionChronoDateTime(_),
                    Value::OptionChronoDateTime(_)
                )
                | (Value::ChronoDateTime(_), Value::ChronoDateTime(_))
                | (Value::F64(_), Value::F64(_))
                | (Value::I32(_), Value::I32(_))
                | (Value::String(_), Value::String(_))
                | (Value::Bool(_), Value::Bool(_))
                | (Value::OptionF64(_), Value::OptionF64(_))
                | (Value::OptionI32(_), Value::OptionI32(_))
                | (Value::OptionString(_), Value::OptionString(_))
                | (Value::OptionBool(_), Value::OptionBool(_))
                | (Value::VecValue(_), Value::VecValue(_))
                | (Value::OptionVecValue(_), Value::OptionVecValue(_))
                | (Value::AreaValue(_), Value::AreaValue(_))
                | (Value::OptionAreaValue(_), Value::OptionAreaValue(_))
                | (Value::None, Value::None)
        )
    }

    pub fn is_single_string(&self) -> bool {
        match self {
            Value::String(value) => is_pure_string(value),
            Value::OptionString(Some(value)) => is_pure_string(value), // Matching directly with Some
            Value::OptionString(None) => false,
            _ => false,
        }
    }

    pub fn is_array(&self) -> bool {
        matches!(self, Value::VecValue(_) | Value::OptionVecValue(_))
    }

    pub fn is_area(&self) -> bool {
        matches!(self, Value::AreaValue(_))
    }

    pub fn is_datetime(&self) -> bool {
        matches!(
            self,
            Value::OptionChronoDateTime(_) | Value::ChronoDateTime(_)
        )
    }

    pub fn is_time(&self) -> bool {
        matches!(self, Value::OptionTime(_) | Value::Time(_))
    }

    pub fn is_string(&self) -> bool {
        matches!(self, Value::OptionString(_) | Value::String(_))
    }

    /// [`f64`](Self::f64) without the error: `None` exactly where `f64` fails.
    ///
    /// For callers that skip what does not convert, such as SUM over a range with blanks or
    /// text: the common cases are worked out without building the error `f64` would return.
    pub fn try_f64(&self, value_format: &ValueFormat) -> Option<f64> {
        match self {
            Value::F64(value) | Value::OptionF64(Some(value)) => Some(*value),
            Value::I32(value) | Value::OptionI32(Some(value)) => Some(f64::from(*value)),
            Value::Bool(value) | Value::OptionBool(Some(value)) => {
                Some(f64::from(u8::from(*value)))
            }
            Value::None => Some(0.0),
            Value::OptionF64(None)
            | Value::OptionI32(None)
            | Value::OptionBool(None)
            | Value::OptionString(None) => None,
            Value::String(text) | Value::OptionString(Some(text)) => {
                if let Ok(value) = number_in(text.trim_matches(' ')) {
                    return Some(value);
                }
                // With "." as the separator `float` tries the same text again, escaped as by
                // `{:?}`, which can only parse if the text itself did; anything else takes the
                // full path.
                if value_format.decimal_separator == "." {
                    None
                } else {
                    float(text.as_str(), &value_format.decimal_separator).ok()
                }
            }
            other => other.f64(value_format).ok(),
        }
    }

    pub fn f64(&self, value_format: &ValueFormat) -> Result<f64, Box<dyn Error + Send + Sync>> {
        match self {
            Value::F64(value) => Ok(*value),
            Value::I32(value) => float(*value, &value_format.decimal_separator),
            Value::String(value) => float(value.as_str(), &value_format.decimal_separator),
            Value::Bool(value) => float(*value, &value_format.decimal_separator),
            Value::OptionF64(value) => match value {
                None => Err("Cannot convert float none to number value".into()),
                Some(value) => Ok(*value),
            },
            Value::OptionI32(value) => match value {
                None => Err("Cannot convert integer none to number value".into()),
                Some(value) => float(*value, &value_format.decimal_separator),
            },
            Value::OptionString(value) => match value {
                None => Err("Cannot convert string none to number value".into()),
                Some(value) => float(value.as_str(), &value_format.decimal_separator),
            },
            Value::OptionBool(value) => match value {
                None => Err("Cannot convert boolean none to number value".into()),
                Some(value) => float(*value, &value_format.decimal_separator),
            },
            Value::VecValue(value) => {
                if value.is_empty() {
                    Err("Cannot convert empty value list to number value".into())
                } else {
                    value[0].f64(value_format)
                }
            }
            Value::OptionVecValue(value) => match value {
                None => Err("Cannot convert none value list to number value".into()),
                Some(value) => {
                    if value.is_empty() {
                        Err("Cannot convert empty velue list to number value".into())
                    } else {
                        value[0].f64(value_format)
                    }
                }
            },
            Value::AreaValue(value) => {
                if !value.is_empty() {
                    if let Some(inside) = value.first() {
                        if !inside.is_empty() {
                            return value[0][0].f64(value_format);
                        }
                    }
                }
                Err("Cannot convert empty value area to number value".into())
            }
            Value::OptionAreaValue(value) => {
                if let Some(value) = value {
                    if !value.is_empty() {
                        if let Some(inside) = value.first() {
                            if !inside.is_empty() {
                                return value[0][0].f64(value_format);
                            }
                        }
                    }
                }
                Err("Cannot convert empty value area to number value".into())
            }
            // A blank cell or a left-out argument is 0, as in Excel (=NORMDIST(1,,1,TRUE)).
            Value::None => Ok(0.0),
            Value::ChronoDateTime(value) => {
                date_time_to_excel(value, value_format.date_semantics())
            }
            Value::OptionChronoDateTime(value) => match value {
                None => Err("Cannot convert date time none to number value".into()),
                Some(value) => date_time_to_excel(value, value_format.date_semantics()),
            },
            Value::OptionTime(value) => match value {
                None => Err("Cannot convert time none to number value".into()),
                Some(value) => time_to_excel(value),
            },
            Value::Time(value) => time_to_excel(value),
            Value::Error(e) => Err(err_to_box(*e)),
        }
    }

    pub fn date_time(
        &self,
        value_format: &ValueFormat,
    ) -> Result<DateTime<Utc>, Box<dyn Error + Send + Sync>> {
        match self {
            Value::F64(value) => excel_to_date_time(*value, value_format.date_semantics()),
            Value::I32(value) => excel_to_date_time(
                float(*value, &value_format.decimal_separator)?,
                value_format.date_semantics(),
            ),
            Value::String(value) => text_to_date_time(value, value_format),
            Value::Bool(_value) => Err("Cannot convert boolean to date time value".into()),
            Value::OptionF64(value) => match value {
                None => Err("Cannot convert float none to date time value".into()),
                Some(value) => excel_to_date_time(*value, value_format.date_semantics()),
            },
            Value::OptionI32(value) => match value {
                None => Err("Cannot convert integer none to date time value".into()),
                Some(value) => excel_to_date_time(
                    float(*value, &value_format.decimal_separator)?,
                    value_format.date_semantics(),
                ),
            },
            Value::OptionString(value) => match value {
                None => Err("Cannot convert string none to date time value".into()),
                Some(value) => text_to_date_time(value, value_format),
            },
            Value::OptionBool(value) => match value {
                None => Err("Cannot convert boolean none to date time value".into()),
                Some(_value) => Err("Cannot convert boolean to date time value".into()),
            },
            Value::VecValue(value) => {
                if value.is_empty() {
                    Err("Cannot convert empty value list to date time value".into())
                } else {
                    value[0].date_time(value_format)
                }
            }
            Value::OptionVecValue(value) => match value {
                None => Err("Cannot convert none value list to date time value".into()),
                Some(value) => {
                    if value.is_empty() {
                        Err("Cannot convert empty velue list to date time value".into())
                    } else {
                        value[0].date_time(value_format)
                    }
                }
            },
            Value::AreaValue(value) => {
                if !value.is_empty() {
                    if let Some(inside) = value.first() {
                        if !inside.is_empty() {
                            return value[0][0].date_time(value_format);
                        }
                    }
                }
                Err("Cannot convert empty value area to date time value".into())
            }
            Value::OptionAreaValue(value) => {
                if let Some(value) = value {
                    if !value.is_empty() {
                        if let Some(inside) = value.first() {
                            if !inside.is_empty() {
                                return value[0][0].date_time(value_format);
                            }
                        }
                    }
                }
                Err("Cannot convert empty value area to date time value".into())
            }
            Value::None => Err("Cannot convert none to date time value".into()),
            Value::ChronoDateTime(value) => Ok(*value),
            Value::OptionChronoDateTime(value) => match value {
                None => Err("Cannot convert date time none to date time value".into()),
                Some(value) => Ok(*value),
            },
            Value::OptionTime(value) => match value {
                None => Err("Cannot convert time none to date time value".into()),
                Some(value) => Ok(time_to_date_time(*value)?),
            },
            Value::Time(value) => Ok(time_to_date_time(*value)?),
            Value::Error(e) => Err(err_to_box(*e)),
        }
    }

    pub fn option_date_time(
        &self,
        value_format: &ValueFormat,
    ) -> Result<Option<DateTime<Utc>>, Box<dyn Error + Send + Sync>> {
        match self {
            Value::F64(value) => Ok(Some(excel_to_date_time(
                *value,
                value_format.date_semantics(),
            )?)),
            Value::I32(value) => Ok(Some(excel_to_date_time(
                float(*value, &value_format.decimal_separator)?,
                value_format.date_semantics(),
            )?)),
            Value::String(value) => Ok(Some(force_string_to_date_time(
                value,
                &value_format.decimal_separator,
                value_format.date_semantics(),
            )?)),
            Value::Bool(_value) => Ok(None),
            Value::OptionF64(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(excel_to_date_time(
                    *value,
                    value_format.date_semantics(),
                )?)),
            },
            Value::OptionI32(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(excel_to_date_time(
                    float(*value, &value_format.decimal_separator)?,
                    value_format.date_semantics(),
                )?)),
            },
            Value::OptionString(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(force_string_to_date_time(
                    value,
                    &value_format.decimal_separator,
                    value_format.date_semantics(),
                )?)),
            },
            Value::OptionBool(_value) => Ok(None),
            Value::VecValue(value) => {
                if value.is_empty() {
                    Ok(None)
                } else {
                    Ok(Some(value[0].date_time(value_format)?))
                }
            }
            Value::OptionVecValue(value) => match value {
                None => Ok(None),
                Some(value) => {
                    if value.is_empty() {
                        Ok(None)
                    } else {
                        Ok(Some(value[0].date_time(value_format)?))
                    }
                }
            },
            Value::AreaValue(value) => {
                if !value.is_empty() {
                    if let Some(inside) = value.first() {
                        if !inside.is_empty() {
                            return Ok(Some(value[0][0].date_time(value_format)?));
                        }
                    }
                }
                Ok(None)
            }
            Value::OptionAreaValue(value) => {
                if let Some(value) = value {
                    if !value.is_empty() {
                        if let Some(inside) = value.first() {
                            if !inside.is_empty() {
                                return Ok(Some(value[0][0].date_time(value_format)?));
                            }
                        }
                    }
                }
                Ok(None)
            }
            Value::None => Ok(None),
            Value::ChronoDateTime(value) => Ok(Some(*value)),
            Value::OptionChronoDateTime(value) => Ok(*value),
            Value::OptionTime(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(time_to_date_time(*value)?)),
            },
            Value::Time(value) => Ok(Some(time_to_date_time(*value)?)),
            Value::Error(e) => Err(err_to_box(*e)),
        }
    }

    pub fn time(
        &self,
        value_format: &ValueFormat,
    ) -> Result<NaiveTime, Box<dyn Error + Send + Sync>> {
        match self {
            Value::F64(value) => excel_to_time(*value),
            Value::I32(value) => excel_to_time(float(*value, &value_format.decimal_separator)?),
            Value::String(value) => text_to_time(value, value_format),
            Value::Bool(_value) => Err("Cannot convert boolean to time value".into()),
            Value::OptionF64(value) => match value {
                None => Err("Cannot convert float none to time value".into()),
                Some(value) => excel_to_time(*value),
            },
            Value::OptionI32(value) => match value {
                None => Err("Cannot convert integer none to time value".into()),
                Some(value) => excel_to_time(float(*value, &value_format.decimal_separator)?),
            },
            Value::OptionString(value) => match value {
                None => Err("Cannot convert string none to time value".into()),
                Some(value) => text_to_time(value, value_format),
            },
            Value::OptionBool(_value) => Err("Cannot convert boolean none to time value".into()),
            Value::VecValue(value) => {
                if value.is_empty() {
                    Err("Cannot convert empty value list to time value".into())
                } else {
                    value[0].time(value_format)
                }
            }
            Value::OptionVecValue(value) => match value {
                None => Err("Cannot convert none value list to time value".into()),
                Some(value) => {
                    if value.is_empty() {
                        Err("Cannot convert empty velue list to time value".into())
                    } else {
                        value[0].time(value_format)
                    }
                }
            },
            Value::AreaValue(value) => {
                if !value.is_empty() {
                    if let Some(inside) = value.first() {
                        if !inside.is_empty() {
                            return value[0][0].time(value_format);
                        }
                    }
                }
                Err("Cannot convert empty value area to time value".into())
            }
            Value::OptionAreaValue(value) => {
                if let Some(value) = value {
                    if !value.is_empty() {
                        if let Some(inside) = value.first() {
                            if !inside.is_empty() {
                                return value[0][0].time(value_format);
                            }
                        }
                    }
                }
                Err("Cannot convert empty value area to time value".into())
            }
            Value::None => Err("Cannot convert none to time value".into()),
            Value::ChronoDateTime(value) => Ok(date_time_to_time(value)),
            Value::OptionChronoDateTime(value) => match value {
                None => Err("Cannot convert date time none to time value".into()),
                Some(value) => Ok(date_time_to_time(value)),
            },
            Value::OptionTime(value) => match value {
                None => Err("Cannot convert time none to date time value".into()),
                Some(value) => Ok(*value),
            },
            Value::Time(value) => Ok(*value),
            Value::Error(e) => Err(err_to_box(*e)),
        }
    }

    pub fn option_time(
        &self,
        value_format: &ValueFormat,
    ) -> Result<Option<NaiveTime>, Box<dyn Error + Send + Sync>> {
        match self {
            Value::F64(value) => Ok(Some(excel_to_time(*value)?)),
            Value::I32(value) => Ok(Some(excel_to_time(float(
                *value,
                &value_format.decimal_separator,
            )?)?)),
            Value::String(value) => Ok(Some(force_string_to_time(
                value,
                &value_format.decimal_separator,
            )?)),
            Value::Bool(_value) => Ok(None),
            Value::OptionF64(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(excel_to_time(*value)?)),
            },
            Value::OptionI32(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(excel_to_time(float(
                    *value,
                    &value_format.decimal_separator,
                )?)?)),
            },
            Value::OptionString(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(force_string_to_time(
                    value,
                    &value_format.decimal_separator,
                )?)),
            },
            Value::OptionBool(_value) => Ok(None),
            Value::VecValue(value) => {
                if value.is_empty() {
                    Ok(None)
                } else {
                    Ok(Some(value[0].time(value_format)?))
                }
            }
            Value::OptionVecValue(value) => match value {
                None => Ok(None),
                Some(value) => {
                    if value.is_empty() {
                        Ok(None)
                    } else {
                        Ok(Some(value[0].time(value_format)?))
                    }
                }
            },
            Value::AreaValue(value) => {
                if !value.is_empty() {
                    if let Some(inside) = value.first() {
                        if !inside.is_empty() {
                            return Ok(Some(value[0][0].time(value_format)?));
                        }
                    }
                }
                Ok(None)
            }
            Value::OptionAreaValue(value) => {
                if let Some(value) = value {
                    if !value.is_empty() {
                        if let Some(inside) = value.first() {
                            if !inside.is_empty() {
                                return Ok(Some(value[0][0].time(value_format)?));
                            }
                        }
                    }
                }
                Ok(None)
            }
            Value::None => Ok(None),
            Value::ChronoDateTime(value) => Ok(Some(date_time_to_time(value))),
            Value::OptionChronoDateTime(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(date_time_to_time(value))),
            },
            Value::OptionTime(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(*value)),
            },
            Value::Time(value) => Ok(Some(*value)),
            Value::Error(e) => Err(err_to_box(*e)),
        }
    }

    pub fn option_f64(
        &self,
        value_format: &ValueFormat,
    ) -> Result<Option<f64>, Box<dyn Error + Send + Sync>> {
        match self {
            Value::F64(value) => Ok(Some(*value)),
            Value::I32(value) => Ok(Some(float(*value, &value_format.decimal_separator)?)),
            Value::String(value) => Ok(Some(float(
                value.as_str(),
                &value_format.decimal_separator,
            )?)),
            Value::Bool(value) => Ok(Some(float(*value, &value_format.decimal_separator)?)),
            Value::OptionF64(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(*value)),
            },
            Value::OptionI32(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(float(*value, &value_format.decimal_separator)?)),
            },
            Value::OptionString(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(float(
                    value.as_str(),
                    &value_format.decimal_separator,
                )?)),
            },
            Value::OptionBool(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(float(*value, &value_format.decimal_separator)?)),
            },
            Value::VecValue(value) => {
                if value.is_empty() {
                    Ok(None)
                } else {
                    value[0].option_f64(value_format)
                }
            }
            Value::OptionVecValue(value) => match value {
                None => Ok(None),
                Some(value) => {
                    if value.is_empty() {
                        Ok(None)
                    } else {
                        value[0].option_f64(value_format)
                    }
                }
            },
            Value::AreaValue(value) => {
                if !value.is_empty() {
                    if let Some(inside) = value.first() {
                        if !inside.is_empty() {
                            return value[0][0].option_f64(value_format);
                        }
                    }
                }
                Ok(None)
            }
            Value::OptionAreaValue(value) => {
                if let Some(value) = value {
                    if !value.is_empty() {
                        if let Some(inside) = value.first() {
                            if !inside.is_empty() {
                                return value[0][0].option_f64(value_format);
                            }
                        }
                    }
                }

                Ok(None)
            }
            Value::None => Ok(None),
            Value::ChronoDateTime(value) => Ok(Some(date_time_to_excel(
                value,
                value_format.date_semantics(),
            )?)),
            Value::OptionChronoDateTime(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(date_time_to_excel(
                    value,
                    value_format.date_semantics(),
                )?)),
            },
            Value::OptionTime(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(time_to_excel(value)?)),
            },
            Value::Time(value) => Ok(Some(time_to_excel(value)?)),
            Value::Error(e) => Err(err_to_box(*e)),
        }
    }

    pub fn vec_f64(
        &self,
        value_format: &ValueFormat,
    ) -> Result<Vec<f64>, Box<dyn Error + Send + Sync>> {
        match self {
            Value::F64(value) => Ok(vec![*value]),
            Value::I32(value) => Ok(vec![float(*value, &value_format.decimal_separator)?]),
            Value::String(value) => Ok(vec![float(
                value.as_str(),
                &value_format.decimal_separator,
            )?]),
            Value::Bool(value) => Ok(vec![float(*value, &value_format.decimal_separator)?]),
            Value::OptionF64(value) => match value {
                None => Err("Cannot convert float none to number value list".into()),
                Some(value) => Ok(vec![*value]),
            },
            Value::OptionI32(value) => match value {
                None => Err("Cannot convert integer none to number value list".into()),
                Some(value) => Ok(vec![float(*value, &value_format.decimal_separator)?]),
            },
            Value::OptionString(value) => match value {
                None => Err("Cannot convert string none to number value list".into()),
                Some(value) => Ok(vec![float(
                    value.as_str(),
                    &value_format.decimal_separator,
                )?]),
            },
            Value::OptionBool(value) => match value {
                None => Err("Cannot convert boolean none to number value list".into()),
                Some(value) => Ok(vec![float(*value, &value_format.decimal_separator)?]),
            },
            Value::VecValue(value) => {
                if value.is_empty() {
                    Err("Cannot convert empty value list to number value list".into())
                } else {
                    coerce_list(value, |val| val.f64(value_format))
                }
            }
            Value::OptionVecValue(value) => match value {
                None => Err("Cannot convert none value list to number value list".into()),
                Some(value) => {
                    if value.is_empty() {
                        Err("Cannot convert empty value list to number value list".into())
                    } else {
                        coerce_list(value, |val| val.f64(value_format))
                    }
                }
            },
            Value::AreaValue(value) => {
                let values: Vec<f64> = coerce_area(value, |val| val.f64(value_format))?.concat();

                if !values.is_empty() {
                    return Ok(values);
                }
                Err("Cannot convert empty value area to number value list".into())
            }
            Value::OptionAreaValue(value) => {
                if let Some(value) = value {
                    let values: Vec<f64> =
                        coerce_area(value, |val| val.f64(value_format))?.concat();

                    if !values.is_empty() {
                        return Ok(values);
                    }
                }
                Err("Cannot convert empty value area to number value list".into())
            }
            Value::None => Err("Cannot convert none to number value list".into()),
            Value::ChronoDateTime(value) => Ok(vec![date_time_to_excel(
                value,
                value_format.date_semantics(),
            )?]),
            Value::OptionChronoDateTime(value) => {
                if let Some(value) = value {
                    Ok(vec![date_time_to_excel(
                        value,
                        value_format.date_semantics(),
                    )?])
                } else {
                    Err("Cannot convert empty date time to number value list".into())
                }
            }
            Value::OptionTime(value) => {
                if let Some(value) = value {
                    Ok(vec![time_to_excel(value)?])
                } else {
                    Err("Cannot convert empty time to number value list".into())
                }
            }
            Value::Time(value) => Ok(vec![time_to_excel(value)?]),
            Value::Error(e) => Err(err_to_box(*e)),
        }
    }

    /// The numbers of a list output in which an error cell is `None` (null in JSON), as Excel
    /// shows `#N/A` in, say, LINEST's unused statistics cells. NaN (how `NA()` is carried) and
    /// infinities are errors too. Any other value that is not a number still fails.
    pub fn vec_nullable_f64(
        &self,
        value_format: &ValueFormat,
    ) -> Result<Vec<Option<f64>>, Box<dyn Error + Send + Sync>> {
        self.vec_value()?
            .iter()
            .map(|cell| nullable_f64(cell, value_format))
            .collect()
    }

    /// [`Value::vec_nullable_f64`] for a grid.
    pub fn area_nullable_f64(
        &self,
        value_format: &ValueFormat,
    ) -> Result<Vec<Vec<Option<f64>>>, Box<dyn Error + Send + Sync>> {
        self.area_of_value()?
            .iter()
            .map(|row| {
                row.iter()
                    .map(|cell| nullable_f64(cell, value_format))
                    .collect()
            })
            .collect()
    }

    pub fn vec_value(&self) -> Result<Vec<Value>, Box<dyn Error + Send + Sync>> {
        match self {
            Value::F64(value) => Ok(vec![Value::F64(*value)]),
            Value::I32(value) => Ok(vec![Value::I32(*value)]),
            Value::String(value) => Ok(vec![Value::String(value.clone())]),
            Value::Bool(value) => Ok(vec![Value::Bool(*value)]),
            Value::OptionF64(value) => Ok(vec![Value::OptionF64(*value)]),
            Value::OptionI32(value) => Ok(vec![Value::OptionI32(*value)]),
            Value::OptionString(value) => Ok(vec![Value::OptionString(value.clone())]),
            Value::OptionBool(value) => Ok(vec![Value::OptionBool(*value)]),
            Value::VecValue(value) => Ok(value.clone()),
            Value::OptionVecValue(value) => match value {
                None => Err("Cannot convert a none value list to value list".into()),
                Some(value) => {
                    if value.is_empty() {
                        Err("Cannot convert empty value list to number value list".into())
                    } else {
                        Ok(value.clone())
                    }
                }
            },
            Value::AreaValue(value) => {
                let values: Vec<Value> = value
                    .iter()
                    .flat_map(|inner_vec| inner_vec.iter().cloned())
                    .collect();

                if !values.is_empty() {
                    return Ok(values);
                }
                Err("Cannot convert empty value area to value list".into())
            }
            Value::OptionAreaValue(value) => {
                if let Some(value) = value {
                    let values: Vec<Value> = value
                        .iter()
                        .flat_map(|inner_vec| inner_vec.iter().cloned())
                        .collect();

                    if !values.is_empty() {
                        return Ok(values);
                    }
                }
                Err("Cannot convert empty value area to value list".into())
            }
            Value::None => Err("Cannot convert none to value list".into()),
            Value::ChronoDateTime(value) => Ok(vec![Value::ChronoDateTime(*value)]),
            Value::OptionChronoDateTime(value) => Ok(vec![Value::OptionChronoDateTime(*value)]),
            Value::OptionTime(value) => Ok(vec![Value::OptionTime(*value)]),
            Value::Time(value) => Ok(vec![Value::Time(*value)]),
            Value::Error(e) => Ok(vec![Value::Error(*e)]),
        }
    }

    /// [`vec_value`](Self::vec_value), moving a range's cells out instead of copying them.
    pub fn into_vec_value(self) -> Result<Vec<Value>, Box<dyn Error + Send + Sync>> {
        match self {
            Value::VecValue(value) => Ok(value),
            Value::OptionVecValue(Some(value)) if !value.is_empty() => Ok(value),
            Value::AreaValue(value) | Value::OptionAreaValue(Some(value))
                if value.iter().any(|row| !row.is_empty()) =>
            {
                Ok(value.into_iter().flatten().collect())
            }
            other => other.vec_value(),
        }
    }

    pub fn i32(&self, value_format: &ValueFormat) -> Result<i32, Box<dyn Error + Send + Sync>> {
        match self {
            Value::F64(value) => integer(*value, &value_format.decimal_separator),
            Value::I32(value) => Ok(*value),
            Value::String(value) => integer(value.as_str(), &value_format.decimal_separator),
            Value::Bool(value) => integer(*value, &value_format.decimal_separator),
            Value::OptionF64(value) => match value {
                None => Err("Cannot convert number none to whole number value".into()),
                Some(value) => integer(*value, &value_format.decimal_separator),
            },
            Value::OptionI32(value) => match value {
                None => Err("Cannot convert whole number none to whole number value".into()),
                Some(value) => Ok(*value),
            },
            Value::OptionString(value) => match value {
                None => Err("Cannot convert string none to whole number value".into()),
                Some(value) => integer(value.as_str(), &value_format.decimal_separator),
            },
            Value::OptionBool(value) => match value {
                None => Err("Cannot convert boolean none to whole number value".into()),
                Some(value) => integer(*value, &value_format.decimal_separator),
            },
            Value::VecValue(value) => {
                if value.is_empty() {
                    Err("Cannot convert empty value list to whole number value".into())
                } else {
                    value[0].i32(value_format)
                }
            }
            Value::OptionVecValue(value) => match value {
                None => Err("Cannot convert none value list to whole number value".into()),
                Some(value) => {
                    if value.is_empty() {
                        Err("Cannot convert empty value list to whole number value".into())
                    } else {
                        value[0].i32(value_format)
                    }
                }
            },
            Value::AreaValue(value) => {
                if !value.is_empty() {
                    if let Some(inside) = value.first() {
                        if !inside.is_empty() {
                            return value[0][0].i32(value_format);
                        }
                    }
                }
                Err("Cannot convert empty value area to whole number value".into())
            }
            Value::OptionAreaValue(value) => {
                if let Some(value) = value {
                    if !value.is_empty() {
                        if let Some(inside) = value.first() {
                            if !inside.is_empty() {
                                return value[0][0].i32(value_format);
                            }
                        }
                    }
                }
                Err("Cannot convert empty value area to whole number value".into())
            }
            // A blank cell or a left-out argument is 0, as in Excel.
            Value::None => Ok(0),
            Value::ChronoDateTime(value) => integer(
                date_time_to_excel(value, value_format.date_semantics())?,
                &value_format.decimal_separator,
            ),
            Value::OptionChronoDateTime(value) => {
                if let Some(value) = value {
                    integer(
                        date_time_to_excel(value, value_format.date_semantics())?,
                        &value_format.decimal_separator,
                    )
                } else {
                    Err("Cannot convert empty date time to whole number value".into())
                }
            }
            Value::OptionTime(value) => {
                if let Some(value) = value {
                    integer(time_to_excel(value)?, &value_format.decimal_separator)
                } else {
                    Err("Cannot convert empty time to whole number value".into())
                }
            }
            Value::Time(value) => integer(time_to_excel(value)?, &value_format.decimal_separator),
            Value::Error(e) => Err(err_to_box(*e)),
        }
    }

    pub fn area_of_value(&self) -> Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> {
        match self {
            Value::F64(value) => Ok(vec![vec![Value::F64(*value)]]),
            Value::I32(value) => Ok(vec![vec![Value::I32(*value)]]),
            Value::String(value) => Ok(vec![vec![Value::String(value.to_string())]]),
            Value::Bool(value) => Ok(vec![vec![Value::Bool(*value)]]),
            Value::OptionF64(value) => match value {
                None => Ok(vec![vec![Value::None]]),
                Some(value) => Ok(vec![vec![Value::F64(*value)]]),
            },
            Value::OptionI32(value) => match value {
                None => Ok(vec![vec![Value::None]]),
                Some(value) => Ok(vec![vec![Value::I32(*value)]]),
            },
            Value::OptionString(value) => match value {
                None => Ok(vec![vec![Value::None]]),
                Some(value) => Ok(vec![vec![Value::String(value.to_string())]]),
            },
            Value::OptionBool(value) => match value {
                None => Ok(vec![vec![Value::None]]),
                Some(value) => Ok(vec![vec![Value::Bool(*value)]]),
            },
            Value::VecValue(vec) => Ok(vec![vec.clone()]),
            Value::OptionVecValue(value) => match value {
                None => Ok(vec![vec![Value::None]]),
                Some(value) => Ok(vec![value.clone()]),
            },
            Value::AreaValue(value) => Ok(value.clone()),
            Value::OptionAreaValue(value) => match value {
                None => Ok(vec![vec![Value::None]]),
                Some(value) => Ok(value.clone()),
            },
            Value::None => Ok(vec![vec![Value::None]]),
            Value::ChronoDateTime(value) => Ok(vec![vec![Value::ChronoDateTime(*value)]]),
            Value::OptionChronoDateTime(value) => match value {
                None => Ok(vec![vec![Value::None]]),
                Some(value) => Ok(vec![vec![Value::ChronoDateTime(*value)]]),
            },
            Value::OptionTime(value) => match value {
                None => Ok(vec![vec![Value::None]]),
                Some(value) => Ok(vec![vec![Value::Time(*value)]]),
            },
            Value::Time(value) => Ok(vec![vec![Value::Time(*value)]]),
            Value::Error(e) => Ok(vec![vec![Value::Error(*e)]]),
        }
    }

    pub fn option_area_of_value(
        &self,
    ) -> Result<Option<Vec<Vec<Value>>>, Box<dyn Error + Send + Sync>> {
        match self {
            Value::F64(value) => Ok(Some(vec![vec![Value::F64(*value)]])),
            Value::I32(value) => Ok(Some(vec![vec![Value::I32(*value)]])),
            Value::String(value) => Ok(Some(vec![vec![Value::String(value.to_string())]])),
            Value::Bool(value) => Ok(Some(vec![vec![Value::Bool(*value)]])),
            Value::OptionF64(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(vec![vec![Value::F64(*value)]])),
            },
            Value::OptionI32(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(vec![vec![Value::I32(*value)]])),
            },
            Value::OptionString(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(vec![vec![Value::String(value.to_string())]])),
            },
            Value::OptionBool(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(vec![vec![Value::Bool(*value)]])),
            },
            Value::VecValue(vec) => Ok(Some(vec![vec.clone()])),
            Value::OptionVecValue(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(vec![value.clone()])),
            },
            Value::AreaValue(value) => Ok(Some(value.clone())),
            Value::OptionAreaValue(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(value.clone())),
            },
            Value::None => Ok(None),
            Value::ChronoDateTime(value) => Ok(Some(vec![vec![Value::ChronoDateTime(*value)]])),
            Value::OptionChronoDateTime(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(vec![vec![Value::ChronoDateTime(*value)]])),
            },
            Value::OptionTime(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(vec![vec![Value::Time(*value)]])),
            },
            Value::Time(value) => Ok(Some(vec![vec![Value::Time(*value)]])),
            Value::Error(e) => Ok(Some(vec![vec![Value::Error(*e)]])),
        }
    }

    /// [`area_of_value`](Self::area_of_value), moving a range's cells out instead of copying them.
    /// [`into_area_of_value`](Self::into_area_of_value) without copying a range's cells.
    pub fn area_ref(&self) -> Result<AreaRef<'_>, Box<dyn Error + Send + Sync>> {
        Ok(match self {
            Value::VecValue(vec) | Value::OptionVecValue(Some(vec)) => AreaRef::Row(vec),
            Value::AreaValue(area) | Value::OptionAreaValue(Some(area)) => AreaRef::Rows(area),
            other => AreaRef::Owned(other.area_of_value()?),
        })
    }

    /// [`into_option_area_of_value`](Self::into_option_area_of_value) without copying a range's
    /// cells.
    pub fn option_area_ref(&self) -> Result<Option<AreaRef<'_>>, Box<dyn Error + Send + Sync>> {
        Ok(match self {
            Value::VecValue(vec) | Value::OptionVecValue(Some(vec)) => Some(AreaRef::Row(vec)),
            Value::AreaValue(area) | Value::OptionAreaValue(Some(area)) => {
                Some(AreaRef::Rows(area))
            }
            other => other.option_area_of_value()?.map(AreaRef::Owned),
        })
    }

    /// [`into_flattened_vec_value`](Self::into_flattened_vec_value) without copying a range's
    /// cells: borrowed when the value is a range, owned otherwise.
    pub fn flattened_ref(&self) -> Result<FlatRef<'_>, Box<dyn Error + Send + Sync>> {
        Ok(match self {
            Value::VecValue(cells) | Value::OptionVecValue(Some(cells)) => {
                FlatRef::Borrowed(cells.iter().collect())
            }
            Value::AreaValue(area) | Value::OptionAreaValue(Some(area)) => {
                FlatRef::Borrowed(area.iter().flatten().collect())
            }
            other => FlatRef::Owned(other.area_of_value()?.into_iter().flatten().collect()),
        })
    }

    pub fn into_area_of_value(self) -> Result<Vec<Vec<Value>>, Box<dyn Error + Send + Sync>> {
        match self {
            Value::VecValue(vec) | Value::OptionVecValue(Some(vec)) => Ok(vec![vec]),
            Value::AreaValue(area) | Value::OptionAreaValue(Some(area)) => Ok(area),
            other => other.area_of_value(),
        }
    }

    /// Calls `visit` on each cell [`area_of_value`](Self::area_of_value) would give, in the same
    /// order, without copying a range's cells.
    ///
    /// # Errors
    /// The error `area_of_value` gives, before any cell is visited.
    pub fn for_each_cell(
        &self,
        mut visit: impl FnMut(&Value),
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        match self {
            Value::VecValue(cells) | Value::OptionVecValue(Some(cells)) => {
                cells.iter().for_each(visit)
            }
            Value::AreaValue(rows) | Value::OptionAreaValue(Some(rows)) => {
                rows.iter().flatten().for_each(visit)
            }
            other => other.area_of_value()?.iter().flatten().for_each(&mut visit),
        }
        Ok(())
    }

    /// The number of cells [`area_of_value`](Self::area_of_value) would give for which `test`
    /// holds, without copying a range's cells; 0 when `area_of_value` fails.
    pub fn count_cells(&self, mut test: impl FnMut(&Value) -> bool) -> usize {
        let mut count = 0;
        let visited = self.count_cells_into(&mut count, &mut test);
        if visited.is_ok() {
            count
        } else {
            0
        }
    }

    /// Adds the cells to `count`. A range worked out by a formula (`COUNT(OFFSET(A1,0,0,4,2))`) can be a cell of the list given.
    fn count_cells_into(
        &self,
        count: &mut usize,
        test: &mut dyn FnMut(&Value) -> bool,
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        self.for_each_cell(|cell| {
            if cell.is_array() || cell.is_area() {
                // Only a list or a grid of cells comes here, which always gives its cells.
                let _ = cell.count_cells_into(count, test);
            } else if test(cell) {
                *count += 1;
            }
        })
    }

    /// [`option_area_of_value`](Self::option_area_of_value), moving a range's cells out instead
    /// of copying them.
    pub fn into_option_area_of_value(
        self,
    ) -> Result<Option<Vec<Vec<Value>>>, Box<dyn Error + Send + Sync>> {
        match self {
            Value::VecValue(vec) | Value::OptionVecValue(Some(vec)) => Ok(Some(vec![vec])),
            Value::AreaValue(area) | Value::OptionAreaValue(Some(area)) => Ok(Some(area)),
            other => other.option_area_of_value(),
        }
    }

    pub fn option_vec_of_value(&self) -> Result<Option<Vec<Value>>, Box<dyn Error + Send + Sync>> {
        match self {
            Value::F64(value) => Ok(Some(vec![Value::F64(*value)])),
            Value::I32(value) => Ok(Some(vec![Value::I32(*value)])),
            Value::String(value) => Ok(Some(vec![Value::String(value.to_string())])),
            Value::Bool(value) => Ok(Some(vec![Value::Bool(*value)])),
            Value::OptionF64(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(vec![Value::F64(*value)])),
            },
            Value::OptionI32(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(vec![Value::I32(*value)])),
            },
            Value::OptionString(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(vec![Value::String(value.to_string())])),
            },
            Value::OptionBool(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(vec![Value::Bool(*value)])),
            },
            Value::VecValue(vec) => Ok(Some(vec.clone())),
            Value::OptionVecValue(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(value.clone())),
            },
            Value::AreaValue(value) => {
                let value = value.iter().flat_map(|row| row.iter().cloned()).collect();
                Ok(Some(value))
            }
            Value::OptionAreaValue(value) => match value {
                None => Ok(None),
                Some(value) => {
                    let value = value.iter().flat_map(|row| row.iter().cloned()).collect();
                    Ok(Some(value))
                }
            },
            Value::None => Ok(None),
            Value::ChronoDateTime(value) => Ok(Some(vec![Value::ChronoDateTime(*value)])),
            Value::OptionChronoDateTime(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(vec![Value::ChronoDateTime(*value)])),
            },
            Value::OptionTime(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(vec![Value::Time(*value)])),
            },
            Value::Time(value) => Ok(Some(vec![Value::Time(*value)])),
            Value::Error(e) => Ok(Some(vec![Value::Error(*e)])),
        }
    }

    pub fn area_of_f64(
        &self,
        value_format: &ValueFormat,
    ) -> Result<Vec<Vec<f64>>, Box<dyn Error + Send + Sync>> {
        match self {
            Value::F64(value) => Ok(vec![vec![*value]]),
            Value::I32(_value) => Ok(vec![vec![self.f64(value_format)?]]),
            Value::String(_value) => Ok(vec![vec![self.f64(value_format)?]]),
            Value::Bool(_value) => Ok(vec![vec![self.f64(value_format)?]]),
            Value::OptionF64(value) => match value {
                None => Err("Value cannot be None".into()),
                Some(_value) => Ok(vec![vec![self.f64(value_format)?]]),
            },
            Value::OptionI32(value) => match value {
                None => Err("Value cannot be None".into()),
                Some(_value) => Ok(vec![vec![self.f64(value_format)?]]),
            },
            Value::OptionString(value) => match value {
                None => Err("Value cannot be None".into()),
                Some(_value) => Ok(vec![vec![self.f64(value_format)?]]),
            },
            Value::OptionBool(value) => match value {
                None => Err("Value cannot be None".into()),
                Some(_value) => Ok(vec![vec![self.f64(value_format)?]]),
            },
            Value::VecValue(value) => Ok(vec![coerce_list(value, |val| val.f64(value_format))?]),
            Value::OptionVecValue(value) => match value {
                None => Err("Value cannot be None".into()),
                Some(value) => Ok(vec![coerce_list(value, |val| val.f64(value_format))?]),
            },
            Value::AreaValue(value) => coerce_area(value, |val| val.f64(value_format)),
            Value::OptionAreaValue(value) => match value {
                None => Err("Value cannot be None".into()),
                Some(value) => coerce_area(value, |val| val.f64(value_format)),
            },
            // A blank cell or a left-out argument, as Excel reads it.
            Value::None => Ok(vec![vec![0.0]]),
            Value::ChronoDateTime(_value) => Ok(vec![vec![self.f64(value_format)?]]),
            Value::OptionChronoDateTime(value) => match value {
                None => Err("Value cannot be None".into()),
                Some(_value) => Ok(vec![vec![self.f64(value_format)?]]),
            },
            Value::OptionTime(value) => match value {
                None => Err("Value cannot be None".into()),
                Some(_value) => Ok(vec![vec![self.f64(value_format)?]]),
            },
            Value::Time(_value) => Ok(vec![vec![self.f64(value_format)?]]),
            Value::Error(e) => Err(err_to_box(*e)),
        }
    }

    pub fn area_of_date_time(
        &self,
        value_format: &ValueFormat,
    ) -> Result<Vec<Vec<DateTime<Utc>>>, Box<dyn Error + Send + Sync>> {
        match self {
            Value::F64(value) => Ok(vec![vec![excel_to_date_time(
                *value,
                value_format.date_semantics(),
            )?]]),
            Value::I32(value) => Ok(vec![vec![excel_to_date_time(
                float(*value, &value_format.decimal_separator)?,
                value_format.date_semantics(),
            )?]]),
            Value::String(value) => Ok(vec![vec![force_string_to_date_time(
                value,
                &value_format.decimal_separator,
                value_format.date_semantics(),
            )?]]),
            Value::Bool(_value) => Err("Cannot convert boolean to date time value".into()),
            Value::OptionF64(value) => match value {
                None => Err("Value cannot be None".into()),
                Some(value) => Ok(vec![vec![excel_to_date_time(
                    *value,
                    value_format.date_semantics(),
                )?]]),
            },
            Value::OptionI32(value) => match value {
                None => Err("Value cannot be None".into()),
                Some(value) => Ok(vec![vec![excel_to_date_time(
                    float(*value, &value_format.decimal_separator)?,
                    value_format.date_semantics(),
                )?]]),
            },
            Value::OptionString(value) => match value {
                None => Err("Value cannot be None".into()),
                Some(value) => Ok(vec![vec![force_string_to_date_time(
                    value,
                    &value_format.decimal_separator,
                    value_format.date_semantics(),
                )?]]),
            },
            Value::OptionBool(_value) => Err("Cannot convert boolean to date time value".into()),
            Value::VecValue(value) => {
                Ok(vec![coerce_list(value, |val| val.date_time(value_format))?])
            }
            Value::OptionVecValue(value) => match value {
                None => Err("Value cannot be None".into()),
                Some(value) => Ok(vec![coerce_list(value, |val| val.date_time(value_format))?]),
            },
            Value::AreaValue(value) => coerce_area(value, |val| val.date_time(value_format)),
            Value::OptionAreaValue(value) => match value {
                None => Err("Value cannot be None".into()),
                Some(value) => coerce_area(value, |val| val.date_time(value_format)),
            },
            Value::None => Err("Value cannot be None".into()),
            Value::ChronoDateTime(value) => Ok(vec![vec![*value]]),
            Value::OptionChronoDateTime(value) => match value {
                None => Err("Value cannot be None".into()),
                Some(value) => Ok(vec![vec![*value]]),
            },
            Value::OptionTime(value) => match value {
                None => Err("Value cannot be None".into()),
                Some(value) => Ok(vec![vec![time_to_date_time(*value)?]]),
            },
            Value::Time(value) => Ok(vec![vec![time_to_date_time(*value)?]]),
            Value::Error(e) => Err(err_to_box(*e)),
        }
    }

    pub fn area_of_bool(
        &self,
        value_format: &ValueFormat,
    ) -> Result<Vec<Vec<bool>>, Box<dyn Error + Send + Sync>> {
        match self {
            Value::F64(_value) => Ok(vec![vec![self.bool(value_format)?]]),
            Value::I32(_value) => Ok(vec![vec![self.bool(value_format)?]]),
            Value::String(_value) => Ok(vec![vec![self.bool(value_format)?]]),
            Value::Bool(value) => Ok(vec![vec![*value]]),
            Value::OptionF64(value) => match value {
                None => Err("Value cannot be None".into()),
                Some(_value) => Ok(vec![vec![self.bool(value_format)?]]),
            },
            Value::OptionI32(value) => match value {
                None => Err("Value cannot be None".into()),
                Some(_value) => Ok(vec![vec![self.bool(value_format)?]]),
            },
            Value::OptionString(value) => match value {
                None => Err("Value cannot be None".into()),
                Some(_value) => Ok(vec![vec![self.bool(value_format)?]]),
            },
            Value::OptionBool(value) => match value {
                None => Err("Value cannot be None".into()),
                Some(_value) => Ok(vec![vec![self.bool(value_format)?]]),
            },
            Value::VecValue(value) => Ok(vec![coerce_list(value, |val| val.bool(value_format))?]),
            Value::OptionVecValue(value) => match value {
                None => Err("Value cannot be None".into()),
                Some(value) => Ok(vec![coerce_list(value, |val| val.bool(value_format))?]),
            },
            Value::AreaValue(value) => coerce_area(value, |val| val.bool(value_format)),
            Value::OptionAreaValue(value) => match value {
                None => Err("Value cannot be None".into()),
                Some(value) => coerce_area(value, |val| val.bool(value_format)),
            },
            // A blank cell or a left-out argument, as Excel reads it.
            Value::None => Ok(vec![vec![false]]),
            Value::ChronoDateTime(_value) => Ok(vec![vec![self.bool(value_format)?]]),
            Value::OptionChronoDateTime(value) => match value {
                None => Err("Value cannot be None".into()),
                Some(_value) => Ok(vec![vec![self.bool(value_format)?]]),
            },
            Value::OptionTime(value) => match value {
                None => Err("Value cannot be None".into()),
                Some(_value) => Ok(vec![vec![self.bool(value_format)?]]),
            },
            Value::Time(_value) => Ok(vec![vec![self.bool(value_format)?]]),
            Value::Error(e) => Err(err_to_box(*e)),
        }
    }

    pub fn area_of_string(
        &self,
        value_format: &ValueFormat,
    ) -> Result<Vec<Vec<String>>, Box<dyn Error + Send + Sync>> {
        match self {
            Value::F64(_value) => Ok(vec![vec![self.string(value_format)?]]),
            Value::I32(_value) => Ok(vec![vec![self.string(value_format)?]]),
            Value::String(value) => Ok(vec![vec![value.to_owned()]]),
            Value::Bool(_value) => Ok(vec![vec![self.string(value_format)?]]),
            Value::OptionF64(value) => match value {
                None => Ok(vec![vec![String::new()]]),
                Some(_value) => Ok(vec![vec![self.string(value_format)?]]),
            },
            Value::OptionI32(value) => match value {
                None => Ok(vec![vec![String::new()]]),
                Some(_value) => Ok(vec![vec![self.string(value_format)?]]),
            },
            Value::OptionString(value) => match value {
                None => Ok(vec![vec![String::new()]]),
                Some(_value) => Ok(vec![vec![self.string(value_format)?]]),
            },
            Value::OptionBool(value) => match value {
                None => Ok(vec![vec![String::new()]]),
                Some(_value) => Ok(vec![vec![self.string(value_format)?]]),
            },
            Value::VecValue(value) => Ok(vec![coerce_list(value, |val| val.string(value_format))?]),
            Value::OptionVecValue(value) => match value {
                None => Err("Value cannot be None".into()),
                Some(value) => Ok(vec![coerce_list(value, |val| val.string(value_format))?]),
            },
            Value::AreaValue(value) => coerce_area(value, |val| val.string(value_format)),
            Value::OptionAreaValue(value) => match value {
                None => Err("Value cannot be None".into()),
                Some(value) => coerce_area(value, |val| val.string(value_format)),
            },
            Value::None => Ok(vec![vec![String::new()]]),
            Value::ChronoDateTime(_value) => Ok(vec![vec![self.string(value_format)?]]),
            Value::OptionChronoDateTime(value) => match value {
                None => Err("Value cannot be None".into()),
                Some(_value) => Ok(vec![vec![self.string(value_format)?]]),
            },
            Value::OptionTime(value) => match value {
                None => Err("Value cannot be None".into()),
                Some(_value) => Ok(vec![vec![self.string(value_format)?]]),
            },
            Value::Time(_value) => Ok(vec![vec![self.string(value_format)?]]),
            Value::Error(e) => Err(err_to_box(*e)),
        }
    }

    pub fn option_area_of_f64(
        &self,
        value_format: &ValueFormat,
    ) -> Result<Option<Vec<Vec<f64>>>, Box<dyn Error + Send + Sync>> {
        match self {
            Value::F64(value) => Ok(Some(vec![vec![*value]])),
            Value::I32(_value) => Ok(Some(vec![vec![self.f64(value_format)?]])),
            Value::String(_value) => Ok(Some(vec![vec![self.f64(value_format)?]])),
            Value::Bool(_value) => Ok(Some(vec![vec![self.f64(value_format)?]])),
            Value::OptionF64(value) => match value {
                None => Ok(None),
                Some(_value) => Ok(Some(vec![vec![self.f64(value_format)?]])),
            },
            Value::OptionI32(value) => match value {
                None => Ok(None),
                Some(_value) => Ok(Some(vec![vec![self.f64(value_format)?]])),
            },
            Value::OptionString(value) => match value {
                None => Ok(None),
                Some(_value) => Ok(Some(vec![vec![self.f64(value_format)?]])),
            },
            Value::OptionBool(value) => match value {
                None => Ok(None),
                Some(_value) => Ok(Some(vec![vec![self.f64(value_format)?]])),
            },
            Value::VecValue(value) => {
                Ok(Some(vec![coerce_list(value, |val| val.f64(value_format))?]))
            }
            Value::OptionVecValue(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(vec![coerce_list(value, |val| val.f64(value_format))?])),
            },
            Value::AreaValue(value) => Ok(Some(coerce_area(value, |val| val.f64(value_format))?)),
            Value::OptionAreaValue(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(coerce_area(value, |val| val.f64(value_format))?)),
            },
            Value::None => Ok(None),
            Value::ChronoDateTime(_value) => Ok(Some(vec![vec![self.f64(value_format)?]])),
            Value::OptionChronoDateTime(value) => match value {
                None => Ok(None),
                Some(_value) => Ok(Some(vec![vec![self.f64(value_format)?]])),
            },
            Value::OptionTime(value) => match value {
                None => Ok(None),
                Some(_value) => Ok(Some(vec![vec![self.f64(value_format)?]])),
            },
            Value::Time(_value) => Ok(Some(vec![vec![self.f64(value_format)?]])),
            Value::Error(e) => Err(err_to_box(*e)),
        }
    }

    /// A whole number, as `i32` reads it, that can be past 2,147,483,647 (to 9,223,372,036,854,775,807).
    pub fn i64(&self, value_format: &ValueFormat) -> Result<i64, Box<dyn Error + Send + Sync>> {
        self.i32(value_format).map(i64::from).or_else(|error| {
            let large = self.f64(value_format).ok().filter(|n| is_large(*n));
            large.and_then(whole_i64).ok_or(error)
        })
    }

    /// `option_i32` with the numbers of `i64`.
    pub fn option_i64(
        &self,
        value_format: &ValueFormat,
    ) -> Result<Option<i64>, Box<dyn Error + Send + Sync>> {
        match self.option_i32(value_format) {
            Ok(value) => Ok(value.map(i64::from)),
            Err(error) => {
                let large = self.option_f64(value_format).ok().flatten();
                let large = large.filter(|n| is_large(*n)).and_then(whole_i64);
                large.map(Some).ok_or(error)
            }
        }
    }

    /// `vec_i32` with the numbers of `i64`.
    pub fn vec_i64(
        &self,
        value_format: &ValueFormat,
    ) -> Result<Vec<i64>, Box<dyn Error + Send + Sync>> {
        match self.vec_i32(value_format) {
            Ok(values) => Ok(values.into_iter().map(i64::from).collect()),
            Err(error) => {
                let values = self.vec_f64(value_format).unwrap_or_default();
                if !values.iter().any(|n| is_large(*n)) {
                    return Err(error);
                }
                values
                    .into_iter()
                    .map(whole_i64)
                    .collect::<Option<_>>()
                    .ok_or(error)
            }
        }
    }

    /// `area_i32` with the numbers of `i64`.
    pub fn area_i64(
        &self,
        value_format: &ValueFormat,
    ) -> Result<Vec<Vec<i64>>, Box<dyn Error + Send + Sync>> {
        match self.area_i32(value_format) {
            Ok(rows) => Ok(rows
                .into_iter()
                .map(|row| row.into_iter().map(i64::from).collect())
                .collect()),
            Err(error) => {
                let rows = self.area_f64(value_format).unwrap_or_default();
                if !rows.iter().flatten().any(|n| is_large(*n)) {
                    return Err(error);
                }
                rows.into_iter()
                    .map(|row| row.into_iter().map(whole_i64).collect())
                    .collect::<Option<_>>()
                    .ok_or(error)
            }
        }
    }

    pub fn area_of_i32(
        &self,
        value_format: &ValueFormat,
    ) -> Result<Vec<Vec<i32>>, Box<dyn Error + Send + Sync>> {
        match self {
            Value::F64(_value) => Ok(vec![vec![self.i32(value_format)?]]),
            Value::I32(value) => Ok(vec![vec![*value]]),
            Value::String(_value) => Ok(vec![vec![self.i32(value_format)?]]),
            Value::Bool(_value) => Ok(vec![vec![self.i32(value_format)?]]),
            Value::OptionF64(value) => match value {
                None => Err("Value cannot be None".into()),
                Some(_value) => Ok(vec![vec![self.i32(value_format)?]]),
            },
            Value::OptionI32(value) => match value {
                None => Err("Value cannot be None".into()),
                Some(value) => Ok(vec![vec![*value]]),
            },
            Value::OptionString(value) => match value {
                None => Err("Value cannot be None".into()),
                Some(_value) => Ok(vec![vec![self.i32(value_format)?]]),
            },
            Value::OptionBool(value) => match value {
                None => Err("Value cannot be None".into()),
                Some(_value) => Ok(vec![vec![self.i32(value_format)?]]),
            },
            Value::VecValue(value) => Ok(vec![coerce_list(value, |val| val.i32(value_format))?]),
            Value::OptionVecValue(value) => match value {
                None => Err("Value cannot be None".into()),
                Some(value) => Ok(vec![coerce_list(value, |val| val.i32(value_format))?]),
            },
            Value::AreaValue(value) => coerce_area(value, |val| val.i32(value_format)),
            Value::OptionAreaValue(value) => match value {
                None => Err("Value cannot be None".into()),
                Some(value) => coerce_area(value, |val| val.i32(value_format)),
            },
            // A blank cell or a left-out argument, as Excel reads it.
            Value::None => Ok(vec![vec![0]]),
            Value::ChronoDateTime(_value) => Ok(vec![vec![self.i32(value_format)?]]),
            Value::OptionChronoDateTime(value) => match value {
                None => Err("Value cannot be None".into()),
                Some(_value) => Ok(vec![vec![self.i32(value_format)?]]),
            },
            Value::OptionTime(value) => match value {
                None => Err("Value cannot be None".into()),
                Some(_value) => Ok(vec![vec![self.i32(value_format)?]]),
            },
            Value::Time(_value) => Ok(vec![vec![self.i32(value_format)?]]),
            Value::Error(e) => Err(err_to_box(*e)),
        }
    }

    pub fn option_area_of_i32(
        &self,
        value_format: &ValueFormat,
    ) -> Result<Option<Vec<Vec<i32>>>, Box<dyn Error + Send + Sync>> {
        match self {
            Value::F64(_value) => Ok(Some(vec![vec![self.i32(value_format)?]])),
            Value::I32(value) => Ok(Some(vec![vec![*value]])),
            Value::String(_value) => Ok(Some(vec![vec![self.i32(value_format)?]])),
            Value::Bool(_value) => Ok(Some(vec![vec![self.i32(value_format)?]])),
            Value::OptionF64(value) => match value {
                None => Ok(None),
                Some(_value) => Ok(Some(vec![vec![self.i32(value_format)?]])),
            },
            Value::OptionI32(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(vec![vec![*value]])),
            },
            Value::OptionString(value) => match value {
                None => Ok(None),
                Some(_value) => Ok(Some(vec![vec![self.i32(value_format)?]])),
            },
            Value::OptionBool(value) => match value {
                None => Ok(None),
                Some(_value) => Ok(Some(vec![vec![self.i32(value_format)?]])),
            },
            Value::VecValue(value) => {
                Ok(Some(vec![coerce_list(value, |val| val.i32(value_format))?]))
            }
            Value::OptionVecValue(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(vec![coerce_list(value, |val| val.i32(value_format))?])),
            },
            Value::AreaValue(value) => Ok(Some(coerce_area(value, |val| val.i32(value_format))?)),
            Value::OptionAreaValue(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(coerce_area(value, |val| val.i32(value_format))?)),
            },
            Value::None => Ok(None),
            Value::ChronoDateTime(_value) => Ok(Some(vec![vec![self.i32(value_format)?]])),
            Value::OptionChronoDateTime(value) => match value {
                None => Ok(None),
                Some(_value) => Ok(Some(vec![vec![self.i32(value_format)?]])),
            },
            Value::OptionTime(value) => match value {
                None => Ok(None),
                Some(_value) => Ok(Some(vec![vec![self.i32(value_format)?]])),
            },
            Value::Time(_value) => Ok(Some(vec![vec![self.i32(value_format)?]])),
            Value::Error(e) => Err(err_to_box(*e)),
        }
    }

    pub fn option_area_of_bool(
        &self,
        value_format: &ValueFormat,
    ) -> Result<Option<Vec<Vec<bool>>>, Box<dyn Error + Send + Sync>> {
        match self {
            Value::F64(_value) => Ok(Some(vec![vec![self.bool(value_format)?]])),
            Value::I32(_value) => Ok(Some(vec![vec![self.bool(value_format)?]])),
            Value::String(_value) => Ok(Some(vec![vec![self.bool(value_format)?]])),
            Value::Bool(value) => Ok(Some(vec![vec![*value]])),
            Value::OptionF64(value) => match value {
                None => Ok(None),
                Some(_value) => Ok(Some(vec![vec![self.bool(value_format)?]])),
            },
            Value::OptionI32(value) => match value {
                None => Ok(None),
                Some(_value) => Ok(Some(vec![vec![self.bool(value_format)?]])),
            },
            Value::OptionString(value) => match value {
                None => Ok(None),
                Some(_value) => Ok(Some(vec![vec![self.bool(value_format)?]])),
            },
            Value::OptionBool(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(vec![vec![*value]])),
            },
            Value::VecValue(value) => Ok(Some(vec![coerce_list(value, |val| {
                val.bool(value_format)
            })?])),
            Value::OptionVecValue(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(vec![coerce_list(value, |val| {
                    val.bool(value_format)
                })?])),
            },
            Value::AreaValue(value) => Ok(Some(coerce_area(value, |val| val.bool(value_format))?)),
            Value::OptionAreaValue(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(coerce_area(value, |val| val.bool(value_format))?)),
            },
            Value::None => Ok(None),
            Value::ChronoDateTime(_value) => Ok(Some(vec![vec![self.bool(value_format)?]])),
            Value::OptionChronoDateTime(value) => match value {
                None => Ok(None),
                Some(_value) => Ok(Some(vec![vec![self.bool(value_format)?]])),
            },
            Value::OptionTime(value) => match value {
                None => Ok(None),
                Some(_value) => Ok(Some(vec![vec![self.bool(value_format)?]])),
            },
            Value::Time(_value) => Ok(Some(vec![vec![self.bool(value_format)?]])),
            Value::Error(e) => Err(err_to_box(*e)),
        }
    }

    pub fn option_i32(
        &self,
        value_format: &ValueFormat,
    ) -> Result<Option<i32>, Box<dyn Error + Send + Sync>> {
        match self {
            Value::F64(value) => Ok(Some(integer(*value, &value_format.decimal_separator)?)),
            Value::I32(value) => Ok(Some(*value)),
            Value::String(value) => Ok(Some(integer(
                value.as_str(),
                &value_format.decimal_separator,
            )?)),
            Value::Bool(value) => Ok(Some(integer(*value, &value_format.decimal_separator)?)),
            Value::OptionF64(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(integer(*value, &value_format.decimal_separator)?)),
            },
            Value::OptionI32(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(*value)),
            },
            Value::OptionString(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(integer(
                    value.as_str(),
                    &value_format.decimal_separator,
                )?)),
            },
            Value::OptionBool(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(integer(*value, &value_format.decimal_separator)?)),
            },
            Value::VecValue(value) => {
                if value.is_empty() {
                    Ok(None)
                } else {
                    value[0].option_i32(value_format)
                }
            }
            Value::OptionVecValue(value) => match value {
                None => Ok(None),
                Some(value) => {
                    if value.is_empty() {
                        Ok(None)
                    } else {
                        value[0].option_i32(value_format)
                    }
                }
            },
            Value::AreaValue(value) => {
                if !value.is_empty() {
                    if let Some(inside) = value.first() {
                        if !inside.is_empty() {
                            return value[0][0].option_i32(value_format);
                        }
                    }
                }
                Ok(None)
            }
            Value::OptionAreaValue(value) => {
                if let Some(value) = value {
                    if !value.is_empty() {
                        if let Some(inside) = value.first() {
                            if !inside.is_empty() {
                                return value[0][0].option_i32(value_format);
                            }
                        }
                    }
                }

                Ok(None)
            }
            Value::None => Ok(None),
            Value::ChronoDateTime(value) => Ok(Some(integer(
                date_time_to_excel(value, value_format.date_semantics())?,
                &value_format.decimal_separator,
            )?)),
            Value::OptionChronoDateTime(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(integer(
                    date_time_to_excel(value, value_format.date_semantics())?,
                    &value_format.decimal_separator,
                )?)),
            },
            Value::OptionTime(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(integer(
                    time_to_excel(value)?,
                    &value_format.decimal_separator,
                )?)),
            },
            Value::Time(value) => Ok(Some(integer(
                time_to_excel(value)?,
                &value_format.decimal_separator,
            )?)),
            Value::Error(e) => Err(err_to_box(*e)),
        }
    }

    pub fn vec_i32(
        &self,
        value_format: &ValueFormat,
    ) -> Result<Vec<i32>, Box<dyn Error + Send + Sync>> {
        match self {
            Value::F64(value) => Ok(vec![integer(*value, &value_format.decimal_separator)?]),
            Value::I32(value) => Ok(vec![*value]),
            Value::String(value) => Ok(vec![integer(
                value.as_str(),
                &value_format.decimal_separator,
            )?]),
            Value::Bool(value) => Ok(vec![integer(*value, &value_format.decimal_separator)?]),
            Value::OptionF64(value) => match value {
                None => Err("Cannot convert number none to whole number list".into()),
                Some(value) => Ok(vec![integer(*value, &value_format.decimal_separator)?]),
            },
            Value::OptionI32(value) => match value {
                None => Err("Cannot convert whole number none to whole number list".into()),
                Some(value) => Ok(vec![*value]),
            },
            Value::OptionString(value) => match value {
                None => Err("Cannot convert string none to whole number value list".into()),
                Some(value) => Ok(vec![integer(
                    value.as_str(),
                    &value_format.decimal_separator,
                )?]),
            },
            Value::OptionBool(value) => match value {
                None => Err("Cannot convert boolean none to whole number value list".into()),
                Some(value) => Ok(vec![integer(*value, &value_format.decimal_separator)?]),
            },
            Value::VecValue(value) => {
                if value.is_empty() {
                    Err("Cannot convert empty value list to whole number value list".into())
                } else {
                    coerce_list(value, |val| val.i32(value_format))
                }
            }
            Value::OptionVecValue(value) => match value {
                None => Err("Cannot convert none value list to number value list".into()),
                Some(value) => {
                    if value.is_empty() {
                        Err("Cannot convert empty value list to whole number value list".into())
                    } else {
                        coerce_list(value, |val| val.i32(value_format))
                    }
                }
            },
            Value::AreaValue(value) => {
                let values: Vec<i32> = coerce_area(value, |val| val.i32(value_format))?.concat();

                if !values.is_empty() {
                    return Ok(values);
                }
                Err("Cannot convert empty value area to whole number value list".into())
            }
            Value::OptionAreaValue(value) => {
                if let Some(value) = value {
                    let values: Vec<i32> =
                        coerce_area(value, |val| val.i32(value_format))?.concat();

                    if !values.is_empty() {
                        return Ok(values);
                    }
                }
                Err("Cannot convert empty value area to whole number value list".into())
            }
            Value::None => Err("Cannot convert none to whole number value list".into()),
            Value::ChronoDateTime(value) => Ok(vec![integer(
                date_time_to_excel(value, value_format.date_semantics())?,
                &value_format.decimal_separator,
            )?]),
            Value::OptionChronoDateTime(value) => {
                if let Some(value) = value {
                    Ok(vec![integer(
                        date_time_to_excel(value, value_format.date_semantics())?,
                        &value_format.decimal_separator,
                    )?])
                } else {
                    Err("Cannot convert empty date time to whole number value list".into())
                }
            }
            Value::OptionTime(value) => {
                if let Some(value) = value {
                    Ok(vec![integer(
                        time_to_excel(value)?,
                        &value_format.decimal_separator,
                    )?])
                } else {
                    Err("Cannot convert empty time to whole number value list".into())
                }
            }
            Value::Time(value) => Ok(vec![integer(
                time_to_excel(value)?,
                &value_format.decimal_separator,
            )?]),
            Value::Error(e) => Err(err_to_box(*e)),
        }
    }

    pub fn string(
        &self,
        value_format: &ValueFormat,
    ) -> Result<String, Box<dyn Error + Send + Sync>> {
        match self {
            Value::F64(value) => float_to_string(*value, &value_format.decimal_separator),
            Value::I32(value) => Ok(value.to_string()),
            Value::String(value) => Ok(value.to_string()),
            Value::Bool(value) => Ok(if *value { "TRUE" } else { "FALSE" }.to_string()),
            Value::OptionF64(value) => {
                // TODO: PERHAPS THIS SHOULD RETURN AN EMPTY STRING
                match value {
                    None => Ok(String::new()),
                    Some(value) => Ok(float_to_string(*value, &value_format.decimal_separator)?),
                }
            }
            Value::OptionI32(value) => {
                // TODO: PERHAPS THIS SHOULD RETURN AN EMPTY STRING
                match value {
                    None => Ok(String::new()),
                    Some(value) => Ok(value.to_string()),
                }
            }
            Value::OptionString(value) => {
                // TODO: PERHAPS THIS SHOULD RETURN AN EMPTY STRING
                match value {
                    None => Ok(String::new()),
                    Some(value) => Ok(value.to_string()),
                }
            }
            Value::OptionBool(value) => {
                // TODO: PERHAPS THIS SHOULD RETURN AN EMPTY STRING
                match value {
                    None => Ok(String::new()),
                    Some(value) => Ok(value.to_string().to_uppercase()),
                }
            }
            Value::VecValue(value) => {
                // TODO: PERHAPS THIS SHOULD RETURN AN EMPTY STRING
                if value.is_empty() {
                    Err("Cannot convert empty value list to string value".into())
                } else {
                    value[0].string(value_format)
                }
            }
            Value::OptionVecValue(value) => {
                match value {
                    // TODO: PERHAPS THIS SHOULD RETURN AN EMPTY STRING
                    None => Err("Cannot convert none value list to string value".into()),
                    Some(value) => {
                        if value.is_empty() {
                            Err("Cannot convert empty value list to string value".into())
                        } else {
                            value[0].string(value_format)
                        }
                    }
                }
            }
            Value::AreaValue(value) => {
                if !value.is_empty() {
                    if let Some(inside) = value.first() {
                        if !inside.is_empty() {
                            return value[0][0].string(value_format);
                        }
                    }
                }
                // TODO: PERHAPS THIS SHOULD RETURN AN EMPTY STRING
                Err("Cannot convert empty value area to string value".into())
            }
            Value::OptionAreaValue(value) => {
                // TODO: PERHAPS THIS SHOULD RETURN AN EMPTY STRING
                if let Some(value) = value {
                    if !value.is_empty() {
                        if let Some(inside) = value.first() {
                            if !inside.is_empty() {
                                return value[0][0].string(value_format);
                            }
                        }
                    }
                }
                Err("Cannot convert empty value area to string value".into())
            }
            Value::None => Ok(String::new()),
            Value::ChronoDateTime(value) => Ok(date_as_text(value, value_format)?),
            Value::OptionChronoDateTime(value) => {
                if let Some(value) = value {
                    Ok(date_as_text(value, value_format)?)
                } else {
                    Err("Cannot convert emoty date time to string value".into())
                }
            }
            Value::OptionTime(value) => {
                if let Some(value) = value {
                    Ok(time_as_text(value, value_format)?)
                } else {
                    Err("Cannot convert empty time to string value".into())
                }
            }
            Value::Time(value) => Ok(time_as_text(value, value_format)?),
            Value::Error(e) => Err(err_to_box(*e)),
        }
    }

    /// What a lookup in a table looks for, as text: a date as its number, and a number with all its
    /// digits, so that it is found where it was calculated the same way.
    pub fn string_with_excel_date(
        &self,
        value_format: &ValueFormat,
    ) -> Result<String, Box<dyn Error + Send + Sync>> {
        if let Value::F64(number) | Value::OptionF64(Some(number)) = self {
            return Ok(number
                .to_string()
                .replace('.', &value_format.decimal_separator));
        }
        if self.is_datetime() {
            match self {
                Value::OptionChronoDateTime(value) => {
                    return if let Some(value) = value {
                        Ok(date_time_to_excel(value, value_format.date_semantics())?.to_string())
                    } else {
                        Err("Cannot convert an empty datetime to a string value".into())
                    };
                }
                Value::ChronoDateTime(value) => {
                    return Ok(
                        date_time_to_excel(value, value_format.date_semantics())?.to_string()
                    );
                }
                _ => {}
            }
        } else if self.is_time() {
            match self {
                Value::OptionTime(value) => {
                    return if let Some(value) = value {
                        Ok(time_to_excel(value)?.to_string())
                    } else {
                        Err("Cannot convert an empty time to a string value".into())
                    };
                }
                Value::Time(value) => {
                    return Ok(time_to_excel(value)?.to_string());
                }
                _ => {}
            }
        }
        self.string(value_format)
    }

    pub fn option_string(
        &self,
        value_format: &ValueFormat,
    ) -> Result<Option<String>, Box<dyn Error + Send + Sync>> {
        match self {
            Value::F64(value) => Ok(Some(float_to_string(
                *value,
                &value_format.decimal_separator,
            )?)),
            Value::I32(value) => Ok(Some(value.to_string())),
            Value::String(value) => Ok(Some(value.to_string())),
            Value::Bool(value) => Ok(Some(if *value { "TRUE" } else { "FALSE" }.to_string())),
            Value::OptionF64(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(float_to_string(
                    *value,
                    &value_format.decimal_separator,
                )?)),
            },
            Value::OptionI32(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(value.to_string())),
            },
            Value::OptionString(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(value.to_string())),
            },
            Value::OptionBool(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(value.to_string().to_uppercase())),
            },
            Value::VecValue(value) => {
                if value.is_empty() {
                    Ok(None)
                } else {
                    value[0].option_string(value_format)
                }
            }
            Value::OptionVecValue(value) => match value {
                None => Ok(None),
                Some(value) => {
                    if value.is_empty() {
                        Ok(None)
                    } else {
                        value[0].option_string(value_format)
                    }
                }
            },
            Value::AreaValue(value) => {
                if !value.is_empty() {
                    if let Some(inside) = value.first() {
                        if !inside.is_empty() {
                            return value[0][0].option_string(value_format);
                        }
                    }
                }
                Ok(None)
            }
            Value::OptionAreaValue(value) => {
                if let Some(value) = value {
                    if !value.is_empty() {
                        if let Some(inside) = value.first() {
                            if !inside.is_empty() {
                                return value[0][0].option_string(value_format);
                            }
                        }
                    }
                }

                Ok(None)
            }
            Value::None => Ok(None),
            Value::ChronoDateTime(value) => Ok(Some(date_time_to_iso(value))),
            Value::OptionChronoDateTime(value) => {
                if let Some(value) = value {
                    Ok(Some(date_time_to_iso(value)))
                } else {
                    Ok(None)
                }
            }
            Value::OptionTime(value) => {
                if let Some(value) = value {
                    Ok(Some(time_to_iso(value)))
                } else {
                    Ok(None)
                }
            }
            Value::Time(value) => Ok(Some(time_to_iso(value))),
            Value::Error(e) => Err(err_to_box(*e)),
        }
    }

    pub fn vec_string(
        &self,
        value_format: &ValueFormat,
    ) -> Result<Vec<String>, Box<dyn Error + Send + Sync>> {
        match self {
            Value::F64(value) => Ok(vec![float_to_string(
                *value,
                &value_format.decimal_separator,
            )?]),
            Value::I32(value) => Ok(vec![value.to_string()]),
            Value::String(value) => Ok(vec![value.to_string()]),
            Value::Bool(value) => Ok(vec![if *value { "TRUE" } else { "FALSE" }.to_string()]),
            Value::OptionF64(value) => match value {
                None => Ok(vec![String::new()]),
                Some(value) => Ok(vec![float_to_string(
                    *value,
                    &value_format.decimal_separator,
                )?]),
            },
            Value::OptionI32(value) => match value {
                None => Ok(vec![String::new()]),
                Some(value) => Ok(vec![value.to_string()]),
            },
            Value::OptionString(value) => match value {
                None => Ok(vec![String::new()]),
                Some(value) => Ok(vec![value.to_string()]),
            },
            Value::OptionBool(value) => match value {
                None => Ok(vec![String::new()]),
                Some(value) => Ok(vec![value.to_string().to_uppercase()]),
            },
            Value::VecValue(value) => {
                if value.is_empty() {
                    Ok(vec![String::new()])
                } else {
                    // An error cell fails the conversion, as in `vec_f64`, rather than
                    // turning into an empty string that reads as a real result
                    let vector: Vec<String> = value
                        .iter()
                        .map(|val| val.string(value_format))
                        .collect::<Result<_, _>>()?;
                    Ok(vector)
                }
            }
            Value::OptionVecValue(value) => match value {
                None => Ok(vec![String::new()]),
                Some(value) => {
                    if value.is_empty() {
                        Ok(vec![String::new()])
                    } else {
                        let vector: Vec<String> = value
                            .iter()
                            .map(|val| val.string(value_format))
                            .collect::<Result<_, _>>()?;
                        Ok(vector)
                    }
                }
            },
            Value::AreaValue(value) => {
                let values: Vec<String> = value
                    .iter()
                    .flatten()
                    .map(|val| val.string(value_format))
                    .collect::<Result<_, _>>()?;

                if !values.is_empty() {
                    Ok(values)
                } else {
                    Ok(vec![String::new()])
                }
            }
            Value::OptionAreaValue(value) => {
                if let Some(value) = value {
                    let values: Vec<String> = value
                        .iter()
                        .flatten()
                        .map(|val| val.string(value_format))
                        .collect::<Result<_, _>>()?;

                    if !values.is_empty() {
                        return Ok(values);
                    }
                }
                Ok(vec![String::new()])
            }
            Value::None => Ok(vec![String::new()]),
            Value::ChronoDateTime(value) => Ok(vec![date_as_text(value, value_format)?]),
            Value::OptionChronoDateTime(value) => {
                if let Some(value) = value {
                    Ok(vec![date_as_text(value, value_format)?])
                } else {
                    Ok(vec![String::new()])
                }
            }
            Value::OptionTime(value) => {
                if let Some(value) = value {
                    Ok(vec![time_as_text(value, value_format)?])
                } else {
                    Ok(vec![String::new()])
                }
            }
            Value::Time(value) => Ok(vec![time_as_text(value, value_format)?]),
            Value::Error(e) => Err(err_to_box(*e)),
        }
    }

    pub fn raw_string(&self) -> String {
        match self {
            Value::F64(value) => value.to_string(),
            Value::I32(value) => value.to_string(),
            Value::String(value) => value.to_string(),
            Value::Bool(value) => if *value { "TRUE" } else { "FALSE" }.to_string(),
            Value::OptionF64(value) => match value {
                Some(value) => value.to_string(),
                None => "NONE".to_string(),
            },
            Value::OptionI32(value) => match value {
                Some(value) => value.to_string(),
                None => "NONE".to_string(),
            },
            Value::OptionString(value) => match value {
                Some(value) => value.to_string(),
                None => "NONE".to_string(),
            },
            Value::OptionBool(value) => match value {
                Some(value) => value.to_string().to_uppercase(),
                None => "NONE".to_string(),
            },
            Value::VecValue(value) => {
                let list: Vec<String> = value.iter().map(|val| val.raw_string()).collect();
                format!("[{}]", list.join(","))
            }
            Value::OptionVecValue(value) => match value {
                Some(value) => {
                    let list: Vec<String> = value.iter().map(|val| val.raw_string()).collect();
                    format!("[{}]", list.join(","))
                }
                None => "NONE".to_string(),
            },
            Value::AreaValue(value) => {
                let values: Vec<String> = value
                    .iter()
                    .flat_map(|inner_vec| inner_vec.iter().map(|val| val.raw_string()))
                    .collect();

                if !values.is_empty() {
                    return format!("[{}]", values.join(","));
                }

                "NONE".to_string()
            }
            Value::OptionAreaValue(value) => {
                if let Some(value) = value {
                    let values: Vec<String> = value
                        .iter()
                        .flat_map(|inner_vec| inner_vec.iter().map(|val| val.raw_string()))
                        .collect();

                    if !values.is_empty() {
                        return format!("[{}]", values.join(","));
                    }
                }
                "NONE".to_string()
            }
            Value::None => "NONE".to_string(),
            Value::ChronoDateTime(value) => value.to_string(),
            Value::OptionChronoDateTime(value) => {
                if let Some(value) = value {
                    value.to_string()
                } else {
                    "NONE".to_string()
                }
            }
            Value::OptionTime(value) => {
                if let Some(value) = value {
                    time_to_iso(value)
                } else {
                    "NONE".to_string()
                }
            }
            Value::Time(value) => time_to_iso(value),
            Value::Error(e) => e.display().to_string(),
        }
    }

    pub fn bool(&self, value_format: &ValueFormat) -> Result<bool, Box<dyn Error + Send + Sync>> {
        match self {
            Value::F64(value) => boolean(*value, &value_format.decimal_separator),
            Value::I32(value) => boolean(*value, &value_format.decimal_separator),
            Value::String(value) => boolean(value.as_str(), &value_format.decimal_separator),
            Value::Bool(value) => Ok(*value),
            Value::OptionF64(value) => match value {
                None => Err("Cannot convert number none to boolean value".into()),
                Some(value) => boolean(*value, &value_format.decimal_separator),
            },
            Value::OptionI32(value) => match value {
                None => Err("Cannot convert whole number none to boolean value".into()),
                Some(value) => boolean(*value, &value_format.decimal_separator),
            },
            Value::OptionString(value) => match value {
                None => Err("Cannot convert string none to boolean value".into()),
                Some(value) => boolean(value.as_str(), &value_format.decimal_separator),
            },
            Value::OptionBool(value) => match value {
                None => Err("Cannot convert boolean none to boolean value".into()),
                Some(value) => Ok(*value),
            },
            Value::VecValue(value) => {
                if value.is_empty() {
                    Err("Cannot convert empty value list to boolean value".into())
                } else {
                    value[0].bool(value_format)
                }
            }
            Value::OptionVecValue(value) => match value {
                None => Err("Cannot convert none value list to boolean value".into()),
                Some(value) => {
                    if value.is_empty() {
                        Err("Cannot convert empty value list to boolean value".into())
                    } else {
                        value[0].bool(value_format)
                    }
                }
            },
            Value::AreaValue(value) => {
                if !value.is_empty() {
                    if let Some(inside) = value.first() {
                        if !inside.is_empty() {
                            return value[0][0].bool(value_format);
                        }
                    }
                }
                Err("Cannot convert empty value area to boolean value".into())
            }
            Value::OptionAreaValue(value) => {
                if let Some(value) = value {
                    if !value.is_empty() {
                        if let Some(inside) = value.first() {
                            if !inside.is_empty() {
                                return value[0][0].bool(value_format);
                            }
                        }
                    }
                }
                Err("Cannot convert empty value area to boolean value".into())
            }
            // A blank cell or a left-out argument is FALSE, as in Excel.
            Value::None => Ok(false),
            // A date or time is its number: TRUE, but for midnight.
            Value::ChronoDateTime(_)
            | Value::Time(_)
            | Value::OptionChronoDateTime(Some(_))
            | Value::OptionTime(Some(_)) => Ok(self.f64(value_format)? != 0.0),
            Value::OptionChronoDateTime(None) => {
                Err("Cannot convert date time to boolean value".into())
            }
            Value::OptionTime(None) => Err("Cannot convert time to boolean value".into()),
            Value::Error(e) => Err(err_to_box(*e)),
        }
    }

    pub fn option_bool(
        &self,
        value_format: &ValueFormat,
    ) -> Result<Option<bool>, Box<dyn Error + Send + Sync>> {
        match self {
            Value::F64(value) => Ok(Some(boolean(*value, &value_format.decimal_separator)?)),
            Value::I32(value) => Ok(Some(boolean(*value, &value_format.decimal_separator)?)),
            Value::String(value) => Ok(Some(boolean(
                value.as_str(),
                &value_format.decimal_separator,
            )?)),
            Value::Bool(value) => Ok(Some(*value)),
            Value::OptionF64(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(boolean(*value, &value_format.decimal_separator)?)),
            },
            Value::OptionI32(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(boolean(*value, &value_format.decimal_separator)?)),
            },
            Value::OptionString(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(boolean(
                    value.as_str(),
                    &value_format.decimal_separator,
                )?)),
            },
            Value::OptionBool(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(*value)),
            },
            Value::VecValue(value) => {
                if value.is_empty() {
                    Ok(None)
                } else {
                    value[0].option_bool(value_format)
                }
            }
            Value::OptionVecValue(value) => match value {
                None => Ok(None),
                Some(value) => {
                    if value.is_empty() {
                        Ok(None)
                    } else {
                        value[0].option_bool(value_format)
                    }
                }
            },
            Value::AreaValue(value) => {
                if !value.is_empty() {
                    if let Some(inside) = value.first() {
                        if !inside.is_empty() {
                            return value[0][0].option_bool(value_format);
                        }
                    }
                }
                Ok(None)
            }
            Value::OptionAreaValue(value) => {
                if let Some(value) = value {
                    if !value.is_empty() {
                        if let Some(inside) = value.first() {
                            if !inside.is_empty() {
                                return value[0][0].option_bool(value_format);
                            }
                        }
                    }
                }

                Ok(None)
            }
            Value::None => Ok(None),
            Value::OptionChronoDateTime(None) | Value::OptionTime(None) => Ok(None),
            Value::ChronoDateTime(_)
            | Value::Time(_)
            | Value::OptionChronoDateTime(Some(_))
            | Value::OptionTime(Some(_)) => self.bool(value_format).map(Some),
            Value::Error(e) => Err(err_to_box(*e)),
        }
    }

    pub fn option_value(&self) -> Result<Option<Value>, Box<dyn Error + Send + Sync>> {
        match self {
            Value::F64(value) => Ok(Some(Value::F64(*value))),
            Value::I32(value) => Ok(Some(Value::I32(*value))),
            Value::String(value) => Ok(Some(Value::String(value.to_string()))),
            Value::Bool(value) => Ok(Some(Value::Bool(*value))),
            Value::OptionF64(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(Value::F64(*value))),
            },
            Value::OptionI32(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(Value::I32(*value))),
            },
            Value::OptionString(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(Value::String(value.to_string()))),
            },
            Value::OptionBool(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(Value::Bool(*value))),
            },
            Value::VecValue(value) => Ok(Some(Value::VecValue(value.clone()))),
            Value::OptionVecValue(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(Value::VecValue(value.clone()))),
            },
            Value::AreaValue(value) => Ok(Some(Value::AreaValue(value.clone()))),
            Value::OptionAreaValue(value) => match value {
                None => Ok(None),
                Some(value) => Ok(Some(Value::AreaValue(value.clone()))),
            },
            Value::None => Ok(None),
            Value::ChronoDateTime(value) => Ok(Some(Value::ChronoDateTime(*value))),
            Value::OptionChronoDateTime(value) => {
                if let Some(value) = value {
                    Ok(Some(Value::ChronoDateTime(*value)))
                } else {
                    Ok(None)
                }
            }
            Value::OptionTime(value) => {
                if let Some(value) = value {
                    Ok(Some(Value::Time(*value)))
                } else {
                    Ok(None)
                }
            }
            Value::Time(value) => Ok(Some(Value::Time(*value))),
            Value::Error(e) => Ok(Some(Value::Error(*e))),
        }
    }

    pub fn vec_bool(
        &self,
        value_format: &ValueFormat,
    ) -> Result<Vec<bool>, Box<dyn Error + Send + Sync>> {
        match self {
            Value::F64(value) => Ok(vec![boolean(*value, &value_format.decimal_separator)?]),
            Value::I32(value) => Ok(vec![boolean(*value, &value_format.decimal_separator)?]),
            Value::String(value) => Ok(vec![boolean(
                value.as_str(),
                &value_format.decimal_separator,
            )?]),
            Value::Bool(value) => Ok(vec![*value]),
            Value::OptionF64(value) => match value {
                None => Err("Cannot convert number none to boolean value list".into()),
                Some(value) => Ok(vec![boolean(*value, &value_format.decimal_separator)?]),
            },
            Value::OptionI32(value) => match value {
                None => Err("Cannot convert whole number none to boolean value list".into()),
                Some(value) => Ok(vec![boolean(*value, &value_format.decimal_separator)?]),
            },
            Value::OptionString(value) => match value {
                None => Err("Cannot convert string none to boolean value list".into()),
                Some(value) => Ok(vec![boolean(
                    value.as_str(),
                    &value_format.decimal_separator,
                )?]),
            },
            Value::OptionBool(value) => match value {
                None => Err("Cannot convert boolean none to boolean value list".into()),
                Some(value) => Ok(vec![*value]),
            },
            Value::VecValue(value) => {
                if value.is_empty() {
                    Err("Cannot convert empty value list to boolean list".into())
                } else {
                    coerce_list(value, |val| val.bool(value_format))
                }
            }
            Value::OptionVecValue(value) => match value {
                None => Err("Cannot convert none value list to boolean list".into()),
                Some(value) => {
                    if value.is_empty() {
                        Err("Cannot convert empty value list to boolean value list".into())
                    } else {
                        coerce_list(value, |val| val.bool(value_format))
                    }
                }
            },
            Value::AreaValue(value) => {
                let values: Vec<bool> = coerce_area(value, |val| val.bool(value_format))?.concat();

                if !values.is_empty() {
                    return Ok(values);
                }
                Err("Cannot convert empty value area to boolean value list".into())
            }
            Value::OptionAreaValue(value) => {
                if let Some(value) = value {
                    let values: Vec<bool> =
                        coerce_area(value, |val| val.bool(value_format))?.concat();

                    if !values.is_empty() {
                        return Ok(values);
                    }
                }
                Err("Cannot convert empty value area to boolean value list".into())
            }
            Value::None => Err("Cannot convert none to boolean value list".into()),
            Value::ChronoDateTime(_)
            | Value::OptionChronoDateTime(_)
            | Value::OptionTime(_)
            | Value::Time(_) => Ok(vec![self.bool(value_format)?]),
            Value::Error(e) => Err(err_to_box(*e)),
        }
    }

    pub fn area_string(
        &self,
        value_format: &ValueFormat,
    ) -> Result<Vec<Vec<String>>, Box<dyn Error + Send + Sync>> {
        match self {
            Value::F64(value) => Ok(vec![vec![float_to_string(
                *value,
                &value_format.decimal_separator,
            )?]]),
            Value::I32(value) => Ok(vec![vec![value.to_string()]]),
            Value::String(value) => Ok(vec![vec![value.to_string()]]),
            Value::Bool(value) => Ok(vec![
                vec![if *value { "TRUE" } else { "FALSE" }.to_string()],
            ]),
            Value::OptionF64(value) => match value {
                None => Err("Cannot convert number none to string value area".into()),
                Some(value) => Ok(vec![vec![float_to_string(
                    *value,
                    &value_format.decimal_separator,
                )?]]),
            },
            Value::OptionI32(value) => match value {
                None => Err("Cannot convert whole number none to string value area".into()),
                Some(value) => Ok(vec![vec![value.to_string()]]),
            },
            Value::OptionString(value) => match value {
                None => Err("Cannot convert string none to string value array".into()),
                Some(value) => Ok(vec![vec![value.to_string()]]),
            },
            Value::OptionBool(value) => match value {
                None => Err("Cannot convert boolean none to string value area".into()),
                Some(value) => Ok(vec![vec![value.to_string().to_uppercase()]]),
            },
            Value::VecValue(value) => {
                if value.is_empty() {
                    Err("Cannot convert empty value list to string value area".into())
                } else {
                    Ok(vec![coerce_list(value, |val| val.string(value_format))?])
                }
            }
            Value::OptionVecValue(value) => match value {
                None => Err("Cannot convert none value list to string area".into()),
                Some(value) => {
                    if value.is_empty() {
                        Err("Cannot convert empty value list to string value area".into())
                    } else {
                        Ok(vec![coerce_list(value, |val| val.string(value_format))?])
                    }
                }
            },
            Value::AreaValue(value) => {
                let values: Vec<Vec<String>> = coerce_area(value, |val| match val {
                    Value::None => Ok(String::new()),
                    other => other.string(value_format),
                })?;

                if !values.is_empty() {
                    return Ok(values);
                }
                Err("Cannot convert empty value area to string value area".into())
            }
            Value::OptionAreaValue(value) => {
                if let Some(value) = value {
                    let values: Vec<Vec<String>> = coerce_area(value, |val| match val {
                        Value::None => Ok(String::new()),
                        other => other.string(value_format),
                    })?;

                    if !values.is_empty() {
                        return Ok(values);
                    }
                }
                Err("Cannot convert empty value area to string value area".into())
            }
            Value::None => Err("Cannot convert none to string value area".into()),
            Value::ChronoDateTime(value) => Ok(vec![vec![date_as_text(value, value_format)?]]),
            Value::OptionChronoDateTime(value) => match value {
                None => Err("Cannot convert datetime none to string value area".into()),
                Some(value) => Ok(vec![vec![date_as_text(value, value_format)?]]),
            },
            Value::OptionTime(value) => match value {
                None => Err("Cannot convert time none to string value area".into()),
                Some(value) => Ok(vec![vec![time_as_text(value, value_format)?]]),
            },
            Value::Time(value) => Ok(vec![vec![time_as_text(value, value_format)?]]),
            Value::Error(e) => Err(err_to_box(*e)),
        }
    }
    pub fn area_f64(
        &self,
        value_format: &ValueFormat,
    ) -> Result<Vec<Vec<f64>>, Box<dyn Error + Send + Sync>> {
        match self {
            Value::F64(value) => Ok(vec![vec![*value]]),
            Value::I32(value) => Ok(vec![vec![float(*value, &value_format.decimal_separator)?]]),
            Value::String(value) => Ok(vec![vec![float(
                value.as_str(),
                &value_format.decimal_separator,
            )?]]),
            Value::Bool(value) => Ok(vec![vec![float(*value, &value_format.decimal_separator)?]]),
            Value::OptionF64(value) => match value {
                None => Err("Cannot convert float none to number value area".into()),
                Some(value) => Ok(vec![vec![*value]]),
            },
            Value::OptionI32(value) => match value {
                None => Err("Cannot convert integer none to number value area".into()),
                Some(value) => Ok(vec![vec![float(*value, &value_format.decimal_separator)?]]),
            },
            Value::OptionString(value) => match value {
                None => Err("Cannot convert string none to number value area".into()),
                Some(value) => Ok(vec![vec![float(
                    value.as_str(),
                    &value_format.decimal_separator,
                )?]]),
            },
            Value::OptionBool(value) => match value {
                None => Err("Cannot convert boolean none to number value area".into()),
                Some(value) => Ok(vec![vec![float(*value, &value_format.decimal_separator)?]]),
            },
            Value::VecValue(value) => {
                if value.is_empty() {
                    Err("Cannot convert empty value list to number value area".into())
                } else {
                    Ok(coerce_list(value, |val| val.f64(value_format))?
                        .into_iter()
                        .map(|v| vec![v])
                        .collect())
                }
            }
            Value::OptionVecValue(value) => match value {
                None => Err("Cannot convert none value list to number value area".into()),
                Some(value) => {
                    if value.is_empty() {
                        Err("Cannot convert empty value list to number value area".into())
                    } else {
                        Ok(coerce_list(value, |val| val.f64(value_format))?
                            .into_iter()
                            .map(|v| vec![v])
                            .collect())
                    }
                }
            },
            Value::AreaValue(value) => {
                let values: Vec<Vec<f64>> = coerce_area(value, |val| match val {
                    Value::None => Ok(0.0),
                    other => other.f64(value_format),
                })?;

                if !values.is_empty() {
                    return Ok(values);
                }
                Err("Cannot convert empty value area to number value area".into())
            }
            Value::OptionAreaValue(value) => {
                if let Some(value) = value {
                    let values: Vec<Vec<f64>> = coerce_area(value, |val| match val {
                        Value::None => Ok(0.0),
                        other => other.f64(value_format),
                    })?;

                    if !values.is_empty() {
                        return Ok(values);
                    }
                }
                Err("Cannot convert empty value area to number value area".into())
            }
            Value::None => Err("Cannot convert none to number value list".into()),
            Value::ChronoDateTime(value) => Ok(vec![vec![date_time_to_excel(
                value,
                value_format.date_semantics(),
            )?]]),
            Value::OptionChronoDateTime(value) => {
                if let Some(value) = value {
                    Ok(vec![vec![date_time_to_excel(
                        value,
                        value_format.date_semantics(),
                    )?]])
                } else {
                    Err("Cannot convert empty date time to number value area".into())
                }
            }
            Value::OptionTime(value) => {
                if let Some(value) = value {
                    Ok(vec![vec![time_to_excel(value)?]])
                } else {
                    Err("Cannot convert empty time to number value area".into())
                }
            }
            Value::Time(value) => Ok(vec![vec![time_to_excel(value)?]]),
            Value::Error(e) => Err(err_to_box(*e)),
        }
    }

    pub fn area_i32(
        &self,
        value_format: &ValueFormat,
    ) -> Result<Vec<Vec<i32>>, Box<dyn Error + Send + Sync>> {
        match self {
            Value::F64(value) => Ok(vec![vec![integer(
                *value,
                &value_format.decimal_separator,
            )?]]),
            Value::I32(value) => Ok(vec![vec![*value]]),
            Value::String(value) => Ok(vec![vec![integer(
                value.as_str(),
                &value_format.decimal_separator,
            )?]]),
            Value::Bool(value) => Ok(vec![vec![integer(
                *value,
                &value_format.decimal_separator,
            )?]]),
            Value::OptionF64(value) => match value {
                None => Err("Cannot convert float none to number value area".into()),
                Some(value) => Ok(vec![vec![integer(
                    *value,
                    &value_format.decimal_separator,
                )?]]),
            },
            Value::OptionI32(value) => match value {
                None => Err("Cannot convert integer none to number value area".into()),
                Some(value) => Ok(vec![vec![*value]]),
            },
            Value::OptionString(value) => match value {
                None => Err("Cannot convert string none to number value area".into()),
                Some(value) => Ok(vec![vec![integer(
                    value.as_str(),
                    &value_format.decimal_separator,
                )?]]),
            },
            Value::OptionBool(value) => match value {
                None => Err("Cannot convert boolean none to number value area".into()),
                Some(value) => Ok(vec![vec![integer(
                    *value,
                    &value_format.decimal_separator,
                )?]]),
            },
            Value::VecValue(value) => {
                if value.is_empty() {
                    Err("Cannot convert empty value list to number value area".into())
                } else {
                    Ok(coerce_list(value, |val| val.i32(value_format))?
                        .into_iter()
                        .map(|v| vec![v])
                        .collect())
                }
            }
            Value::OptionVecValue(value) => match value {
                None => Err("Cannot convert none value list to number value area".into()),
                Some(value) => {
                    if value.is_empty() {
                        Err("Cannot convert empty value list to number value area".into())
                    } else {
                        Ok(coerce_list(value, |val| val.i32(value_format))?
                            .into_iter()
                            .map(|v| vec![v])
                            .collect())
                    }
                }
            },
            Value::AreaValue(value) => {
                let values: Vec<Vec<i32>> = coerce_area(value, |val| match val {
                    Value::None => Ok(0),
                    other => other.i32(value_format),
                })?;

                if !values.is_empty() {
                    return Ok(values);
                }
                Err("Cannot convert empty value area to number value area".into())
            }
            Value::OptionAreaValue(value) => {
                if let Some(value) = value {
                    let values: Vec<Vec<i32>> = coerce_area(value, |val| match val {
                        Value::None => Ok(0),
                        other => other.i32(value_format),
                    })?;

                    if !values.is_empty() {
                        return Ok(values);
                    }
                }
                Err("Cannot convert empty value area to number value area".into())
            }
            Value::None => Err("Cannot convert none to number value list".into()),
            Value::ChronoDateTime(value) => Ok(vec![vec![integer(
                date_time_to_excel(value, value_format.date_semantics())?,
                &value_format.decimal_separator,
            )?]]),
            Value::OptionChronoDateTime(value) => {
                if let Some(value) = value {
                    Ok(vec![vec![integer(
                        date_time_to_excel(value, value_format.date_semantics())?,
                        &value_format.decimal_separator,
                    )?]])
                } else {
                    Err("Cannot convert empty date time to number value area".into())
                }
            }
            Value::OptionTime(value) => {
                if let Some(value) = value {
                    Ok(vec![vec![integer(
                        time_to_excel(value)?,
                        &value_format.decimal_separator,
                    )?]])
                } else {
                    Err("Cannot convert empty time to number value area".into())
                }
            }
            Value::Time(value) => Ok(vec![vec![integer(
                time_to_excel(value)?,
                &value_format.decimal_separator,
            )?]]),
            Value::Error(e) => Err(err_to_box(*e)),
        }
    }

    pub fn to_flatterned_vec_f64(
        &self,
        value_format: &ValueFormat,
    ) -> Result<Vec<f64>, Box<dyn Error + Send + Sync>> {
        self.flat_f64(value_format)
    }

    /// [`area_f64`](Self::area_f64) as one flat list, without building a row per cell of a
    /// 1-D range. The same cells convert, and fail, as in `area_f64`.
    pub fn flat_f64(
        &self,
        value_format: &ValueFormat,
    ) -> Result<Vec<f64>, Box<dyn Error + Send + Sync>> {
        match self {
            Value::VecValue(value) | Value::OptionVecValue(Some(value)) if !value.is_empty() => {
                coerce_list(value, |val| val.f64(value_format))
            }
            // As `area_f64` reads an area (a blank is 0, the first failure in row order is the
            // error), without a list per row.
            Value::AreaValue(rows) | Value::OptionAreaValue(Some(rows)) if !rows.is_empty() => rows
                .iter()
                .flatten()
                .map(|val| match val {
                    Value::None => Ok(0.0),
                    other => other.f64(value_format).map_err(|_| coercion_error(val)),
                })
                .collect(),
            _ => Ok(self.area_f64(value_format)?.concat()),
        }
    }

    pub fn to_flatterned_vec_i32(
        &self,
        value_format: &ValueFormat,
    ) -> Result<Vec<i32>, Box<dyn Error + Send + Sync>> {
        let array = self.area_i32(value_format)?;
        Ok(array
            .iter()
            .flat_map(|row| row.iter().cloned())
            .collect::<Vec<i32>>())
    }

    pub fn to_flatterned_vec_value(&self) -> Result<Vec<Value>, Box<dyn Error + Send + Sync>> {
        // A range's cells are copied once, rather than copied as an area and then again.
        match self {
            Value::VecValue(cells) | Value::OptionVecValue(Some(cells)) => Ok(cells.clone()),
            Value::AreaValue(rows) | Value::OptionAreaValue(Some(rows)) => {
                Ok(rows.iter().flatten().cloned().collect())
            }
            other => Ok(other.area_of_value()?.into_iter().flatten().collect()),
        }
    }

    /// [`to_flatterned_vec_value`](Self::to_flatterned_vec_value), moving a range's cells out
    /// instead of copying them.
    pub fn into_flattened_vec_value(self) -> Result<Vec<Value>, Box<dyn Error + Send + Sync>> {
        match self {
            Value::VecValue(cells) | Value::OptionVecValue(Some(cells)) => Ok(cells),
            other => Ok(other.into_area_of_value()?.into_iter().flatten().collect()),
        }
    }

    pub fn to_flatterned_vec_date_time(
        &self,
        value_format: &ValueFormat,
    ) -> Result<Vec<DateTime<Utc>>, Box<dyn Error + Send + Sync>> {
        let array = self.area_of_date_time(value_format)?;
        Ok(array
            .iter()
            .flat_map(|row| row.iter().cloned())
            .collect::<Vec<DateTime<Utc>>>())
    }

    /// The cells as a grid, each read by `coerce`. A list is a column, as in [`Value::area_bool`].
    fn area_with<T>(
        &self,
        coerce: impl Fn(&Value) -> EngineResult<T>,
    ) -> EngineResult<Vec<Vec<T>>> {
        let area = match self {
            Value::Error(e) => return Err(err_to_box(*e)),
            Value::VecValue(list) | Value::OptionVecValue(Some(list)) => {
                list.iter().map(|value| vec![value.clone()]).collect()
            }
            other => other.area_of_value()?,
        };
        if area.is_empty() {
            return Err("Cannot convert empty value area".into());
        }
        coerce_area(&area, coerce)
    }

    /// A grid of dates.
    pub fn area_date_time(
        &self,
        value_format: &ValueFormat,
    ) -> Result<Vec<Vec<DateTime<Utc>>>, Box<dyn Error + Send + Sync>> {
        self.area_with(|value| value.date_time(value_format))
    }

    /// A list of dates.
    pub fn vec_date_time(
        &self,
        value_format: &ValueFormat,
    ) -> Result<Vec<DateTime<Utc>>, Box<dyn Error + Send + Sync>> {
        Ok(self.area_date_time(value_format)?.concat())
    }

    /// A grid of times.
    pub fn area_time(
        &self,
        value_format: &ValueFormat,
    ) -> Result<Vec<Vec<NaiveTime>>, Box<dyn Error + Send + Sync>> {
        self.area_with(|value| value.time(value_format))
    }

    /// A list of times.
    pub fn vec_time(
        &self,
        value_format: &ValueFormat,
    ) -> Result<Vec<NaiveTime>, Box<dyn Error + Send + Sync>> {
        Ok(self.area_time(value_format)?.concat())
    }

    pub fn area_bool(
        &self,
        value_format: &ValueFormat,
    ) -> Result<Vec<Vec<bool>>, Box<dyn Error + Send + Sync>> {
        match self {
            Value::F64(value) => Ok(vec![vec![boolean(
                *value,
                &value_format.decimal_separator,
            )?]]),
            Value::I32(value) => Ok(vec![vec![boolean(
                *value,
                &value_format.decimal_separator,
            )?]]),
            Value::String(value) => Ok(vec![vec![boolean(
                value.as_str(),
                &value_format.decimal_separator,
            )?]]),
            Value::Bool(value) => Ok(vec![vec![*value]]),
            Value::OptionF64(value) => match value {
                None => Err("Cannot convert float none to boolean value area".into()),
                Some(value) => Ok(vec![vec![boolean(
                    *value,
                    &value_format.decimal_separator,
                )?]]),
            },
            Value::OptionI32(value) => match value {
                None => Err("Cannot convert integer none to boolean value area".into()),
                Some(value) => Ok(vec![vec![boolean(
                    *value,
                    &value_format.decimal_separator,
                )?]]),
            },
            Value::OptionString(value) => match value {
                None => Err("Cannot convert string none to boolean value area".into()),
                Some(value) => Ok(vec![vec![boolean(
                    value.as_str(),
                    &value_format.decimal_separator,
                )?]]),
            },
            Value::OptionBool(value) => match value {
                None => Err("Cannot convert boolean none to boolean value area".into()),
                Some(value) => Ok(vec![vec![*value]]),
            },
            Value::VecValue(value) => {
                if value.is_empty() {
                    Err("Cannot convert empty value list to boolean value area".into())
                } else {
                    Ok(coerce_list(value, |val| val.bool(value_format))?
                        .into_iter()
                        .map(|v| vec![v])
                        .collect())
                }
            }
            Value::OptionVecValue(value) => match value {
                None => Err("Cannot convert none value list to boolean value area".into()),
                Some(value) => {
                    if value.is_empty() {
                        Err("Cannot convert empty value list to boolean value area".into())
                    } else {
                        Ok(coerce_list(value, |val| val.bool(value_format))?
                            .into_iter()
                            .map(|v| vec![v])
                            .collect())
                    }
                }
            },
            Value::AreaValue(value) => {
                let values: Vec<Vec<bool>> = coerce_area(value, |val| val.bool(value_format))?;

                if !values.is_empty() {
                    return Ok(values);
                }
                Err("Cannot convert empty value area to number value area".into())
            }
            Value::OptionAreaValue(value) => {
                if let Some(value) = value {
                    let values: Vec<Vec<bool>> = coerce_area(value, |val| val.bool(value_format))?;

                    if !values.is_empty() {
                        return Ok(values);
                    }
                }
                Err("Cannot convert empty value area to boolean value area".into())
            }
            Value::None => Err("Cannot convert none to boolean value area".into()),
            Value::ChronoDateTime(_)
            | Value::OptionChronoDateTime(_)
            | Value::OptionTime(_)
            | Value::Time(_) => Ok(vec![vec![self.bool(value_format)?]]),
            Value::Error(e) => Err(err_to_box(*e)),
        }
    }

    pub fn is_none(&self) -> bool {
        match self {
            Value::F64(_) => false,
            Value::I32(_) => false,
            Value::String(_) => false,
            Value::Bool(_) => false,
            Value::OptionF64(value) => value.is_none(),
            Value::OptionI32(value) => value.is_none(),
            Value::OptionString(value) => value.is_none(),
            Value::OptionBool(value) => value.is_none(),
            Value::VecValue(_) => false,
            Value::OptionVecValue(value) => value.is_none(),
            Value::AreaValue(_) => false,
            Value::OptionAreaValue(value) => value.is_none(),
            Value::OptionChronoDateTime(value) => value.is_none(),
            Value::ChronoDateTime(_) => false,
            Value::OptionTime(value) => value.is_none(),
            Value::Time(_) => false,
            Value::None => true,
            Value::Error(_) => false,
        }
    }
}

pub fn f64(value: f64) -> Value {
    Value::F64(value)
}

/// The date and time a text holds: an ISO date, a number, or a date as it is typed in a cell
/// (`1/5/2024`, `5 Jan 2024 13:00`).
fn text_to_date_time(
    text: &str,
    value_format: &ValueFormat,
) -> Result<DateTime<Utc>, Box<dyn Error + Send + Sync>> {
    let dates = value_format.date_semantics();
    force_string_to_date_time(text, &value_format.decimal_separator, dates).or_else(|error| {
        match typed_date_or_time(text, value_format) {
            Some(serial) => excel_to_date_time(serial, dates),
            None => Err(error),
        }
    })
}

/// The time a text holds, also one typed as in a cell (`1:45 PM`), or that of a date and time.
fn text_to_time(
    text: &str,
    value_format: &ValueFormat,
) -> Result<NaiveTime, Box<dyn Error + Send + Sync>> {
    force_string_to_time(text, &value_format.decimal_separator).or_else(|error| {
        match typed_date_or_time(text, value_format) {
            Some(serial) => excel_to_time(serial),
            None => Err(error),
        }
    })
}

pub fn date_time(value: DateTime<Utc>) -> Value {
    Value::ChronoDateTime(value)
}

pub fn time(value: NaiveTime) -> Value {
    Value::Time(value)
}

/// A whole number that a function gives: an `I32` where it fits, as most do.
pub(crate) fn whole(value: f64) -> Value {
    if value.fract() == 0.0 && value.abs() <= f64::from(i32::MAX) {
        Value::I32(value as i32)
    } else {
        Value::F64(value)
    }
}

/// Whether a number has no place in an `i32`.
fn is_large(number: f64) -> bool {
    number < f64::from(i32::MIN) || number > f64::from(i32::MAX)
}

/// The whole part of a number that an `i64` can have.
fn whole_i64(number: f64) -> Option<i64> {
    const LIMIT: f64 = 9_223_372_036_854_775_808.0;
    (-LIMIT..LIMIT).contains(&number).then_some(number as i64)
}

pub fn i32(value: i32) -> Value {
    Value::I32(value)
}

pub fn str(value: &str) -> Value {
    Value::String(value.to_string())
}

pub fn string(value: String) -> Value {
    Value::String(value)
}

pub fn bool(value: bool) -> Value {
    Value::Bool(value)
}

pub fn vec_f64(value: Vec<f64>) -> Value {
    let value_list: Vec<Value> = value.iter().map(|val| Value::F64(*val)).collect();
    Value::VecValue(value_list)
}

pub fn vec_i32(value: Vec<i32>) -> Value {
    let value_list: Vec<Value> = value.iter().map(|val| Value::I32(*val)).collect();
    Value::VecValue(value_list)
}

pub fn vec_string(value: Vec<String>) -> Value {
    let value_list: Vec<Value> = value
        .iter()
        .map(|val| Value::String(val.to_string()))
        .collect();
    Value::VecValue(value_list)
}

pub fn vec_bool(value: Vec<bool>) -> Value {
    let value_list: Vec<Value> = value.iter().map(|val| Value::Bool(*val)).collect();
    Value::VecValue(value_list)
}

pub fn vec_date_time(value: Vec<DateTime<Utc>>) -> Value {
    let value_list: Vec<Value> = value
        .iter()
        .map(|val| Value::ChronoDateTime(*val))
        .collect();
    Value::VecValue(value_list)
}

pub fn vec_time(value: Vec<NaiveTime>) -> Value {
    let value_list: Vec<Value> = value.iter().map(|val| Value::Time(*val)).collect();
    Value::VecValue(value_list)
}

pub fn some_f64(value: f64) -> Value {
    Value::OptionF64(Some(value))
}

pub fn some_i32(value: i32) -> Value {
    Value::OptionI32(Some(value))
}

pub fn some_string(value: String) -> Value {
    Value::OptionString(Some(value))
}

pub fn some_str(value: &str) -> Value {
    Value::OptionString(Some(value.to_string()))
}

pub fn some_bool(value: bool) -> Value {
    Value::OptionBool(Some(value))
}

pub fn none() -> Value {
    Value::None
}

pub fn error(value: ExcelError) -> Value {
    Value::Error(value)
}

/// A number, or `None` for an Excel error (see [`Value::vec_nullable_f64`]).
fn nullable_f64(
    cell: &Value,
    value_format: &ValueFormat,
) -> Result<Option<f64>, Box<dyn Error + Send + Sync>> {
    if crate::excel_error::is_error(cell) {
        return Ok(None);
    }
    let number = cell.f64(value_format)?;
    Ok(number.is_finite().then_some(number))
}

pub fn area_f64(value: Vec<Vec<f64>>) -> Value {
    let values: Vec<Vec<Value>> = value
        .into_iter()
        .map(|inner| inner.into_iter().map(Value::F64).collect::<Vec<Value>>())
        .collect();
    Value::AreaValue(values)
}

pub fn area_i32(value: Vec<Vec<i32>>) -> Value {
    let values: Vec<Vec<Value>> = value
        .into_iter()
        .map(|inner| inner.into_iter().map(Value::I32).collect::<Vec<Value>>())
        .collect();
    Value::AreaValue(values)
}

/// A date as Excel gives it to `&` and the text functions: its number.
fn date_as_text(
    date: &DateTime<Utc>,
    value_format: &ValueFormat,
) -> Result<String, Box<dyn Error + Send + Sync>> {
    float_to_string(
        date_time_to_excel(date, value_format.date_semantics())?,
        &value_format.decimal_separator,
    )
}

/// A time as text: the part of a day it is, `0.25` for 06:00.
fn time_as_text(
    time: &NaiveTime,
    value_format: &ValueFormat,
) -> Result<String, Box<dyn Error + Send + Sync>> {
    float_to_string(time_to_excel(time)?, &value_format.decimal_separator)
}

pub fn area_string(value: Vec<Vec<String>>) -> Value {
    let values: Vec<Vec<Value>> = value
        .into_iter()
        .map(|inner| inner.into_iter().map(Value::String).collect::<Vec<Value>>())
        .collect();
    Value::AreaValue(values)
}

pub fn area_bool(value: Vec<Vec<bool>>) -> Value {
    let values: Vec<Vec<Value>> = value
        .into_iter()
        .map(|inner| inner.into_iter().map(Value::Bool).collect::<Vec<Value>>())
        .collect();
    Value::AreaValue(values)
}

pub fn area_date_time(value: Vec<Vec<DateTime<Utc>>>) -> Value {
    let values: Vec<Vec<Value>> = value
        .into_iter()
        .map(|inner| {
            inner
                .into_iter()
                .map(Value::ChronoDateTime)
                .collect::<Vec<Value>>()
        })
        .collect();
    Value::AreaValue(values)
}

pub fn area_time(value: Vec<Vec<NaiveTime>>) -> Value {
    let values: Vec<Vec<Value>> = value
        .into_iter()
        .map(|inner| inner.into_iter().map(Value::Time).collect::<Vec<Value>>())
        .collect();
    Value::AreaValue(values)
}

/// [`flatten_value_to_partial_vec`] without copying: the same cells, in the same order, borrowed
/// from `value`.
pub fn flatten_value_to_partial_refs(value: &Value) -> Vec<&Value> {
    fn push<'a>(value: &'a Value, out: &mut Vec<&'a Value>) {
        match value {
            Value::VecValue(vec) | Value::OptionVecValue(Some(vec)) => {
                for cell in vec {
                    push(cell, out);
                }
            }
            Value::AreaValue(rows) => out.extend(rows.iter().flatten()),
            other => out.push(other),
        }
    }
    match value {
        // At the top level a list's cells are flattened in turn; an area's rows are joined; any
        // other value is a list of itself. Inside a list, cells are flattened the same way.
        Value::VecValue(_) | Value::OptionVecValue(Some(_)) | Value::AreaValue(_) => {
            let mut out = Vec::new();
            push(value, &mut out);
            out
        }
        other => vec![other],
    }
}

pub fn flatten_value_to_partial_vec(value: Value) -> Vec<Value> {
    /// Whether flattening `value` gives anything other than `vec![value]`.
    fn is_nested(value: &Value) -> bool {
        matches!(
            value,
            Value::VecValue(_) | Value::OptionVecValue(Some(_)) | Value::AreaValue(_)
        )
    }
    match value {
        // A list with no ranges inside is already flat: kept as it is, not rebuilt.
        Value::VecValue(vec) | Value::OptionVecValue(Some(vec)) if !vec.iter().any(is_nested) => {
            vec
        }
        Value::VecValue(vec) => vec
            .into_iter()
            .flat_map(flatten_value_to_partial_vec)
            .collect(),
        Value::OptionVecValue(Some(vec)) => vec
            .into_iter()
            .flat_map(flatten_value_to_partial_vec)
            .collect(),
        Value::AreaValue(vec) => vec.into_iter().flatten().collect(),
        other => vec![other], // For all other types, wrap in a Vec
    }
}

// TODO: STRICT_CONVERSION
pub fn flatten_value_to_vec_f64(
    value: Value,
    value_format: &ValueFormat,
) -> Result<Vec<f64>, Box<dyn Error + Send + Sync>> {
    value.flat_f64(value_format)
}

fn is_pure_string(value: &str) -> bool {
    // A pure string can't be converted to a number or boolean
    number_in(value).is_err() && value.parse::<bool>().is_err()
}

/// Every argument's numbers, converted (for functions such as GCD and SERIESSUM, which Excel
/// gives text converted rather than skipped). A value that does not convert is the function's
/// error, never dropped. Aggregates that skip text read through `aggregate_args` instead.
pub(crate) fn vec_value_to_vec_f64(
    values: Vec<Value>,
    value_format: &ValueFormat,
) -> Result<Vec<f64>, Box<dyn Error + Send + Sync>> {
    let mut numbers = Vec::new();
    for value in values {
        numbers.extend(value.flat_f64(value_format)?);
    }
    Ok(numbers)
}

/// Every argument's whole numbers, converted; a value that does not convert is the function's
/// error, never dropped.
pub(crate) fn vec_value_to_vec_i32(
    values: Vec<Value>,
    value_format: &ValueFormat,
) -> Result<Vec<i32>, Box<dyn Error + Send + Sync>> {
    let mut numbers = Vec::new();
    for value in values {
        numbers.extend(value.area_i32(value_format)?.into_iter().flatten());
    }
    Ok(numbers)
}

/// Every argument's text; a value that does not convert is the function's error, never dropped.
pub(crate) fn vec_value_to_vec_string(
    values: Vec<Value>,
    value_format: &ValueFormat,
) -> Result<Vec<String>, Box<dyn Error + Send + Sync>> {
    let mut texts = Vec::new();
    for value in values {
        texts.extend(value.area_string(value_format)?.into_iter().flatten());
    }
    Ok(texts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{NaiveTime, TimeZone, Utc};

    // Helper function to create a default ValueFormat for testing
    fn default_value_format() -> ValueFormat {
        ValueFormat {
            ..Default::default()
        }
    }

    #[test]
    fn a_whole_number_can_be_past_an_i32() {
        let format = default_value_format();
        let large = 3_000_000_000_i64;
        for value in [
            Value::F64(large as f64),
            Value::String(large.to_string()),
            Value::OptionF64(Some(3e9)),
        ] {
            assert_eq!(value.i64(&format).unwrap(), large);
            assert_eq!(value.option_i64(&format).unwrap(), Some(large));
        }
        assert_eq!(Value::F64(-7.9).i64(&format).unwrap(), -7);
        assert_eq!(Value::Bool(true).i64(&format).unwrap(), 1);
        assert_eq!(Value::None.option_i64(&format).unwrap(), None);
        let row = vec![Value::F64(large as f64), Value::I32(2)];
        assert_eq!(
            Value::VecValue(row.clone()).vec_i64(&format).unwrap(),
            vec![large, 2]
        );
        assert_eq!(
            Value::AreaValue(vec![row]).area_i64(&format).unwrap(),
            vec![vec![large, 2]]
        );

        // What `i32` refuses for another reason stays refused, and its error is kept.
        for value in [
            Value::String("x".into()),
            Value::F64(1e19),
            Value::F64(f64::INFINITY),
        ] {
            assert!(value.i64(&format).is_err(), "{value:?}");
            assert!(value.option_i64(&format).is_err(), "{value:?}");
            assert!(Value::VecValue(vec![value.clone()])
                .vec_i64(&format)
                .is_err());
            assert!(Value::AreaValue(vec![vec![value]])
                .area_i64(&format)
                .is_err());
        }
        let error = Value::Error(ExcelError::Na).i64(&format).unwrap_err();
        assert_eq!(ExcelError::from_err(error.as_ref()), ExcelError::Na);
    }

    #[test]
    fn test_value_creation() {
        // Test creating different Value variants
        let f64_value = f64(42.5);
        let i32_value = i32(42);
        let string_value = string("test".to_string());
        let bool_value = bool(true);
        let none_value = none();

        // Print results
        println!("f64_value: {:?}", f64_value);
        println!("i32_value: {:?}", i32_value);
        println!("string_value: {:?}", string_value);
        println!("bool_value: {:?}", bool_value);
        println!("none_value: {:?}", none_value);

        // Assert the correct types were created
        assert!(matches!(f64_value, Value::F64(_)));
        assert!(matches!(i32_value, Value::I32(_)));
        assert!(matches!(string_value, Value::String(_)));
        assert!(matches!(bool_value, Value::Bool(_)));
        assert!(matches!(none_value, Value::None));
    }

    #[test]
    fn test_value_equality() {
        // Test equality between values
        let value1 = f64(42.0);
        let value2 = f64(42.0);
        let value3 = f64(43.0);
        let value4 = i32(42);

        let result1 = value1 == value2;
        let result2 = value1 == value3;
        let result3 = value1 == value4;

        println!("result1: {}", result1);
        println!("result2: {}", result2);
        println!("result3: {}", result3);

        assert!(result1);
        assert!(!result2);
        assert!(!result3);
    }

    #[test]
    fn test_value_comparison() {
        // Test comparison between values
        let value1 = f64(42.0);
        let value2 = f64(43.0);

        let result1 = value1 < value2;
        let result2 = value1 > value2;

        println!("result1: {}", result1);
        println!("result2: {}", result2);

        assert!(result1);
        assert!(!result2);
    }

    #[test]
    fn test_f64_conversion() {
        let value_format = default_value_format();

        // Test f64 conversion from different Value types
        let f64_value = f64(42.5);
        let i32_value = i32(42);
        let string_value = string("42.5".to_string());
        let bool_value = bool(true);

        let result1 = f64_value.f64(&value_format);
        let result2 = i32_value.f64(&value_format);
        let result3 = string_value.f64(&value_format);
        let result4 = bool_value.f64(&value_format);

        println!("result1: {:?}", result1);
        println!("result2: {:?}", result2);
        println!("result3: {:?}", result3);
        println!("result4: {:?}", result4);

        assert_eq!(result1.unwrap(), 42.5);
        assert_eq!(result2.unwrap(), 42.0);
        assert_eq!(result3.unwrap(), 42.5);
        assert_eq!(result4.unwrap(), 1.0);
    }

    #[test]
    fn test_i32_conversion() {
        let value_format = default_value_format();

        // Test i32 conversion from different Value types
        let f64_value = f64(42.5);
        let i32_value = i32(42);
        let string_value = string("42".to_string());
        let bool_value = bool(true);

        let result1 = f64_value.i32(&value_format);
        let result2 = i32_value.i32(&value_format);
        let result3 = string_value.i32(&value_format);
        let result4 = bool_value.i32(&value_format);

        println!("result1: {:?}", result1);
        println!("result2: {:?}", result2);
        println!("result3: {:?}", result3);
        println!("result4: {:?}", result4);

        assert_eq!(result1.unwrap(), 42); // Rounds down from 42.5
        assert_eq!(result2.unwrap(), 42);
        assert_eq!(result3.unwrap(), 42);
        assert_eq!(result4.unwrap(), 1);
    }

    #[test]
    fn test_string_conversion() {
        let value_format = default_value_format();

        // Test string conversion from different Value types
        let f64_value = f64(42.5);
        let i32_value = i32(42);
        let string_value = string("test".to_string());
        let bool_value = bool(true);

        let result1 = f64_value.string(&value_format);
        let result2 = i32_value.string(&value_format);
        let result3 = string_value.string(&value_format);
        let result4 = bool_value.string(&value_format);

        println!("result1: {:?}", result1);
        println!("result2: {:?}", result2);
        println!("result3: {:?}", result3);
        println!("result4: {:?}", result4);

        assert_eq!(result1.unwrap(), "42.5");
        assert_eq!(result2.unwrap(), "42");
        assert_eq!(result3.unwrap(), "test");
        assert_eq!(result4.unwrap(), "TRUE");
    }

    #[test]
    fn test_bool_conversion() {
        let value_format = default_value_format();

        // Test bool conversion from different Value types
        let f64_value_true = f64(1.0);
        let f64_value_false = f64(0.0);
        let i32_value_true = i32(1);
        let i32_value_false = i32(0);
        let string_value_true = string("true".to_string());
        let string_value_false = string("false".to_string());
        let bool_value_true = bool(true);
        let bool_value_false = bool(false);

        let result1 = f64_value_true.bool(&value_format);
        let result2 = f64_value_false.bool(&value_format);
        let result3 = i32_value_true.bool(&value_format);
        let result4 = i32_value_false.bool(&value_format);
        let result5 = string_value_true.bool(&value_format);
        let result6 = string_value_false.bool(&value_format);
        let result7 = bool_value_true.bool(&value_format);
        let result8 = bool_value_false.bool(&value_format);

        println!("result1: {:?}", result1);
        println!("result2: {:?}", result2);
        println!("result3: {:?}", result3);
        println!("result4: {:?}", result4);
        println!("result5: {:?}", result5);
        println!("result6: {:?}", result6);
        println!("result7: {:?}", result7);
        println!("result8: {:?}", result8);

        assert!(result1.unwrap());
        assert!(!result2.unwrap());
        assert!(result3.unwrap());
        assert!(!result4.unwrap());
        assert!(result5.unwrap());
        assert!(!result6.unwrap());
        assert!(result7.unwrap());
        assert!(!result8.unwrap());
    }

    #[test]
    fn test_date_time_conversion() {
        let value_format = default_value_format();

        // Create a DateTime value
        let dt = Utc
            .with_ymd_and_hms(2023, 1, 1, 12, 0, 0)
            .single()
            .expect("valid test date");
        let dt_value = date_time(dt);
        let string_value = string("2023-01-01T12:00:00Z".to_string());

        let result1 = dt_value.date_time(&value_format);
        let result2 = string_value.date_time(&value_format);

        println!("result1: {:?}", result1);
        println!("result2: {:?}", result2);

        assert_eq!(result1.unwrap(), dt);
        assert!(result2.is_ok());
    }

    #[test]
    fn test_time_conversion() {
        let value_format = default_value_format();

        // Create a Time value
        let time_val = NaiveTime::from_hms_opt(12, 0, 0).unwrap();
        let time_value = Value::Time(time_val);
        let string_value = string("12:00:00".to_string());

        let result1 = time_value.time(&value_format);
        let result2 = string_value.time(&value_format);

        println!("result1: {:?}", result1);
        println!("result2: {:?}", result2);

        assert_eq!(result1.unwrap(), time_val);
        assert!(result2.is_ok());
    }

    #[test]
    fn test_option_conversions() {
        let value_format = default_value_format();

        // Test option conversions
        let some_f64_value = some_f64(42.5);
        let some_i32_value = some_i32(42);
        let some_string_value = some_string("test".to_string());
        let some_bool_value = some_bool(true);
        let none_value = none();

        let result1 = some_f64_value.option_f64(&value_format);
        let result2 = some_i32_value.option_i32(&value_format);
        let result3 = some_string_value.option_string(&value_format);
        let result4 = some_bool_value.option_bool(&value_format);
        let result5 = none_value.option_f64(&value_format);

        println!("result1: {:?}", result1);
        println!("result2: {:?}", result2);
        println!("result3: {:?}", result3);
        println!("result4: {:?}", result4);
        println!("result5: {:?}", result5);

        assert_eq!(result1.unwrap(), Some(42.5));
        assert_eq!(result2.unwrap(), Some(42));
        assert_eq!(result3.unwrap(), Some("test".to_string()));
        assert_eq!(result4.unwrap(), Some(true));
        assert_eq!(result5.unwrap(), None);
    }

    #[test]
    fn test_vec_conversions() {
        let value_format = default_value_format();

        // Test vector conversions
        let vec_f64_values = vec_f64(vec![1.0, 2.0, 3.0]);
        let vec_i32_values = vec_i32(vec![1, 2, 3]);
        let vec_string_values = vec_string(vec!["a".to_string(), "b".to_string(), "c".to_string()]);
        let vec_bool_values = vec_bool(vec![true, false, true]);

        let result1 = vec_f64_values.vec_f64(&value_format);
        let result2 = vec_i32_values.vec_i32(&value_format);
        let result3 = vec_string_values.vec_string(&value_format);
        let result4 = vec_bool_values.vec_bool(&value_format);

        println!("result1: {:?}", result1);
        println!("result2: {:?}", result2);
        println!("result3: {:?}", result3);
        println!("result4: {:?}", result4);

        assert_eq!(result1.unwrap(), vec![1.0, 2.0, 3.0]);
        assert_eq!(result2.unwrap(), vec![1, 2, 3]);
        assert_eq!(
            result3.unwrap(),
            vec!["a".to_string(), "b".to_string(), "c".to_string()]
        );
        assert_eq!(result4.unwrap(), vec![true, false, true]);
    }

    #[test]
    fn test_area_conversions() {
        let value_format = default_value_format();

        // Test area conversions
        let area_f64_values = area_f64(vec![vec![1.0, 2.0], vec![3.0, 4.0]]);
        let area_i32_values = area_i32(vec![vec![1, 2], vec![3, 4]]);
        let area_string_values = area_string(vec![
            vec!["a".to_string(), "b".to_string()],
            vec!["c".to_string(), "d".to_string()],
        ]);
        let area_bool_values = area_bool(vec![vec![true, false], vec![false, true]]);

        let result1 = area_f64_values.area_of_f64(&value_format);
        let result2 = area_i32_values.area_of_i32(&value_format);
        let result3 = area_string_values.area_of_string(&value_format);
        let result4 = area_bool_values.area_of_bool(&value_format);

        println!("result1: {:?}", result1);
        println!("result2: {:?}", result2);
        println!("result3: {:?}", result3);
        println!("result4: {:?}", result4);

        assert_eq!(result1.unwrap(), vec![vec![1.0, 2.0], vec![3.0, 4.0]]);
        assert_eq!(result2.unwrap(), vec![vec![1, 2], vec![3, 4]]);
        assert_eq!(
            result3.unwrap(),
            vec![
                vec!["a".to_string(), "b".to_string()],
                vec!["c".to_string(), "d".to_string()]
            ]
        );
        assert_eq!(result4.unwrap(), vec![vec![true, false], vec![false, true]]);
    }

    #[test]
    fn test_is_functions() {
        // Test is_* functions
        let f64_value = f64(42.5);
        let string_value = string("test".to_string());
        let vec_value = vec_f64(vec![1.0, 2.0, 3.0]);
        let area_value = area_f64(vec![vec![1.0, 2.0], vec![3.0, 4.0]]);
        let dt = Utc
            .with_ymd_and_hms(2023, 1, 1, 12, 0, 0)
            .single()
            .expect("valid test date");
        let dt_value = date_time(dt);
        let time_val = NaiveTime::from_hms_opt(12, 0, 0).unwrap();
        let time_value = Value::Time(time_val);

        let result1 = f64_value.is_count_number_type();
        let result2 = string_value.is_single_string();
        let result3 = vec_value.is_array();
        let result4 = area_value.is_area();
        let result5 = dt_value.is_datetime();
        let result6 = time_value.is_time();
        let result7 = string_value.is_string();

        println!("result1: {}", result1);
        println!("result2: {}", result2);
        println!("result3: {}", result3);
        println!("result4: {}", result4);
        println!("result5: {}", result5);
        println!("result6: {}", result6);
        println!("result7: {}", result7);

        assert!(result1);
        assert!(result2);
        assert!(result3);
        assert!(result4);
        assert!(result5);
        assert!(result6);
        assert!(result7);
    }

    #[test]
    fn test_to_single_value() {
        // Test to_single_value function
        let vec_value = vec_f64(vec![1.0, 2.0, 3.0]);
        let area_value = area_f64(vec![vec![1.0, 2.0], vec![3.0, 4.0]]);

        let result1 = vec_value.to_single_value();
        let result2 = area_value.to_single_value();

        println!("result1: {:?}", result1);
        println!("result2: {:?}", result2);

        assert!(matches!(result1, Value::F64(_)));
        assert!(matches!(result2, Value::F64(_)));
    }

    #[test]
    fn test_flatten_functions() {
        let value_format = default_value_format();

        // Test flatten functions
        let area_f64_values = area_f64(vec![vec![1.0, 2.0], vec![3.0, 4.0]]);

        let result1 = area_f64_values.to_flatterned_vec_f64(&value_format);

        println!("result1: {:?}", result1);

        assert_eq!(result1.unwrap(), vec![1.0, 2.0, 3.0, 4.0]);
    }

    #[test]
    fn test_vec_value_to_vec_functions() {
        let value_format = default_value_format();

        // Test vec_value_to_vec_* functions
        let values = vec![f64(1.0), f64(2.0), f64(3.0)];

        let result1 = vec_value_to_vec_f64(values.clone(), &value_format);
        let result2 = vec_value_to_vec_i32(values.clone(), &value_format);
        let result3 = vec_value_to_vec_string(values.clone(), &value_format);

        println!("result1: {:?}", result1);
        println!("result2: {:?}", result2);
        println!("result3: {:?}", result3);

        assert_eq!(result1.unwrap(), vec![1.0, 2.0, 3.0]);
        assert_eq!(result2.unwrap(), vec![1, 2, 3]);
        assert_eq!(
            result3.unwrap(),
            vec!["1".to_string(), "2".to_string(), "3".to_string()]
        );
    }

    #[test]
    fn test_error_handling() {
        // Test error handling when converting invalid values
        let value_format = default_value_format();

        let string_value = string("not a number".to_string());

        let result = string_value.f64(&value_format);

        println!("result: {:?}", result);

        // The conversion should fail because "not a number" can't be converted to f64
        assert!(result.is_err());
    }

    #[test]
    fn test_hash_implementation() {
        use std::collections::HashMap;

        // Test Hash implementation
        let mut map = HashMap::new();
        let key1 = f64(42.0);
        let key2 = f64(42.0);
        let key3 = f64(43.0);

        map.insert(key1, "value1");

        let result1 = map.contains_key(&key2);
        let result2 = map.contains_key(&key3);

        println!("result1: {}", result1);
        println!("result2: {}", result2);

        assert!(result1);
        assert!(!result2);
    }

    #[test]
    fn test_raw_string() {
        // Test raw_string function
        let f64_value = f64(42.5);
        let i32_value = i32(42);
        let string_value = string("test".to_string());
        let bool_value = bool(true);

        let result1 = f64_value.raw_string();
        let result2 = i32_value.raw_string();
        let result3 = string_value.raw_string();
        let result4 = bool_value.raw_string();

        println!("result1: {}", result1);
        println!("result2: {}", result2);
        println!("result3: {}", result3);
        println!("result4: {}", result4);

        assert_eq!(result1, "42.5");
        assert_eq!(result2, "42");
        assert_eq!(result3, "test");
        assert_eq!(result4, "TRUE");
    }

    #[test]
    fn test_is_pure_string() {
        // Test is_pure_string function
        let result1 = is_pure_string("test");
        let result2 = is_pure_string("123");
        let result3 = is_pure_string("123.45");

        println!("result1: {}", result1);
        println!("result2: {}", result2);
        println!("result3: {}", result3);

        assert!(result1);
        assert!(!result2);
        assert!(!result3);
    }
}

/// The rows of a value read as an area (see [`Value::area_ref`]): borrowed from a range, or built
/// for any other value.
#[derive(Debug)]
pub enum AreaRef<'a> {
    /// A list's cells: one row.
    Row(&'a [Value]),
    Rows(&'a [Vec<Value>]),
    Owned(Vec<Vec<Value>>),
}

impl AreaRef<'_> {
    /// The number of rows.
    pub fn len(&self) -> usize {
        match self {
            AreaRef::Row(_) => 1,
            AreaRef::Rows(rows) => rows.len(),
            AreaRef::Owned(rows) => rows.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The rows, in order.
    pub fn rows(&self) -> Box<dyn Iterator<Item = &[Value]> + '_> {
        match self {
            AreaRef::Row(row) => Box::new(std::iter::once(*row)),
            AreaRef::Rows(rows) => Box::new(rows.iter().map(Vec::as_slice)),
            AreaRef::Owned(rows) => Box::new(rows.iter().map(Vec::as_slice)),
        }
    }
}

/// The cells of a value flattened (see [`Value::flattened_ref`]).
#[derive(Debug)]
pub enum FlatRef<'a> {
    Borrowed(Vec<&'a Value>),
    Owned(Vec<Value>),
}

#[cfg(test)]
mod ref_view_tests {
    use super::*;

    fn samples() -> Vec<Value> {
        let s = |t: &str| Value::String(t.to_string());
        let flat = vec![Value::F64(1.5), s("a"), Value::None, Value::Bool(true)];
        let area = vec![
            vec![Value::I32(1), s("b")],
            vec![Value::OptionF64(None), Value::F64(-2.0)],
        ];
        vec![
            Value::F64(3.0),
            Value::I32(-4),
            s("text"),
            Value::Bool(false),
            Value::None,
            Value::OptionF64(None),
            Value::OptionString(Some("x".to_string())),
            Value::VecValue(vec![]),
            Value::VecValue(flat.clone()),
            Value::OptionVecValue(Some(flat.clone())),
            Value::OptionVecValue(None),
            Value::AreaValue(area.clone()),
            Value::AreaValue(vec![]),
            Value::AreaValue(vec![vec![]]),
            Value::OptionAreaValue(Some(area.clone())),
            Value::OptionAreaValue(None),
            // Ranges inside a list.
            Value::VecValue(vec![
                Value::F64(1.0),
                Value::VecValue(flat.clone()),
                Value::AreaValue(area.clone()),
                Value::OptionVecValue(Some(vec![Value::VecValue(vec![s("deep")])])),
                Value::OptionAreaValue(Some(area.clone())),
            ]),
            Value::OptionVecValue(Some(vec![Value::AreaValue(area)])),
        ]
    }

    fn show<T: std::fmt::Debug>(r: Result<T, Box<dyn Error + Send + Sync>>) -> String {
        match r {
            Ok(v) => format!("{v:?}"),
            Err(e) => format!("error {e}"),
        }
    }

    /// Every borrowed view gives the cells, in the order, and the errors, of the conversion it
    /// stands for.
    #[test]
    fn views_match_the_owned_conversions() {
        for value in samples() {
            let rows = |a: AreaRef<'_>| a.rows().map(<[Value]>::to_vec).collect::<Vec<_>>();
            assert_eq!(
                show(value.area_ref().map(rows)),
                show(value.clone().into_area_of_value()),
                "area_ref {value:?}"
            );
            assert_eq!(
                show(value.option_area_ref().map(|a| a.map(rows))),
                show(value.clone().into_option_area_of_value()),
                "option_area_ref {value:?}"
            );
            let flat = value.flattened_ref().map(|f| match f {
                FlatRef::Borrowed(cells) => cells.into_iter().cloned().collect::<Vec<_>>(),
                FlatRef::Owned(cells) => cells,
            });
            assert_eq!(
                show(flat),
                show(value.clone().into_flattened_vec_value()),
                "flattened_ref {value:?}"
            );
            let partial: Vec<Value> = flatten_value_to_partial_refs(&value)
                .into_iter()
                .cloned()
                .collect();
            assert_eq!(
                partial,
                flatten_value_to_partial_vec(value.clone()),
                "partial {value:?}"
            );
            if let Ok(area) = value.area_ref() {
                assert_eq!(area.len(), area.rows().count());
            }
        }
    }

    #[test]
    fn lists_and_grids_of_dates_and_times() {
        use chrono::TimeZone;
        let format = ValueFormat::default();
        let day = |d| Utc.with_ymd_and_hms(2025, 1, d, 0, 0, 0).single().unwrap();
        let noon = NaiveTime::from_hms_opt(12, 0, 0).unwrap();
        let list = Value::VecValue(vec![Value::ChronoDateTime(day(1)), Value::F64(45659.0)]);
        assert_eq!(list.vec_date_time(&format).unwrap(), [day(1), day(2)]);
        assert_eq!(list.area_date_time(&format).unwrap(), [[day(1)], [day(2)]]);
        let grid = Value::AreaValue(vec![vec![Value::F64(0.5), Value::Time(noon)]]);
        assert_eq!(grid.area_time(&format).unwrap(), [[noon, noon]]);
        assert_eq!(grid.vec_time(&format).unwrap(), [noon, noon]);
        let time = Value::F64(0.1875).date_time(&format).unwrap();
        assert_eq!(time.time(), NaiveTime::from_hms_opt(4, 30, 0).unwrap());
        assert!(Value::AreaValue(vec![]).vec_date_time(&format).is_err());
        let error = Value::AreaValue(vec![vec![Value::Error(ExcelError::Na)]]);
        let error = error.vec_date_time(&format).unwrap_err();
        assert_eq!(error.to_string(), err_to_box(ExcelError::Na).to_string());
    }
}
