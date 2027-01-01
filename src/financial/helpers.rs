// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::date_and_time::add_months::add_months;
use crate::date_time_base::{calculate_30e_360_days, is_last_day_of_month};
use chrono::{DateTime, Datelike, NaiveDate, NaiveTime, Utc};
use std::error::Error;

// Helper function for 30/360 US (NASD) day count
pub(crate) fn calculate_30_360_days_a(start: DateTime<Utc>, end: DateTime<Utc>) -> f64 {
    let mut d1 = start.day() as i32;
    let mut d2 = end.day() as i32;
    let m1 = start.month() as i32;
    let m2 = end.month() as i32;
    let y1 = start.year();
    let y2 = end.year();

    // 30/360 US adjustments
    if d1 == 31 {
        d1 = 30;
    }
    if d2 == 31 && d1 >= 30 {
        d2 = 30;
    }

    (360 * (y2 - y1) + 30 * (m2 - m1) + (d2 - d1)) as f64
}

// Helper function for 30/360 European day count
pub(crate) fn calculate_30_360_european(start: DateTime<Utc>, end: DateTime<Utc>) -> f64 {
    let d1 = start.day().min(30) as i32;
    let d2 = end.day().min(30) as i32;
    let m1 = start.month() as i32;
    let m2 = end.month() as i32;
    let y1 = start.year();
    let y2 = end.year();

    (360 * (y2 - y1) + 30 * (m2 - m1) + (d2 - d1)) as f64
}

/// Calculate the number of days between two dates based on the basis
pub(crate) fn calculate_days_between(
    start_date: &DateTime<Utc>,
    end_date: &DateTime<Utc>,
    basis: i32,
) -> Result<f64, Box<dyn Error + Send + Sync>> {
    match basis {
        0 => {
            // US (NASD) 30/360
            Ok(calculate_30_360_days_a(*start_date, *end_date))
        }
        1 => {
            // Actual/actual
            Ok((end_date.signed_duration_since(*start_date)).num_days() as f64)
        }
        2 => {
            // Actual/360
            Ok((end_date.signed_duration_since(*start_date)).num_days() as f64)
        }
        3 => {
            // Actual/365
            Ok((end_date.signed_duration_since(*start_date)).num_days() as f64)
        }
        4 => {
            // European 30/360
            Ok(calculate_30_360_european(*start_date, *end_date))
        }
        _ => Err(format!("#NUM! Invalid basis: {basis}").into()),
    }
}

/// The coupon period of a security that the settlement date is in. Coupons are paid on the day of the
/// month of the maturity, or on the last day of a shorter month; on the last day of each month when the
/// maturity is one.
pub(crate) struct CouponPeriod {
    /// The coupon date on or before the settlement.
    pub(crate) previous: NaiveDate,
    /// The coupon date after the settlement.
    pub(crate) next: NaiveDate,
    /// The coupons still to be paid, with the one at the maturity.
    pub(crate) coupons: i32,
}

/// The coupon period that `settlement`, before `maturity`, is in. Each date is counted back from the
/// maturity: from the coupon date after it, one on the 30th would stay on the 28th after a February.
pub(crate) fn coupon_period(
    settlement: NaiveDate,
    maturity: NaiveDate,
    frequency: i32,
) -> Result<CouponPeriod, Box<dyn Error + Send + Sync>> {
    let maturity = maturity.and_time(NaiveTime::MIN).and_utc();
    let months = 12 / frequency;
    let mut next = maturity.date_naive();
    let mut coupons = 1;
    loop {
        let previous = add_months(maturity, -months * coupons)?.date_naive();
        if previous <= settlement {
            return Ok(CouponPeriod {
                previous,
                next,
                coupons,
            });
        }
        next = previous;
        coupons += 1;
    }
}

/// The days between two dates in months of 30 days, as Excel counts them (US, NASD) from a coupon date.
/// The last day of February is a day 30 at the start, and at the end when both are one. `is_coupon_end`
/// is for the next coupon date, where the last day of a month is always a day 30.
pub(crate) fn coupon_days_30_360(start: NaiveDate, end: NaiveDate, is_coupon_end: bool) -> i32 {
    let ends_february = |date: NaiveDate| date.month() == 2 && is_last_day_of_month(date);
    let (mut d1, mut d2) = (start.day() as i32, end.day() as i32);
    if ends_february(end) && (ends_february(start) || is_coupon_end) {
        d2 = 30;
    }
    if d2 == 31 && (d1 >= 30 || is_coupon_end) {
        d2 = 30;
    }
    if d1 == 31 || ends_february(start) {
        d1 = 30;
    }
    (end.year() - start.year()) * 360 + (end.month() as i32 - start.month() as i32) * 30 + d2 - d1
}

/// The days from the previous coupon date to the settlement and those of the coupon period, as `PRICE`
/// and `DURATION` use them.
pub(crate) fn accrued_and_period_days(
    period: &CouponPeriod,
    settlement: NaiveDate,
    frequency: i32,
    basis: i32,
) -> (f64, f64) {
    let actual = (settlement - period.previous).num_days() as f64;
    let year = f64::from(frequency);
    match basis {
        1 => (actual, (period.next - period.previous).num_days() as f64),
        2 => (actual, 360.0 / year),
        3 => (actual, 365.0 / year),
        4 => (
            f64::from(calculate_30e_360_days(period.previous, settlement)),
            360.0 / year,
        ),
        _ => (
            f64::from(coupon_days_30_360(period.previous, settlement, false)),
            360.0 / year,
        ),
    }
}

/// (1 + rate)^n and (1 + rate)^n − 1, calculated as Excel does: through ln(1 + rate), so a
/// rate near 0 or a fraction of a period loses no precision (=PMT(0.004, 0.5, 200000) is
/// -401199.6007980057 in Excel, not the -401199.6007980273 of (1.004^0.5 − 1)).
/// The growth is not taken as the second plus 1, which would lose a growth far below 1.
pub(crate) fn growth_and_minus_one(rate: f64, n: f64) -> (f64, f64) {
    let log_growth = libm::log1p(rate);
    (libm::exp(n * log_growth), libm::expm1(n * log_growth))
}

/// The payment of a loan (Excel's PMT); a `beginning` payment is made at the start of each period.
pub(crate) fn payment(rate: f64, nper: f64, pv: f64, fv: f64, beginning: bool) -> f64 {
    if rate == 0.0 {
        return -(pv + fv) / nper;
    }
    let (growth, growth_m1) = growth_and_minus_one(rate, nper);
    let timing = if beginning { 1.0 + rate } else { 1.0 };
    -rate * (pv * growth + fv) / (timing * growth_m1)
}

/// The principal part of payment `per` (Excel's PPMT), each period's principal being the first
/// one's grown at the rate, so a principal far below the payment keeps its precision
/// (=PPMT(0.5, 1, 360, 200000) is -4.047126133948645E-59 in Excel).
pub(crate) fn principal(rate: f64, per: f64, nper: f64, pv: f64, fv: f64, beginning: bool) -> f64 {
    if rate == 0.0 {
        return -(pv + fv) / nper;
    }
    if beginning && per == 1.0 {
        // The first payment, made at the start, is all principal.
        return payment(rate, nper, pv, fv, true);
    }
    let (growth, growth_m1) = growth_and_minus_one(rate, nper);
    let log_growth = libm::log1p(rate);
    // The end-of-period payment for fv = 0, and the principal of payment `per` as its fraction.
    let base = -rate * (pv + fv) * growth / growth_m1;
    let exponent = per - 1.0 - nper - if beginning { 1.0 } else { 0.0 };
    base * libm::exp(exponent * log_growth)
}

/// The interest part of payment `per` (Excel's IPMT): the rate on the balance before it.
pub(crate) fn interest(rate: f64, per: f64, nper: f64, pv: f64, fv: f64, beginning: bool) -> f64 {
    if per == 1.0 {
        return if beginning { 0.0 } else { -pv * rate };
    }
    if rate == 0.0 {
        return 0.0;
    }
    let pmt = payment(rate, nper, pv, fv, beginning);
    let periods = per - if beginning { 2.0 } else { 1.0 };
    let (growth, growth_m1) = growth_and_minus_one(rate, periods);
    if beginning {
        -(rate * pv * growth + pmt * (1.0 + rate) * growth_m1 + rate * pmt)
    } else {
        -(rate * pv * growth + pmt * growth_m1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_input_returns_the_excel_error_kind() {
        use crate::excel_error::ExcelError;
        #[allow(dead_code)]
        fn d(y: i32, m: u32, day: u32) -> chrono::DateTime<chrono::Utc> {
            use chrono::TimeZone;
            chrono::Utc
                .with_ymd_and_hms(y, m, day, 0, 0, 0)
                .single()
                .expect("valid test date")
        }
        let err = calculate_days_between(&d(2024, 1, 1), &d(2025, 1, 1), 9).unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
    }

    #[test]
    fn payments_match_excel() {
        let close = |a: f64, b: f64| (a - b).abs() <= 1e-14 * b.abs();
        // =PMT(0.004, 0.5, 200000) is -401199.6007980057 in Excel
        assert!(close(
            payment(0.004, 0.5, 200000.0, 0.0, false),
            -401199.6007980057
        ));
        // =PPMT(0.5, 1, 360, 200000) is -4.047126133948645E-59 in Excel
        assert!(close(
            principal(0.5, 1.0, 360.0, 200000.0, 0.0, false),
            -4.047126133948645e-59
        ));
        // =PPMT(0.004, 1, 0.5, 200000) is -400399.6007980057 in Excel
        assert!(close(
            principal(0.004, 1.0, 0.5, 200000.0, 0.0, false),
            -400399.6007980057
        ));
        // =IPMT(0.004, 1, 0.5, 200000) is -800 in Excel
        assert_eq!(interest(0.004, 1.0, 0.5, 200000.0, 0.0, false), -800.0);
        // fractional periods and payments at the start (Excel's values as shown, to 4 decimals):
        // =IPMT(0.004, 2, 1.5, 200000) is -267.1991, =IPMT(0.004, 2.5, 3, 200000) -401.1976,
        // =IPMT(0.004, 1.5, 3, 200000, 0, 1) -664.6724, =IPMT(0.004, 2.5, 3, 200000, 0, 1)
        // -399.5992, =PPMT(0.004, 2.5, 3, 200000) -66799.5121, =PPMT(0.004, 1.5, 3, 200000, 0, 1)
        // -66268.3054, =PPMT(0.004, 2.5, 3, 200000, 100, 1) -66566.6453
        let near = |a: f64, b: f64| (a - b).abs() < 1e-4;
        assert!(near(
            interest(0.004, 2.0, 1.5, 200000.0, 0.0, false),
            -267.1991
        ));
        assert!(near(
            interest(0.004, 2.5, 3.0, 200000.0, 0.0, false),
            -401.1976
        ));
        assert!(near(
            interest(0.004, 1.5, 3.0, 200000.0, 0.0, true),
            -664.6724
        ));
        assert!(near(
            interest(0.004, 2.5, 3.0, 200000.0, 0.0, true),
            -399.5992
        ));
        assert!(near(
            principal(0.004, 2.5, 3.0, 200000.0, 0.0, false),
            -66799.5121
        ));
        assert!(near(
            principal(0.004, 1.5, 3.0, 200000.0, 0.0, true),
            -66268.3054
        ));
        assert!(near(
            principal(0.004, 2.5, 3.0, 200000.0, 100.0, true),
            -66566.6453
        ));
    }
}
