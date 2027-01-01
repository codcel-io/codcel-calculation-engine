// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::area::{is_several, map_args};
use crate::arithmetic_base::float;
use crate::date_and_time::{
    calendar_day::{week_of_year, CalendarDay},
    codcel_date::{codcel_date, date_number},
    codcel_date_dif::date_dif_of,
    codcel_date_value::codcel_date_value_in,
    codcel_days_360::days_360_between,
    codcel_e_date::codcel_e_date,
    codcel_eo_month::codcel_eo_month,
    codcel_hour::codcel_hour,
    codcel_iso_week_num::codcel_iso_week_num,
    codcel_minute::codcel_minute,
    codcel_networkdays::codcel_networkdays,
    codcel_networkdays_intl::{codcel_networkdays_intl, parse_weekend_mask, parse_weekend_string},
    codcel_now::codcel_now,
    codcel_second::codcel_second,
    codcel_time::codcel_time,
    codcel_time_value::codcel_time_value,
    codcel_today::codcel_today,
    codcel_week_day::codcel_week_day,
    codcel_week_num::{codcel_week_num, first_weekday},
    codcel_workday::codcel_workday,
    codcel_workday_intl::codcel_workday_intl,
    codcel_year_frac::year_frac_of,
};
use crate::date_system::DateSemantics;
use crate::value::Value;
use crate::value_format::ValueFormat;
use chrono::{
    DateTime, Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, SecondsFormat, TimeZone,
    Timelike, Utc,
};
use std::error::Error;

pub fn excel_to_date_time(
    excel_date: f64,
    dates: DateSemantics,
) -> Result<DateTime<Utc>, Box<dyn Error + Send + Sync>> {
    // Adjust for Excel's leap year bug and offset. The threshold must be
    // `>= 60.0`: serial 59.5 is 1900-02-28 12:00, still one day before the
    // phantom 1900-02-29. (The inverse below tests `>= 59.0` because it compares
    // a *day count* rather than a serial — the asymmetry is deliberate.)
    let adjusted_excel_date = if dates.lotus_1900_bug && excel_date >= 60.0 {
        excel_date - 2.0
    } else {
        excel_date - 1.0
    };

    // Calculate the date components
    let days = adjusted_excel_date.floor() as i64;
    // For a time on its own (a serial below 1) `fract()` is negative. Excel has no dates below 0.
    let fraction = if excel_date >= 0.0 {
        adjusted_excel_date - adjusted_excel_date.floor()
    } else {
        adjusted_excel_date.fract()
    };

    // Base date is 1900-01-01 (Excel's actual start point, accounting for the leap year bug)
    let base_date = NaiveDate::from_ymd_opt(1900, 1, 1).ok_or("Invalid base date")?;

    // Add the number of days
    let date = base_date + Duration::days(days);

    // Convert fractional part to time of day (preserving sub-second precision)
    let total_seconds_f64 = fraction * 86_400.0;
    let whole_seconds = total_seconds_f64.floor() as u32;
    let frac_seconds = total_seconds_f64 - whole_seconds as f64;
    let nanos = (frac_seconds * 1_000_000_000.0).round().min(999_999_999.0) as u32;
    let nanos = (nanos / 1000) * 1000; // Truncate to microsecond (6-digit) precision for cross-platform compatibility

    // Create NaiveDateTime by combining date and time
    let naive_datetime = NaiveDateTime::new(
        date,
        chrono::NaiveTime::from_num_seconds_from_midnight_opt(whole_seconds, nanos)
            .ok_or("Invalid time")?,
    );

    // Convert to UTC DateTime and handle potential timezone conversion
    Utc.from_local_datetime(&naive_datetime)
        .single()
        .ok_or_else(|| "Ambiguous datetime conversion".into())
}

pub fn time_to_excel(time: &NaiveTime) -> Result<f64, Box<dyn Error + Send + Sync>> {
    let seconds_since_midnight = time.num_seconds_from_midnight() as f64;
    let nanos = time.nanosecond() % 1_000_000_000; // fractional part only
    let total_seconds = seconds_since_midnight + nanos as f64 / 1_000_000_000.0;
    Ok(total_seconds / 86400.0) // 86400 seconds in a day
}

pub fn excel_to_time(fraction: f64) -> Result<NaiveTime, Box<dyn Error + Send + Sync>> {
    // Remove the left-hand side of the fraction
    let fraction = fraction.fract();

    let seconds_in_day = 86400.0; // Total seconds in a day
    let total_seconds_f64 = fraction * seconds_in_day;
    let whole_seconds = total_seconds_f64.floor() as u32;
    let frac_seconds = total_seconds_f64 - whole_seconds as f64;
    let nanos = (frac_seconds * 1_000_000_000.0).round().min(999_999_999.0) as u32;
    let nanos = (nanos / 1000) * 1000; // Truncate to microsecond (6-digit) precision for cross-platform compatibility
    let hours = whole_seconds / 3600;
    let minutes = (whole_seconds % 3600) / 60;
    let seconds = whole_seconds % 60;
    NaiveTime::from_hms_nano_opt(hours, minutes, seconds, nanos)
        .ok_or_else(|| "Value is out of range for a time of day".into())
}

pub fn time_to_date_time(time: NaiveTime) -> Result<DateTime<Utc>, Box<dyn Error + Send + Sync>> {
    // Use a default date: January 1, 0001
    let default_date =
        NaiveDate::from_ymd_opt(1, 1, 1).ok_or("Could not construct the epoch date 0001-01-01")?;
    let naive_datetime = default_date.and_time(time); // Combine the default date with the given time
    Ok(Utc.from_utc_datetime(&naive_datetime)) // Convert to DateTime<Utc>
}

pub fn date_time_to_excel(
    date_time: &DateTime<Utc>,
    dates: DateSemantics,
) -> Result<f64, Box<dyn Error + Send + Sync>> {
    // Define the base date: 1900-01-01
    let base_date = NaiveDate::from_ymd_opt(1900, 1, 1).ok_or("Invalid base date")?;

    // Calculate the difference in days between the base date and the given date
    let naive_date_time = date_time.naive_utc();
    let duration_since_base = naive_date_time.date() - base_date;

    let days = duration_since_base.num_days() as f64;

    // Calculate the fraction of the day (time part, including sub-second precision)
    let seconds_since_midnight = naive_date_time.time().num_seconds_from_midnight() as f64;
    let nanos = (naive_date_time.time().nanosecond() % 1_000_000_000) as f64;
    let fraction_of_day = (seconds_since_midnight + nanos / 1_000_000_000.0) / 86_400.0;

    // Combine the days and fraction
    let excel_date = days + fraction_of_day;

    // Adjust for Excel's leap year bug (Excel incorrectly treats 1900 as a leap
    // year). `excel_date` is still a day count here, not a serial, which is why
    // the threshold is `>= 59.0` rather than the `>= 60.0` used on decode.
    if dates.lotus_1900_bug && excel_date >= 59.0 {
        Ok(excel_date + 2.0)
    } else {
        Ok(excel_date + 1.0)
    }
}

pub fn date_time_to_iso(date_time: &DateTime<Utc>) -> String {
    date_time.to_rfc3339_opts(SecondsFormat::Secs, false)
}

pub fn date_time_to_iso_display(date: &DateTime<Utc>) -> String {
    date.format("%Y-%m-%d %H:%M").to_string()
}

pub fn time_to_iso(time: &NaiveTime) -> String {
    let nanos = time.nanosecond() % 1_000_000_000;
    if nanos == 0 {
        format!(
            "{:02}:{:02}:{:02}",
            time.hour(),
            time.minute(),
            time.second()
        )
    } else {
        let micros = nanos / 1000; // 6-digit value (0..=999_999)
        let frac_str = format!("{micros:06}");
        let trimmed = frac_str.trim_end_matches('0');
        format!(
            "{:02}:{:02}:{:02}.{}",
            time.hour(),
            time.minute(),
            time.second(),
            trimmed
        )
    }
}

pub fn force_string_to_date_time(
    value: &str,
    decimal_separator: &str,
    dates: DateSemantics,
) -> Result<DateTime<Utc>, Box<dyn Error + Send + Sync>> {
    match iso_to_date_time(value) {
        Ok(value) => Ok(value),
        Err(_) => excel_to_date_time(float(value, decimal_separator)?, dates),
    }
}

pub fn force_string_to_time(
    value: &str,
    decimal_separator: &str,
) -> Result<NaiveTime, Box<dyn Error + Send + Sync>> {
    match iso_to_time(value) {
        Ok(value) => Ok(value),
        Err(_) => excel_to_time(float(value, decimal_separator)?),
    }
}

pub fn date_time_to_time(datetime: &DateTime<Utc>) -> chrono::NaiveTime {
    datetime.time() // Extract the NaiveTime portion
}

pub fn iso_to_date_time(iso: &str) -> Result<DateTime<Utc>, Box<dyn Error + Send + Sync>> {
    if let Ok(value) = DateTime::parse_from_rfc3339(iso) {
        return Ok(value.with_timezone(&Utc));
    }

    let formats = [
        "%Y-%m-%dT%H:%M:%S%.f%:z", // ISO 8601 with milliseconds and offset
        "%Y-%m-%dT%H:%M:%S%:z",    // ISO 8601 without milliseconds
        "%Y-%m-%dT%H:%M:%S%.fZ",   // ISO 8601 with milliseconds and UTC 'Z'
        "%Y-%m-%dT%H:%M:%SZ",      // ISO 8601 with UTC 'Z'
        "%Y-%m-%dT%H:%M:%S%.f",    // ISO 8601 with milliseconds, no offset
        "%Y-%m-%dT%H:%M:%S",       // ISO 8601 without milliseconds or offset
        "%Y-%m-%d",                // Date only
    ];

    // Try parsing with the formats that include a timezone first
    for &format in &formats {
        if let Ok(dt) = DateTime::parse_from_str(iso, format) {
            return Ok(dt.with_timezone(&Utc));
        }
    }

    // If no timezone information is provided, try parsing as NaiveDate or NaiveDateTime
    if let Ok(date) = NaiveDate::parse_from_str(iso, "%Y-%m-%d") {
        return Ok(Utc.from_utc_datetime(
            &date
                .and_hms_opt(0, 0, 0)
                .ok_or_else(|| format!("Invalid date: {iso}"))?,
        ));
    }

    // As text in a cell has it: `2024-01-31 23:59:59`.
    if let Ok(naive_dt) = NaiveDateTime::parse_from_str(iso, "%Y-%m-%d %H:%M:%S%.f") {
        return Ok(Utc.from_utc_datetime(&naive_dt));
    }

    if let Ok(naive_dt) = NaiveDateTime::parse_from_str(iso, "%Y-%m-%dT%H:%M:%S%.f") {
        return Ok(Utc.from_utc_datetime(&naive_dt));
    }

    if let Ok(naive_dt) = NaiveDateTime::parse_from_str(iso, "%Y-%m-%dT%H:%M:%S") {
        return Ok(Utc.from_utc_datetime(&naive_dt));
    }

    Err(format!("Unsupported date format {iso}").into())
}

pub fn iso_to_time(iso: &str) -> Result<NaiveTime, Box<dyn Error + Send + Sync>> {
    // Define the possible time formats
    let formats = [
        "%H:%M:%S%.f", // Time with fractional seconds
        "%H:%M:%S",    // Time without fractional seconds
    ];

    // Try parsing the input with each format
    for &format in &formats {
        if let Ok(time) = NaiveTime::parse_from_str(iso, format) {
            return Ok(time);
        }
    }

    // If no formats match, return an error
    Err(format!("Unsupported time format: {iso}").into())
}

/// The last number that is a date: 31 December 9999.
const LAST_DAY: f64 = 2_958_465.0;

/// Added to a day's number to get a day with the same weekday that the calendar has.
const TEN_THOUSAND_WEEKS: i64 = 70_000;

/// How a function takes a date.
#[derive(Clone, Copy, PartialEq)]
enum Takes {
    /// `YEAR(TRUE)` is the year of day 1.
    Logicals,
    /// `EDATE(TRUE,1)` is `#VALUE!`.
    Dates,
}

/// A date as a number: a blank cell is day 0, and Excel has no days below it.
fn serial_of(
    value: &Value,
    takes: Takes,
    value_format: &ValueFormat,
) -> Result<f64, Box<dyn Error + Send + Sync>> {
    let dates = value_format.date_semantics();
    let serial = match value {
        Value::None
        | Value::OptionF64(None)
        | Value::OptionI32(None)
        | Value::OptionString(None)
        | Value::OptionBool(None)
        | Value::OptionTime(None)
        | Value::OptionChronoDateTime(None) => 0.0,
        Value::Bool(yes) | Value::OptionBool(Some(yes)) if takes == Takes::Logicals => {
            f64::from(u8::from(*yes))
        }
        Value::F64(number) | Value::OptionF64(Some(number)) => *number,
        Value::I32(number) | Value::OptionI32(Some(number)) => f64::from(*number),
        Value::Time(time) | Value::OptionTime(Some(time)) => time_to_excel(time)?,
        Value::VecValue(list) | Value::OptionVecValue(Some(list)) if !list.is_empty() => {
            serial_of(&list[0], takes, value_format)?
        }
        Value::AreaValue(rows) | Value::OptionAreaValue(Some(rows))
            if rows.first().is_some_and(|row| !row.is_empty()) =>
        {
            serial_of(&rows[0][0], takes, value_format)?
        }
        other => date_time_to_excel(&other.date_time(value_format)?, dates)?,
    };
    if !(0.0..LAST_DAY + 1.0).contains(&serial) {
        return Err(format!("#NUM! {serial} is not a date").into());
    }
    Ok(serial)
}

/// The day a serial number is on.
fn day_of(
    serial: f64,
    value_format: &ValueFormat,
) -> Result<CalendarDay, Box<dyn Error + Send + Sync>> {
    let dates = value_format.date_semantics();
    let date = excel_to_date_time(serial, dates)?;
    if dates.lotus_1900_bug {
        Ok(CalendarDay::new(serial.floor() as i64, date))
    } else {
        Ok(date.into())
    }
}

/// The day of a date, to the nearest second when `YEAR`, `MONTH`, `DAY`, `WEEKDAY` and `DAYS360`
/// read it: 23:59:59.7 is the next day. `WEEKNUM`, `EDATE` and most others leave the time out.
fn day_to_the_second(
    value: &Value,
    value_format: &ValueFormat,
) -> Result<CalendarDay, Box<dyn Error + Send + Sync>> {
    let serial = serial_of(value, Takes::Logicals, value_format)?;
    let seconds = (serial * 86_400.0 + 0.5).floor();
    day_of((seconds / 86_400.0).floor(), value_format)
}

/// A date without its time. Excel's day 0 is 31 December 1899 here.
fn date_only(
    value: &Value,
    value_format: &ValueFormat,
) -> Result<DateTime<Utc>, Box<dyn Error + Send + Sync>> {
    let serial = serial_of(value, Takes::Dates, value_format)?;
    excel_to_date_time(serial.floor(), value_format.date_semantics())
}

/// A date with the weekday that Excel gives it, for functions that count working days: Excel's
/// first days of 1900 are one weekday off.
fn working_date(
    value: &Value,
    value_format: &ValueFormat,
) -> Result<DateTime<Utc>, Box<dyn Error + Send + Sync>> {
    let day = serial_of(value, Takes::Dates, value_format)?.floor() as i64;
    excel_to_date_time(
        (day + TEN_THOUSAND_WEEKS) as f64,
        value_format.date_semantics(),
    )
}

/// The days of WORKDAY, rounded down: -0.5 is the working day before. (EDATE rounds towards 0.)
fn working_days(
    days: &Value,
    value_format: &ValueFormat,
) -> Result<i32, Box<dyn Error + Send + Sync>> {
    match days.f64(value_format)?.floor() {
        days if days.abs() <= f64::from(i32::MAX) => Ok(days as i32),
        _ => Err("#NUM! WORKDAY: The date is out of range".into()),
    }
}

/// The date that a [`working_date`] stands for.
fn worked_date(
    date: DateTime<Utc>,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let dates = value_format.date_semantics();
    let serial = date_time_to_excel(&date, dates)? - TEN_THOUSAND_WEEKS as f64;
    if !(0.0..=LAST_DAY).contains(&serial) {
        return Err(format!("#NUM! {serial} is not a date").into());
    }
    // 29 February 1900, which only Excel has.
    if serial == 60.0 && dates.lotus_1900_bug {
        return Ok(Value::F64(serial));
    }
    Ok(Value::ChronoDateTime(excel_to_date_time(serial, dates)?))
}

/// The holidays, as [`working_date`]s.
fn holiday_dates(
    holidays: Value,
    value_format: &ValueFormat,
) -> Result<Option<Vec<DateTime<Utc>>>, Box<dyn Error + Send + Sync>> {
    let Some(area) = holidays.into_option_area_of_value()? else {
        return Ok(None);
    };
    let given = area
        .iter()
        .flatten()
        .filter(|day| !matches!(day, Value::None));
    let dates: Vec<_> = given
        .map(|day| working_date(day, value_format))
        .collect::<Result<_, _>>()?;
    Ok((!dates.is_empty()).then_some(dates))
}

/// `EDATE`, or `EOMONTH` with `ends`.
fn months_later(
    start_date: &Value,
    months: &Value,
    ends: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let dates = value_format.date_semantics();
    let start = date_only(start_date, value_format)?;
    let months = months.i32(value_format)?;
    // Day 0 is in January 1900, the day before its first.
    let is_day_0 = start.year() == 1899;
    // Day 60 is 29 February, which the calendar has as the 28th.
    let is_day_60 =
        dates.lotus_1900_bug && serial_of(start_date, Takes::Dates, value_format)?.floor() == 60.0;
    let (from, months) = if is_day_0 {
        (start + Duration::days(1), months)
    } else if is_day_60 {
        (start - Duration::days(30), months.saturating_add(1))
    } else {
        (start, months)
    };
    let date = if ends {
        codcel_eo_month(from, months)?
    } else {
        codcel_e_date(from, months)?
    };
    if date.year() < 1900 {
        return Err("#NUM! the date is before 1900".into());
    }
    let serial = date_time_to_excel(&date, dates)? - f64::from(u8::from(is_day_0 && !ends));
    if serial > LAST_DAY {
        return Err("#NUM! the date is after 9999".into());
    }
    Ok(Value::ChronoDateTime(excel_to_date_time(serial, dates)?))
}

pub fn year(
    date_time: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    map_args([date_time], |[date]| {
        Ok(Value::I32(day_to_the_second(&date, value_format)?.year))
    })
}

pub fn month(
    date_time: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    map_args([date_time], |[date]| {
        let day = day_to_the_second(&date, value_format)?;
        Ok(Value::I32(day.month as i32))
    })
}

pub fn day(
    date_time: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    map_args([date_time], |[date]| {
        let day = day_to_the_second(&date, value_format)?;
        Ok(Value::I32(day.day as i32))
    })
}

/// The time to the nearest second, as `HOUR`, `MINUTE` and `SECOND` read it: 12:14:59.7 is 12:15:00.
fn to_the_second(time: NaiveTime) -> NaiveTime {
    let rounded = time + Duration::milliseconds(500);
    rounded.with_nanosecond(0).unwrap_or(rounded)
}

/// The time of a blank cell, a number, a date or a text.
fn time_of(
    value: &Value,
    value_format: &ValueFormat,
) -> Result<NaiveTime, Box<dyn Error + Send + Sync>> {
    let time = match value {
        Value::None | Value::Bool(_) | Value::F64(_) | Value::I32(_) => {
            excel_to_time(serial_of(value, Takes::Logicals, value_format)?)?
        }
        other => other.time(value_format)?,
    };
    Ok(to_the_second(time))
}

pub fn hour(
    time: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    map_args([time], |[time]| {
        Ok(Value::I32(codcel_hour(time_of(&time, value_format)?)?))
    })
}

pub fn minute(
    time: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    map_args([time], |[time]| {
        Ok(Value::I32(codcel_minute(time_of(&time, value_format)?)?))
    })
}

pub fn second(
    time: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    map_args([time], |[time]| {
        Ok(Value::I32(codcel_second(time_of(&time, value_format)?)?))
    })
}

/// An argument of `DATE` or `TIME`, rounded down: -0.5 is -1, and a blank cell is 0.
fn whole_number(
    value: &Value,
    value_format: &ValueFormat,
) -> Result<i32, Box<dyn Error + Send + Sync>> {
    match value {
        Value::None => Ok(0),
        other => Ok(other.f64(value_format)?.floor() as i32),
    }
}

pub fn date(
    year: Value,
    month: Value,
    day: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    // A list or area gives the result for each cell, not for its first.
    crate::area::map_args([year, month, day], |[year, month, day]| {
        let year = whole_number(&year, value_format)?;
        let month = whole_number(&month, value_format)?;
        let day = whole_number(&day, value_format)?;
        let dates = value_format.date_semantics();
        if dates.lotus_1900_bug && date_number(year, month, day)? == 60 {
            return Ok(Value::F64(60.0));
        }
        Ok(Value::ChronoDateTime(codcel_date(year, month, day)?))
    })
}

pub fn time(
    hours: Value,
    minutes: Value,
    seconds: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    // A list or area gives the result for each cell, not for its first.
    crate::area::map_args([hours, minutes, seconds], |[hours, minutes, seconds]| {
        let hours = whole_number(&hours, value_format)?;
        let minutes = whole_number(&minutes, value_format)?;
        let seconds = whole_number(&seconds, value_format)?;
        Ok(Value::Time(codcel_time(hours, minutes, seconds)?))
    })
}

pub fn date_dif(
    start_date: Value,
    end_date: Value,
    unit: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    // A list or area gives the result for each cell, not for its first.
    crate::area::map_args(
        [start_date, end_date, unit],
        |[start_date, end_date, unit]| {
            let start = serial_of(&start_date, Takes::Logicals, value_format)?;
            let end = serial_of(&end_date, Takes::Logicals, value_format)?;
            let unit = unit.string(value_format)?;
            let (start, end) = (day_of(start, value_format)?, day_of(end, value_format)?);
            Ok(Value::I32(date_dif_of(start, end, &unit)?))
        },
    )
}
pub fn today(value_format: &ValueFormat) -> Result<Value, Box<dyn Error + Send + Sync>> {
    Ok(Value::ChronoDateTime(codcel_today(value_format)?))
}

pub fn now(value_format: &ValueFormat) -> Result<Value, Box<dyn Error + Send + Sync>> {
    Ok(Value::ChronoDateTime(codcel_now(value_format)?))
}

pub fn week_day(
    date_time: Value,
    return_type: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    // A list or area gives the result for each cell, not for its first.
    crate::area::map_args([date_time, return_type], |[date_time, return_type]| {
        let day = day_to_the_second(&date_time, value_format)?;
        let return_type = return_type.option_i32(value_format)?;
        // Excel's first days of 1900 are one weekday off.
        let dates = value_format.date_semantics();
        let number = if dates.lotus_1900_bug {
            day.number
        } else {
            day.number - 1
        };
        let same = excel_to_date_time((number + TEN_THOUSAND_WEEKS) as f64, dates)?;
        Ok(Value::I32(codcel_week_day(same, return_type)?))
    })
}

pub fn week_num(
    date_time: Value,
    return_type: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    // A list or area gives the result for each cell, not for its first.
    crate::area::map_args([date_time, return_type], |[date_time, return_type]| {
        let date = date_only(&date_time, value_format)?;
        let return_type = return_type.option_i32(value_format)?;
        let number = serial_of(&date_time, Takes::Dates, value_format)?.floor() as i64;
        if number > 366 || !value_format.date_semantics().lotus_1900_bug {
            return Ok(Value::I32(codcel_week_num(date, return_type)?));
        }
        // 1 January 1900 is a Sunday in Excel, and that year has 366 days.
        Ok(Value::I32(match first_weekday(return_type)? {
            Some(first) => week_of_year(number - 1, 0, first),
            None if number > 60 => codcel_week_num(date, return_type)?,
            None => first_iso_weeks(number),
        }))
    })
}

/// The ISO week of one of Excel's first 60 days, in which 1 January 1900 is a Sunday.
fn first_iso_weeks(number: i64) -> i32 {
    // The week is that of its Thursday.
    let thursday = number + 3 - (number + 5) % 7;
    if thursday < 1 {
        52
    } else {
        ((thursday - 1) / 7 + 1) as i32
    }
}

pub fn iso_week_num(
    date_time: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    // A list or area gives the result for each cell, not for its first.
    crate::area::map_args([date_time], |[date_time]| {
        let serial = serial_of(&date_time, Takes::Logicals, value_format)?;
        let dates = value_format.date_semantics();
        if serial < 61.0 && dates.lotus_1900_bug {
            return Ok(Value::I32(first_iso_weeks(serial.floor() as i64)));
        }
        Ok(Value::I32(codcel_iso_week_num(excel_to_date_time(
            serial, dates,
        )?)?))
    })
}

pub fn date_value(
    date_text: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    // Each cell of a list or area has its own result or error.
    let result = crate::area::map_cells(vec![crate::area::as_row(date_text)], |cells| {
        let text = cells[0].string(value_format)?;
        Ok(Value::F64(codcel_date_value_in(
            text,
            value_format.date_semantics(),
            value_format.month_first(),
        )?))
    })?;
    // One value is an area of one cell, as before.
    Ok(match result {
        value @ (Value::AreaValue(_) | Value::VecValue(_)) => value,
        value => Value::AreaValue(vec![vec![value]]),
    })
}

pub fn time_value(
    time_text: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    // Each cell of a list or area has its own result or error.
    let result = crate::area::map_cells(vec![crate::area::as_row(time_text)], |cells| {
        let text = cells[0].string(value_format)?;
        Ok(Value::F64(codcel_time_value(text)?))
    })?;
    // One value is an area of one cell, as before.
    Ok(match result {
        value @ (Value::AreaValue(_) | Value::VecValue(_)) => value,
        value => Value::AreaValue(vec![vec![value]]),
    })
}

pub(crate) fn thirty_360_days(start_date: DateTime<Utc>, end_date: DateTime<Utc>) -> f64 {
    let y1 = start_date.year();
    let m1 = start_date.month() as i32;
    let mut d1 = start_date.day() as i32;

    let y2 = end_date.year();
    let m2 = end_date.month() as i32;
    let mut d2 = end_date.day() as i32;

    // US 30/360 calculation
    d1 = d1.min(30);
    if d1 == 30 {
        d2 = d2.min(30);
    }

    ((y2 - y1) * 360 + (m2 - m1) * 30 + (d2 - d1)) as f64
}

pub(crate) fn actual_actual_days(start_date: DateTime<Utc>, end_date: DateTime<Utc>) -> f64 {
    (end_date - start_date).num_days() as f64
}

pub(crate) fn thirty_e_360_days(start_date: DateTime<Utc>, end_date: DateTime<Utc>) -> f64 {
    let y1 = start_date.year();
    let m1 = start_date.month() as i32;
    let mut d1 = start_date.day() as i32;

    let y2 = end_date.year();
    let m2 = end_date.month() as i32;
    let mut d2 = end_date.day() as i32;

    // European 30/360 calculation
    d1 = if d1 == 31 { 30 } else { d1 };
    d2 = if d2 == 31 { 30 } else { d2 };

    ((y2 - y1) * 360 + (m2 - m1) * 30 + (d2 - d1)) as f64
}

pub(crate) fn calculate_360_days(start: DateTime<Utc>, end: DateTime<Utc>) -> i32 {
    let start_year = start.year();
    let start_month = start.month() as i32;
    let mut start_day = start.day() as i32;

    let end_year = end.year();
    let end_month = end.month() as i32;
    let mut end_day = end.day() as i32;

    // Adjust for 30/360 rules
    if start_day == 31 {
        start_day = 30;
    }
    if end_day == 31 && start_day == 30 {
        end_day = 30;
    }

    360 * (end_year - start_year) + 30 * (end_month - start_month) + (end_day - start_day)
}

// Helper function to calculate actual days between dates
pub(crate) fn calculate_actual_days(start: DateTime<Utc>, end: DateTime<Utc>) -> i32 {
    (end - start).num_days() as i32
}

// Helper function to check if a year is a leap year
pub(crate) fn is_leap_year(year: i32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

pub(crate) fn calculate_30e_360_days(start_date: NaiveDate, end_date: NaiveDate) -> i32 {
    let d1 = std::cmp::min(start_date.day() as i32, 30);
    let d2 = std::cmp::min(end_date.day() as i32, 30);
    let m1 = start_date.month() as i32;
    let m2 = end_date.month() as i32;
    let y1 = start_date.year();
    let y2 = end_date.year();

    360 * (y2 - y1) + 30 * (m2 - m1) + (d2 - d1)
}

pub(crate) fn is_last_day_of_month(date: NaiveDate) -> bool {
    date.day() == get_days_in_month(date.year(), date.month())
}

pub(crate) fn get_days_in_month(year: i32, month: u32) -> u32 {
    match month {
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 31,
    }
}

pub(crate) fn is_last_day_of_february(date: DateTime<Utc>) -> bool {
    let month = date.month();
    let day = date.day();

    if month != 2 {
        return false;
    }

    let year = date.year();
    let is_leap_year = NaiveDate::from_ymd_opt(year, 1, 1)
        .map(|d| d.leap_year())
        .unwrap_or(false);

    (is_leap_year && day == 29) || (!is_leap_year && day == 28)
}

pub(crate) fn get_days_between(start: &DateTime<Utc>, end: &DateTime<Utc>, basis: i32) -> i32 {
    match basis {
        0 => {
            // US 30/360
            let s_day = start.day();
            let s_month = start.month();
            let s_year = start.year();
            let e_day = end.day();
            let e_month = end.month();
            let e_year = end.year();

            let mut adj_s_day = s_day;
            let mut adj_e_day = e_day;

            // Handle special cases for US 30/360
            if s_month == 2 && is_last_day_of_february(*start) {
                adj_s_day = 30;
            }
            if e_month == 2 && is_last_day_of_february(*end) {
                adj_e_day = 30;
            }
            if adj_s_day == 31 {
                adj_s_day = 30;
            }
            if adj_e_day == 31 && adj_s_day == 30 {
                adj_e_day = 30;
            }

            (e_year - s_year) * 360
                + (e_month as i32 - s_month as i32) * 30
                + (adj_e_day as i32 - adj_s_day as i32)
        }
        1 => {
            // Actual/Actual
            (*end - *start).num_days() as i32
        }
        2 | 3 => {
            // Actual days
            (*end - *start).num_days() as i32
        }
        4 => {
            // European 30/360
            let s_day = start.day();
            let s_month = start.month();
            let s_year = start.year();
            let e_day = end.day();
            let e_month = end.month();
            let e_year = end.year();

            let s_day = if s_day == 31 { 30 } else { s_day };
            let e_day = if e_day == 31 { 30 } else { e_day };

            (e_year - s_year) * 360
                + (e_month as i32 - s_month as i32) * 30
                + (e_day as i32 - s_day as i32)
        }
        _ => unreachable!(),
    }
}

pub fn days(
    end_date: Value,
    start_date: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    map_args([end_date, start_date], |[end_date, start_date]| {
        let end = serial_of(&end_date, Takes::Logicals, value_format)?.floor();
        let start = serial_of(&start_date, Takes::Logicals, value_format)?.floor();
        Ok(Value::I32((end - start) as i32))
    })
}

pub fn days_360(
    start_date: Value,
    end_date: Value,
    use_european_method: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    map_args(
        [start_date, end_date, use_european_method],
        |[start_date, end_date, european]| {
            let start = day_to_the_second(&start_date, value_format)?;
            let end = day_to_the_second(&end_date, value_format)?;
            let european = european.option_bool(value_format)?.unwrap_or(false);
            Ok(Value::I32(days_360_between(start, end, european)))
        },
    )
}

pub fn networkdays(
    start_date: Value,
    end_date: Value,
    holidays: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if is_several(&start_date) || is_several(&end_date) {
        return map_args([start_date, end_date], |[start_date, end_date]| {
            networkdays(start_date, end_date, holidays.clone(), value_format)
        });
    }
    let start = working_date(&start_date, value_format)?;
    let end = working_date(&end_date, value_format)?;
    let hols = holiday_dates(holidays, value_format)?;
    Ok(Value::I32(codcel_networkdays(start, end, hols)?))
}

pub fn networkdays_intl(
    start_date: Value,
    end_date: Value,
    weekend: Value,
    holidays: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if is_several(&start_date) || is_several(&end_date) || is_several(&weekend) {
        return map_args(
            [start_date, end_date, weekend],
            |[start_date, end_date, weekend]| {
                networkdays_intl(
                    start_date,
                    end_date,
                    weekend,
                    holidays.clone(),
                    value_format,
                )
            },
        );
    }
    let start = working_date(&start_date, value_format)?;
    let end = working_date(&end_date, value_format)?;

    // A one-cell range holding an error is that error (a blank one stays a range: it is 0, #NUM!,
    // while an omitted weekend is 1).
    let weekend = match weekend.clone().into_single_value() {
        error @ Value::Error(_) => error,
        _ => weekend,
    };
    let weekend_mask = match &weekend {
        Value::None => parse_weekend_mask(1)?,
        // An error weekend is #VALUE! here, not the error itself
        // (=NETWORKDAYS.INTL(DATE(2024,3,1), DATE(2024,3,31), #N/A) is #VALUE! in Excel).
        Value::Error(_) => return Err("#VALUE! NETWORKDAYS.INTL: invalid weekend".into()),
        Value::String(s) => parse_weekend_string(s)?,
        _ => {
            let code = weekend.i32(value_format)?;
            parse_weekend_mask(code)?
        }
    };

    let hols = holiday_dates(holidays, value_format)?;
    Ok(Value::I32(codcel_networkdays_intl(
        start,
        end,
        weekend_mask,
        hols,
    )?))
}

pub fn workday(
    start_date: Value,
    days: Value,
    holidays: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if is_several(&start_date) || is_several(&days) {
        return map_args([start_date, days], |[start_date, days]| {
            workday(start_date, days, holidays.clone(), value_format)
        });
    }
    let start = working_date(&start_date, value_format)?;
    let d = working_days(&days, value_format)?;
    let hols = holiday_dates(holidays, value_format)?;
    worked_date(codcel_workday(start, d, hols)?, value_format)
}

pub fn workday_intl(
    start_date: Value,
    days: Value,
    weekend: Value,
    holidays: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if is_several(&start_date) || is_several(&days) || is_several(&weekend) {
        return map_args([start_date, days, weekend], |[start_date, days, weekend]| {
            workday_intl(start_date, days, weekend, holidays.clone(), value_format)
        });
    }
    let start = working_date(&start_date, value_format)?;
    let d = working_days(&days, value_format)?;
    // Excel returns the start date for 0 days without reading the weekend
    // (=WORKDAY.INTL(DATE(2024,3,1), 0, 0) is 2024-03-01).
    if d == 0 {
        return worked_date(start, value_format);
    }

    // A one-cell range holding an error is that error (a blank one stays a range: it is 0, #NUM!,
    // while an omitted weekend is 1).
    let weekend = match weekend.clone().into_single_value() {
        error @ Value::Error(_) => error,
        _ => weekend,
    };
    let weekend_mask = match &weekend {
        Value::None => parse_weekend_mask(1)?,
        // An error weekend is #NUM! here, not the error itself
        // (=WORKDAY.INTL(DATE(2024,3,1), 10, #N/A) is #NUM! in Excel).
        Value::Error(_) => return Err("#NUM! WORKDAY.INTL: invalid weekend".into()),
        Value::String(s) => parse_weekend_string(s)?,
        _ => {
            let code = weekend.i32(value_format)?;
            parse_weekend_mask(code)?
        }
    };

    let hols = holiday_dates(holidays, value_format)?;
    worked_date(
        codcel_workday_intl(start, d, weekend_mask, hols)?,
        value_format,
    )
}

pub fn e_date(
    start_date: Value,
    months: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    // A list or area gives the result for each cell, not for its first.
    map_args([start_date, months], |[start_date, months]| {
        months_later(&start_date, &months, false, value_format)
    })
}

pub fn eo_month(
    start_date: Value,
    months: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    // A list or area gives the result for each cell, not for its first.
    map_args([start_date, months], |[start_date, months]| {
        months_later(&start_date, &months, true, value_format)
    })
}

pub fn year_frac(
    start_date: Value,
    end_date: Value,
    basis: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    // A list or area gives the result for each cell, not for its first.
    crate::area::map_args(
        [start_date, end_date, basis],
        |[start_date, end_date, basis]| {
            let start = serial_of(&start_date, Takes::Dates, value_format)?;
            let end = serial_of(&end_date, Takes::Dates, value_format)?;
            let (start, end) = (day_of(start, value_format)?, day_of(end, value_format)?);
            let basis = basis.option_i32(value_format)?;
            Ok(Value::F64(year_frac_of(start, end, basis)?))
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::excel_error::ExcelError;
    use chrono::TimeZone;

    #[test]
    fn intl_error_weekend_is_excels_error() {
        let f = ValueFormat::default();
        let day = |m: u32, d: u32| {
            Value::ChronoDateTime(
                Utc.with_ymd_and_hms(2024, m, d, 0, 0, 0)
                    .single()
                    .expect("a UTC date"),
            )
        };
        let na = || Value::AreaValue(vec![vec![Value::Error(ExcelError::Na)]]);
        // =NETWORKDAYS.INTL(DATE(2024,3,1), DATE(2024,3,31), #N/A) is #VALUE! in Excel
        let e = networkdays_intl(day(3, 1), day(3, 31), na(), Value::None, &f).unwrap_err();
        assert_eq!(ExcelError::from_err(e.as_ref()), ExcelError::Value);
        // =WORKDAY.INTL(DATE(2024,3,1), 10, #N/A) is #NUM! in Excel
        let e = workday_intl(day(3, 1), Value::F64(10.0), na(), Value::None, &f).unwrap_err();
        assert_eq!(ExcelError::from_err(e.as_ref()), ExcelError::Num);
    }

    /// Excel's own mapping, spot-checked against what Excel displays for each
    /// serial. Serial 60 is the phantom 29 February 1900 and has no true date.
    #[test]
    fn excel_1900_serials_match_excel() {
        let cases = [
            (1.0, "1900-01-01"),
            (59.0, "1900-02-28"),
            (61.0, "1900-03-01"),
            (1462.0, "1904-01-01"),
            (45066.0, "2023-05-20"),
        ];
        for (serial, expected) in cases {
            let dt = excel_to_date_time(serial, DateSemantics::EXCEL_1900).unwrap();
            assert_eq!(
                dt.format("%Y-%m-%d").to_string(),
                expected,
                "serial {serial}"
            );
        }
    }

    /// Regression: the forward conversion used to branch on `> 59.0` while the
    /// inverse branched on `>= 60.0`. The two agree on integers but not on
    /// fractions, so serial 59.5 decoded to 1900-02-27 12:00 — a day early.
    #[test]
    fn fractional_serial_below_sixty_is_not_shifted() {
        let dt = excel_to_date_time(59.5, DateSemantics::EXCEL_1900).unwrap();
        assert_eq!(dt.format("%Y-%m-%d %H:%M").to_string(), "1900-02-28 12:00");
    }

    /// Regression: the inverse branched on `>= 60.0` against a *day count*
    /// rather than a serial, so 1900-03-01 encoded to 60 instead of 61 and did
    /// not round-trip.
    #[test]
    fn first_of_march_1900_round_trips() {
        let dt = excel_to_date_time(61.0, DateSemantics::EXCEL_1900).unwrap();
        assert_eq!(
            date_time_to_excel(&dt, DateSemantics::EXCEL_1900).unwrap(),
            61.0
        );
    }

    /// Serial 59 and serial 60 both land on 1900-02-28: `chrono` cannot
    /// represent Excel's fictitious 1900-02-29, so the phantom day aliases onto
    /// the real one. Pinned deliberately — this is a documented limitation, not
    /// an accident.
    #[test]
    fn phantom_leap_day_aliases_onto_28_february() {
        let fifty_nine = excel_to_date_time(59.0, DateSemantics::EXCEL_1900).unwrap();
        let sixty = excel_to_date_time(60.0, DateSemantics::EXCEL_1900).unwrap();
        assert_eq!(fifty_nine, sixty);
    }

    /// 1904-01-01 is serial 1462 in Excel's 1900 system. This engine has no 1904
    /// convention — the loader rebases such workbooks before their values get
    /// here — but that 1462 relationship is what the rebase depends on, so pin it
    /// against a real calendar date rather than against another copy of the
    /// constant.
    #[test]
    fn the_1904_epoch_sits_1462_serials_into_the_1900_system() {
        let epoch = excel_to_date_time(1462.0, DateSemantics::EXCEL_1900).unwrap();
        assert_eq!(epoch.format("%Y-%m-%d").to_string(), "1904-01-01");
        assert_eq!(
            date_time_to_excel(&epoch, DateSemantics::EXCEL_1900).unwrap(),
            1462.0
        );
    }

    /// Turning the Lotus bug off re-bases the serial system rather than making
    /// dates "more correct": every date from 1900-03-01 onward moves one day.
    #[test]
    fn astronomical_1900_shifts_dates_after_february_1900() {
        let excel = excel_to_date_time(45066.0, DateSemantics::EXCEL_1900).unwrap();
        let astronomical = excel_to_date_time(45066.0, DateSemantics::ASTRONOMICAL_1900).unwrap();
        assert_eq!(excel.format("%Y-%m-%d").to_string(), "2023-05-20");
        assert_eq!(astronomical.format("%Y-%m-%d").to_string(), "2023-05-21");
    }

    /// Every convention must be its own inverse. Serial 60 is excluded: it has
    /// no true date, so it cannot round-trip by construction.
    #[test]
    fn serial_round_trips_under_every_convention() {
        let conventions = [DateSemantics::EXCEL_1900, DateSemantics::ASTRONOMICAL_1900];
        for dates in conventions {
            for serial in [1.0, 59.0, 59.5, 61.0, 1462.0, 45066.0, 45066.75] {
                let dt = excel_to_date_time(serial, dates).unwrap();
                let back = date_time_to_excel(&dt, dates).unwrap();
                assert!(
                    (back - serial).abs() < 1e-9,
                    "{dates:?} serial {serial} round-tripped to {back}"
                );
            }
        }
    }

    #[test]
    fn test_excel_to_date_time() {
        let excel_date = 45597.0;
        let expected_datetime = Utc
            .with_ymd_and_hms(2024, 11, 1, 0, 0, 0)
            .single()
            .expect("valid test date");

        match excel_to_date_time(excel_date, DateSemantics::EXCEL_1900) {
            Ok(datetime) => assert_eq!(datetime, expected_datetime),
            Err(e) => panic!("Failed to convert Excel date to DateTime<Utc>: {e}"),
        }
    }

    #[test]
    fn test_date_time_to_excel() {
        let test_date = DateTime::<Utc>::from_naive_utc_and_offset(
            NaiveDate::from_ymd_opt(2024, 11, 1)
                .unwrap()
                .and_hms_opt(0, 0, 0)
                .unwrap(),
            Utc,
        );
        let excel_date = date_time_to_excel(&test_date, DateSemantics::EXCEL_1900).unwrap();
        assert!((45597.0 - excel_date).abs() < 1e-6);
    }

    #[test]
    fn test_time_round_trip_precision() {
        // 0.0785 = rate of 7.85% encoded as time fraction
        // 0.0785 * 86400 = 6782.4 seconds (has fractional seconds)
        let original = 0.0785_f64;
        let time = excel_to_time(original).unwrap();
        let iso = time_to_iso(&time);
        let parsed = iso_to_time(&iso).unwrap();
        let back = time_to_excel(&parsed).unwrap();
        assert!(
            (back - original).abs() < 1e-10,
            "Round-trip failed: {original} -> {iso} -> {back} (diff: {})",
            (back - original).abs()
        );
    }

    #[test]
    fn test_time_round_trip_whole_seconds() {
        // 0.05 = rate of 5% encoded as time fraction
        // 0.05 * 86400 = 4320.0 seconds (exact whole seconds)
        let original = 0.05_f64;
        let time = excel_to_time(original).unwrap();
        let back = time_to_excel(&time).unwrap();
        assert!(
            (back - original).abs() < 1e-10,
            "Round-trip failed: {original} -> {back}"
        );
    }

    #[test]
    fn hour_minute_and_second_round_to_the_second() {
        let format = ValueFormat::default();
        // Excel's HOUR, MINUTE and SECOND of each.
        for (serial, expected) in [
            (0.510_416_666_666_666_6, [12, 15, 0]),
            (59.4 / 86_400.0, [0, 0, 59]),
            (59.6 / 86_400.0, [0, 1, 0]),
            (1.0 - 0.4 / 86_400.0, [0, 0, 0]),
            (45_306.0 + 44_099.7 / 86_400.0, [12, 15, 0]),
        ] {
            let parts = [hour, minute, second].map(|part| {
                part(Value::F64(serial), &format)
                    .unwrap()
                    .i32(&format)
                    .unwrap()
            });
            assert_eq!(parts, expected, "{serial}");
        }
    }

    #[test]
    fn year_month_day_and_weekday_round_to_the_second() {
        let format = ValueFormat::default();
        // Excel's YEAR, MONTH, DAY and WEEKDAY of each.
        for (serial, expected) in [
            (45_322.0 + 86_399.51 / 86_400.0, [2024, 2, 1, 5]),
            (45_322.0 + 86_399.49 / 86_400.0, [2024, 1, 31, 4]),
            (45_657.999_997, [2025, 1, 1, 4]),
        ] {
            let serial = Value::F64(serial);
            let mut parts = [year, month, day]
                .map(|part| part(serial.clone(), &format).unwrap())
                .to_vec();
            parts.push(week_day(serial, Value::None, &format).unwrap());
            assert_eq!(parts, expected.map(Value::I32));
        }
        // =WEEKNUM(45319-0.000003) is the week of the day before.
        let week = week_num(Value::F64(45_319.0 - 0.000_003), Value::None, &format);
        assert_eq!(week.unwrap(), Value::I32(4));

        // =DAYS360(45300,45330.999997) and =DAYS360(45300.999997,45330)
        let apart = |start: f64, end: f64| {
            days_360(Value::F64(start), Value::F64(end), Value::None, &format)
                .unwrap()
                .i32(&format)
                .unwrap()
        };
        assert_eq!(apart(45_300.0, 45_330.999_997), 30);
        assert_eq!(apart(45_300.999_997, 45_330.0), 28);
    }

    #[test]
    fn dates_are_returned_without_the_time() {
        let format = ValueFormat::default();
        let start = || Value::F64(45_322.999_997);
        let serial =
            |date: Result<Value, Box<dyn Error + Send + Sync>>| date.unwrap().f64(&format).unwrap();
        let none = || Value::None;
        // Excel's results for 2024-01-31 23:59:59.7.
        assert_eq!(serial(e_date(start(), Value::I32(1), &format)), 45_351.0);
        assert_eq!(serial(e_date(start(), Value::I32(0), &format)), 45_322.0);
        assert_eq!(serial(eo_month(start(), Value::I32(0), &format)), 45_322.0);
        assert_eq!(
            serial(workday(start(), Value::I32(1), none(), &format)),
            45_323.0
        );
        assert_eq!(
            serial(workday_intl(
                start(),
                Value::I32(0),
                none(),
                none(),
                &format
            )),
            45_322.0
        );
        // =DAY("2024-01-31 23:59:59")
        let text = Value::String("2024-01-31 23:59:59".to_string());
        assert_eq!(day(text, &format).unwrap(), Value::I32(31));
    }

    #[test]
    fn date_functions_give_a_result_for_each_cell() {
        let format = ValueFormat::default();
        let list =
            |values: &[f64]| Value::VecValue(values.iter().map(|v| Value::F64(*v)).collect());
        // =WEEKDAY(45306, {2,3,5}) is 1, 0 and #NUM!; =DATEDIF({45306,45350,45657},45700,"d").
        let days = week_day(Value::F64(45_306.0), list(&[2.0, 3.0]), &format).unwrap();
        assert_eq!(days, Value::VecValue(vec![Value::I32(1), Value::I32(0)]));
        let unit = Value::String("d".to_string());
        let apart = date_dif(
            list(&[45_306.0, 45_350.0, 45_657.0]),
            Value::F64(45_700.0),
            unit,
            &format,
        );
        assert_eq!(
            apart.unwrap(),
            Value::VecValue(vec![Value::I32(394), Value::I32(350), Value::I32(43)])
        );
    }

    /// Excel's own results for formulas with blanks, the first days of 1900, ends of months and
    /// other dates: the formula, what is in the place of `?` and `#`, and the result.
    #[test]
    fn dates_are_as_in_excel() {
        let grid = include_str!("date_and_time/data/dates_in_excel.tsv");
        let f = ValueFormat::default();
        let given = |text: &str| match text {
            "blank" => Value::None,
            "TRUE" | "FALSE" => Value::Bool(text == "TRUE"),
            "\"\"" => Value::String(String::new()),
            number => Value::F64(number.parse().expect("a number")),
        };
        let mut wrong = Vec::new();
        for line in grid.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            let (formula, expected) = (parts[0], parts[3]);
            let (name, rest) = formula.split_once('(').expect("a formula");
            let args: Vec<Value> = rest
                .trim_end_matches(')')
                .split(',')
                .map(|arg| match arg {
                    "?" => given(parts[1]),
                    "#" => given(parts[2]),
                    text if text.starts_with('"') => {
                        Value::String(text.trim_matches('"').to_string())
                    }
                    other => given(other),
                })
                .collect();
            let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::None);
            let result = match name {
                "YEAR" => year(arg(0), &f),
                "MONTH" => month(arg(0), &f),
                "DAY" => day(arg(0), &f),
                "WEEKDAY" => week_day(arg(0), arg(1), &f),
                "WEEKNUM" => week_num(arg(0), arg(1), &f),
                "ISOWEEKNUM" => iso_week_num(arg(0), &f),
                "HOUR" => hour(arg(0), &f),
                "MINUTE" => minute(arg(0), &f),
                "SECOND" => second(arg(0), &f),
                "EDATE" => e_date(arg(0), arg(1), &f),
                "EOMONTH" => eo_month(arg(0), arg(1), &f),
                "WORKDAY" => workday(arg(0), arg(1), arg(2), &f),
                "WORKDAY.INTL" => workday_intl(arg(0), arg(1), arg(2), arg(3), &f),
                "DAYS" => days(arg(0), arg(1), &f),
                "DAYS360" => days_360(arg(0), arg(1), arg(2), &f),
                "DATE" => date(arg(0), arg(1), arg(2), &f),
                "TIME" => time(arg(0), arg(1), arg(2), &f),
                "DATEDIF" => date_dif(arg(0), arg(1), arg(2), &f),
                "NETWORKDAYS" => networkdays(arg(0), arg(1), arg(2), &f),
                "NETWORKDAYS.INTL" => networkdays_intl(arg(0), arg(1), arg(2), arg(3), &f),
                "YEARFRAC" => year_frac(arg(0), arg(1), arg(2), &f),
                other => panic!("{other}"),
            };
            let result = match result.and_then(|value| value.f64(&f)) {
                Ok(number) => number.to_string(),
                Err(e) => ExcelError::from_err(e.as_ref()).display().to_string(),
            };
            let is_same = match (result.parse::<f64>(), expected.parse::<f64>()) {
                (Ok(a), Ok(b)) => (a - b).abs() < 1e-9 * b.abs().max(1.0),
                _ => result == expected,
            };
            if !is_same {
                wrong.push(format!(
                    "{formula} {} {}: {result}, Excel {expected}",
                    parts[1], parts[2]
                ));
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
