// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::date_time_base::{get_days_in_month, is_last_day_of_month};
use chrono::{DateTime, Datelike, NaiveDate, Utc};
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

pub(crate) fn get_previous_coupon_date(
    settlement: NaiveDate,
    maturity: NaiveDate,
    frequency: i32,
) -> Result<NaiveDate, Box<dyn Error + Send + Sync>> {
    get_previous_coupon_date_eom(
        settlement,
        maturity,
        frequency,
        is_last_day_of_month(maturity),
    )
}

pub(crate) fn get_previous_coupon_date_eom(
    settlement: NaiveDate,
    maturity: NaiveDate,
    frequency: i32,
    eom: bool,
) -> Result<NaiveDate, Box<dyn Error + Send + Sync>> {
    let months_between = 12 / frequency;
    let mut current_date = maturity;

    while current_date > settlement {
        // Move back by the coupon period
        let year = current_date.year()
            - (if current_date.month() <= months_between as u32 {
                1
            } else {
                0
            });
        let month = if current_date.month() <= months_between as u32 {
            12 - (months_between as u32 - current_date.month())
        } else {
            current_date.month() - months_between as u32
        };

        let day = if eom {
            get_days_in_month(year, month)
        } else {
            std::cmp::min(current_date.day(), get_days_in_month(year, month))
        };

        current_date =
            NaiveDate::from_ymd_opt(year, month, day).ok_or("Invalid date calculation")?;
    }

    Ok(current_date)
}

pub(crate) fn get_next_coupon_date_coup_num(
    settlement: NaiveDate,
    maturity: NaiveDate,
    frequency: i32,
) -> Result<NaiveDate, Box<dyn Error + Send + Sync>> {
    let months_between = 12 / frequency;
    let mut current = maturity;
    let mut previous = None;

    while current > settlement {
        previous = Some(current);

        // Move back by one period
        let new_month = if current.month() <= months_between as u32 {
            12 - (months_between - current.month() as i32) as u32
        } else {
            current.month() - months_between as u32
        };

        let new_year = current.year()
            - if current.month() <= months_between as u32 {
                1
            } else {
                0
            };

        if let Some(new_date) = NaiveDate::from_ymd_opt(
            new_year,
            new_month,
            std::cmp::min(current.day(), get_days_in_month(new_year, new_month)),
        ) {
            current = new_date;
        } else {
            return Err("COUPNUM: Invalid date calculation".into());
        }
    }

    previous.ok_or_else(|| "COUPNUM: Could not find next coupon date".into())
}

pub(crate) fn get_next_coupon_date(
    settlement: NaiveDate,
    maturity: NaiveDate,
    frequency: i32,
) -> Result<NaiveDate, Box<dyn Error + Send + Sync>> {
    let months_between = 12 / frequency;
    let mut current_date = maturity;
    let mut next_date = maturity;

    // Walk backward from maturity, tracking the last position that was > settlement
    while current_date > settlement {
        next_date = current_date;

        // Move back by the coupon period
        let year = current_date.year()
            - (if current_date.month() <= months_between as u32 {
                1
            } else {
                0
            });
        let month = if current_date.month() <= months_between as u32 {
            12 - (months_between as u32 - current_date.month())
        } else {
            current_date.month() - months_between as u32
        };

        let day = std::cmp::min(current_date.day(), get_days_in_month(year, month));

        current_date =
            NaiveDate::from_ymd_opt(year, month, day).ok_or("Invalid date calculation")?;
    }

    Ok(next_date)
}

/// EOM-aware version of get_next_coupon_date.
/// When maturity falls on end-of-month, all coupon dates snap to their month-end.
pub(crate) fn get_next_coupon_date_eom(
    settlement: NaiveDate,
    maturity: NaiveDate,
    frequency: i32,
) -> Result<NaiveDate, Box<dyn Error + Send + Sync>> {
    let months_between = 12 / frequency;
    let eom = is_last_day_of_month(maturity);
    let mut current_date = maturity;
    let mut next_date = maturity;

    while current_date > settlement {
        next_date = current_date;

        let year = current_date.year()
            - (if current_date.month() <= months_between as u32 {
                1
            } else {
                0
            });
        let month = if current_date.month() <= months_between as u32 {
            12 - (months_between as u32 - current_date.month())
        } else {
            current_date.month() - months_between as u32
        };

        let day = if eom {
            get_days_in_month(year, month)
        } else {
            std::cmp::min(current_date.day(), get_days_in_month(year, month))
        };

        current_date =
            NaiveDate::from_ymd_opt(year, month, day).ok_or("Invalid date calculation")?;
    }

    Ok(next_date)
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
