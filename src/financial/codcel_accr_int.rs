// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::date_and_time::add_months::{end_of_month, is_end_of_month};
use chrono::{DateTime, Datelike, Months, NaiveDate, Utc};
use std::error::Error;

type Days = Result<f64, Box<dyn Error + Send + Sync>>;
type Date = Result<NaiveDate, Box<dyn Error + Send + Sync>>;

const OUT_OF_RANGE: &str = "#NUM! ACCRINT: A coupon date is out of range";

/// The coupon dates around the first interest date.
struct Coupons {
    period: Months,
    /// First interest is on the last day of a month, and so is every coupon.
    at_end_of_month: bool,
}

impl Coupons {
    fn before(&self, date: NaiveDate) -> Date {
        self.coupon(date.checked_sub_months(self.period))
    }

    fn after(&self, date: NaiveDate) -> Date {
        self.coupon(date.checked_add_months(self.period))
    }

    /// Each date is counted from the one next to it: after a February, a coupon on the 30th stays on the 28th.
    fn coupon(&self, date: Option<NaiveDate>) -> Date {
        let date = date
            .filter(|date| date.year() >= 1900)
            .ok_or(OUT_OF_RANGE)?;
        Ok(if self.at_end_of_month {
            end_of_month(date)
        } else {
            date
        })
    }
}

fn is_end_of_february(date: NaiveDate) -> bool {
    date.month() == 2 && is_end_of_month(date)
}

/// The days from `start` to `end` in months of 30 days, from the day of the month each counts as.
fn thirty_360(start: NaiveDate, start_day: u32, end: NaiveDate, end_day: u32) -> f64 {
    let months = (end.year() - start.year()) * 12 + end.month() as i32 - start.month() as i32;
    f64::from(months * 30 + end_day as i32 - start_day as i32)
}

/// The days of interest, negative where `end` is before `start`.
fn accrual_days(start: NaiveDate, end: NaiveDate, basis: i32) -> f64 {
    let (start_day, end_day) = (start.day(), end.day());
    match basis {
        1..=3 => (end - start).num_days() as f64,
        4 => thirty_360(start, start_day.min(30), end, end_day.min(30)),
        _ => {
            let from_february = is_end_of_february(start);
            let is_thirtieth =
                (end_day == 31 && start_day >= 30) || (from_february && is_end_of_february(end));
            let start_day = if from_february { 30 } else { start_day.min(30) };
            thirty_360(
                start,
                start_day,
                end,
                if is_thirtieth { 30 } else { end_day },
            )
        }
    }
}

/// The days of the coupon period that the issue date is in.
fn days_of_first_period(start: NaiveDate, end: NaiveDate, frequency: i32, basis: i32) -> f64 {
    let day = |date: NaiveDate| {
        if is_end_of_february(date) {
            30
        } else {
            date.day().min(30)
        }
    };
    match basis {
        1 | 4 => accrual_days(start, end, basis),
        3 => 365.0 / f64::from(frequency),
        _ => thirty_360(start, day(start), end, day(end)),
    }
}

/// The coupon periods from the issue to the settlement: the part of a period after the issue, the whole periods,
/// and the part before the settlement.
///
/// Excel's own results differ from its documentation in some ways, which are followed here:
/// - A settlement on a coupon date ends a part of a period, whose days are counted: 92/90 for basis 2.
/// - A settlement before the coupon date that first interest follows takes days off again.
/// - With `calc_method` FALSE, the whole periods up to that date are left out.
fn accrued_periods(
    issue: NaiveDate,
    first_interest: NaiveDate,
    settlement: NaiveDate,
    frequency: i32,
    basis: i32,
    calc_method: bool,
) -> Days {
    let coupons = Coupons {
        period: Months::new(12 / frequency as u32),
        at_end_of_month: is_end_of_month(first_interest),
    };
    let before_first_interest = coupons.before(first_interest)?;
    let days_of_period = match basis {
        1 => (first_interest - before_first_interest).num_days() as f64,
        3 => 365.0 / f64::from(frequency),
        _ => 360.0 / f64::from(frequency),
    };

    // The coupon date that the last part is counted from.
    let mut last = before_first_interest;
    if calc_method && settlement > first_interest {
        last = first_interest;
        loop {
            let next = coupons.after(last)?;
            if next >= settlement {
                break;
            }
            last = next;
        }
    }
    if last < issue {
        return Ok(accrual_days(issue, settlement, basis) / days_of_period);
    }

    // The first coupon date from the issue on, and the one before it.
    let mut first = last;
    let mut whole_periods = 0;
    let before = loop {
        let previous = coupons.before(first)?;
        if previous < issue {
            break previous;
        }
        first = previous;
        whole_periods += 1;
    };
    if !calc_method {
        whole_periods = 0;
    }
    let first_part =
        accrual_days(issue, first, basis) / days_of_first_period(before, first, frequency, basis);
    let last_part = accrual_days(last, settlement, basis) / days_of_period;
    Ok(first_part + f64::from(whole_periods) + last_part)
}

/// Calculates the accrued interest for a security that pays periodic interest.
///
/// ACCRINT = par * (rate / frequency) * coupon periods from the issue to the settlement
#[allow(clippy::too_many_arguments)]
pub fn codcel_accr_int(
    issue_date: DateTime<Utc>,
    first_interest: DateTime<Utc>,
    settlement_date: DateTime<Utc>,
    rate: f64,
    par: f64,
    frequency: i32,
    basis: Option<i32>,
    calc_method: Option<bool>,
) -> Result<f64, Box<dyn Error + Send + Sync>> {
    let basis = basis.unwrap_or(0);

    if ![1, 2, 4].contains(&frequency) {
        return Err("#NUM! ACCRINT: Frequency must be 1, 2, or 4".into());
    }
    if !(0..=4).contains(&basis) {
        return Err("#NUM! ACCRINT: Basis must be between 0 and 4".into());
    }
    let (issue, settlement) = (issue_date.date_naive(), settlement_date.date_naive());
    if settlement <= issue {
        return Err("#NUM! ACCRINT: Settlement date must be after issue date".into());
    }
    if rate <= 0.0 || par <= 0.0 {
        return Err("#NUM! ACCRINT: Rate and par value must be positive".into());
    }

    let periods = accrued_periods(
        issue,
        first_interest.date_naive(),
        settlement,
        frequency,
        basis,
        calc_method.unwrap_or(true),
    )?;
    Ok(par * (rate / f64::from(frequency)) * periods)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn dt(year: i32, month: u32, day: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(year, month, day, 0, 0, 0)
            .single()
            .expect("valid test date")
    }

    // -------------------------------------------------------------------------
    // Basis 0 (US 30/360)
    // -------------------------------------------------------------------------

    #[test]
    fn test_basis_0_semi_basic() {
        // =ACCRINT(DATE(2024,1,1),DATE(2024,7,1),DATE(2024,10,1),0.08,1000,2,0)
        // Settlement (Oct 1) is mid-way through [Jul,Jan 2025] coupon period.
        // Full period [Jan,Jul] = 1.0; partial [Jul,Oct] = 90/180.
        // result = 1000 * 0.04 * (1.0 + 90/180) = 1000 * 0.04 * 1.5 = 60.0
        let result = codcel_accr_int(
            dt(2024, 1, 1),
            dt(2024, 7, 1),
            dt(2024, 10, 1),
            0.08,
            1000.0,
            2,
            Some(0),
            None,
        )
        .unwrap();
        assert!((result - 60.0).abs() < 0.000001, "got {result}");
    }

    #[test]
    fn test_basis_0_quarterly_settlement_on_quasi() {
        // =ACCRINT(DATE(2024,1,1),DATE(2024,7,1),DATE(2024,10,1),0.08,1000,4,0)
        // Quasi-coupon dates: Jan1, Apr1, Jul1, Oct1.
        // Periods [Jan,Apr] and [Apr,Jul] are full (< settlement). [Jul,Oct] is
        // a "partial" period that ends exactly at settlement: 90/90 = 1.0.
        // result = 1000 * 0.02 * (1 + 1 + 1) = 60.0
        let result = codcel_accr_int(
            dt(2024, 1, 1),
            dt(2024, 7, 1),
            dt(2024, 10, 1),
            0.08,
            1000.0,
            4,
            Some(0),
            None,
        )
        .unwrap();
        assert!((result - 60.0).abs() < 0.000001, "got {result}");
    }

    #[test]
    fn test_basis_0_annual() {
        // =ACCRINT(DATE(2024,1,1),DATE(2025,1,1),DATE(2025,7,1),0.06,1000,1,0)
        // Full period [Jan 2024, Jan 2025] = 1.0; partial [Jan 2025, Jul 2025] = 180/360.
        // result = 1000 * 0.06 * 1.5 = 90.0
        let result = codcel_accr_int(
            dt(2024, 1, 1),
            dt(2025, 1, 1),
            dt(2025, 7, 1),
            0.06,
            1000.0,
            1,
            Some(0),
            None,
        )
        .unwrap();
        assert!((result - 90.0).abs() < 0.000001, "got {result}");
    }

    // -------------------------------------------------------------------------
    // Basis 1 (actual/actual) — including the bug-fix case
    // -------------------------------------------------------------------------

    #[test]
    fn test_basis_1_annual_issue_on_quasi() {
        // =ACCRINT(DATE(2024,1,1),DATE(2025,1,1),DATE(2025,6,15),0.05,1000,1,1)
        // issue=Jan1 2024 is on quasi schedule.
        // Full period [Jan1 2024, Jan1 2025] <= settlement -> 1.0.
        // Partial [Jan1 2025, Jan1 2026]: a = actual(Jan1 2025, Jun15 2025) = 165;
        // NL = reference_nl = actual(Jan1 2024, Jan1 2025) = 366 (2024 is leap year).
        // result = 1000 * 0.05 * (1.0 + 165/366)
        let expected = 1000.0 * 0.05 * (1.0 + 165.0 / 366.0);
        let result = codcel_accr_int(
            dt(2024, 1, 1),
            dt(2025, 1, 1),
            dt(2025, 6, 15),
            0.05,
            1000.0,
            1,
            Some(1),
            None,
        )
        .unwrap();
        assert!(
            (result - expected).abs() < 0.000001,
            "got {result}, expected {expected}"
        );
    }

    #[test]
    fn test_basis_1_annual_issue_not_on_quasi() {
        // =ACCRINT(DATE(2023,3,15),DATE(2023,9,15),DATE(2024,6,15),0.12,5000,1,1)
        // Issue NOT on quasi-coupon schedule.
        // Period [2022-09-15,2023-09-15] partial (first odd): a=184,
        //   NL=actual(2022-09-15,2023-09-15)=365 (per-period NL).
        // Period [2023-09-15,2024-09-15] partial: a=274,
        //   NL=reference_nl=365.
        // result = 5000 * 0.12 * (184/365 + 274/365)
        let result = codcel_accr_int(
            dt(2023, 3, 15),
            dt(2023, 9, 15),
            dt(2024, 6, 15),
            0.12,
            5000.0,
            1,
            Some(1),
            None,
        )
        .unwrap();
        assert!(
            (result - 752.8767123287671).abs() < 0.000001,
            "got {result}"
        );
    }

    #[test]
    fn test_basis_1_semi_issue_not_on_quasi() {
        // =ACCRINT(DATE(2023,3,15),DATE(2023,9,15),DATE(2024,6,15),0.05,1000,2,1,TRUE)
        // Issue=Mar15 not on semi-annual quasi schedule.
        // reference_nl = actual(2023-03-15, 2023-09-15) = 184.
        // [2022-09-15,2023-09-15] partial to [2023-03-15,2023-09-15]: a=184, NL=184 → 1.0.
        // [2023-09-15,2024-03-15] full (< settlement=Jun15): 1.0.
        // [2024-03-15,2024-09-15] partial to [2024-03-15,2024-06-15]: a=92, NL=184.
        // result = 1000 * 0.025 * (1.0 + 1.0 + 92/184)
        let nl: f64 = 184.0;
        let expected = 1000.0 * 0.025 * (1.0 + 1.0 + 92.0 / nl);
        let result = codcel_accr_int(
            dt(2023, 3, 15),
            dt(2023, 9, 15),
            dt(2024, 6, 15),
            0.05,
            1000.0,
            2,
            Some(1),
            Some(true),
        )
        .unwrap();
        assert!(
            (result - expected).abs() < 0.000001,
            "got {result}, expected {expected}"
        );
    }

    // -------------------------------------------------------------------------
    // Basis 2 (actual/360) — including the two bug-fix cases
    // -------------------------------------------------------------------------

    #[test]
    fn test_basis_2_qtr_settlement_on_quasi() {
        // =ACCRINT(DATE(2024,1,1),DATE(2024,7,1),DATE(2024,10,1),0.08,1000,4,2)
        // [Jan,Apr] and [Apr,Jul] are whole; [Jul,Oct] ends at the settlement: 92/90.
        // result = 1000 * 0.02 * (1 + 1 + 92/90)
        let result = codcel_accr_int(
            dt(2024, 1, 1),
            dt(2024, 7, 1),
            dt(2024, 10, 1),
            0.08,
            1000.0,
            4,
            Some(2),
            None,
        )
        .unwrap();
        assert!(
            (result - 60.44444444444444).abs() < 0.000001,
            "got {result}"
        );
    }

    #[test]
    fn test_basis_2_qtr_high_par_settlement_on_quasi() {
        // =ACCRINT(DATE(2024,1,1),DATE(2024,7,1),DATE(2024,10,1),0.12,5000,4,2)
        // Same structure as above, par=5000, rate=0.12.
        // result = 5000 * 0.03 * (1 + 1 + 92/90)
        let result = codcel_accr_int(
            dt(2024, 1, 1),
            dt(2024, 7, 1),
            dt(2024, 10, 1),
            0.12,
            5000.0,
            4,
            Some(2),
            None,
        )
        .unwrap();
        assert!(
            (result - 453.3333333333333).abs() < 0.000001,
            "got {result}"
        );
    }

    #[test]
    fn test_basis_2_semi_settlement_mid_period() {
        // =ACCRINT(DATE(2024,1,1),DATE(2024,7,1),DATE(2024,10,1),0.08,1000,2,2)
        // [Jan,Jul] full (< Oct 1) → 1.0.
        // [Jul,Jan 2025] partial to [Jul,Oct]: actual=92 / NL=180.
        // result = 1000 * 0.04 * (1.0 + 92/180) = 60.44444...
        let result = codcel_accr_int(
            dt(2024, 1, 1),
            dt(2024, 7, 1),
            dt(2024, 10, 1),
            0.08,
            1000.0,
            2,
            Some(2),
            None,
        )
        .unwrap();
        assert!(
            (result - 60.44444444444444).abs() < 0.000001,
            "got {result}"
        );
    }

    // -------------------------------------------------------------------------
    // Basis 3 (actual/365)
    // -------------------------------------------------------------------------

    #[test]
    fn test_basis_3_semi_settlement_mid_period() {
        // =ACCRINT(DATE(2024,1,1),DATE(2024,7,1),DATE(2024,10,1),0.08,1000,2,3)
        // [Jan,Jul] full → 1.0; partial [Jul,Oct]: actual=92 / NL=182.5.
        // result = 1000 * 0.04 * (1.0 + 92/182.5)
        let expected = 1000.0 * 0.04 * (1.0 + 92.0 / (365.0 / 2.0));
        let result = codcel_accr_int(
            dt(2024, 1, 1),
            dt(2024, 7, 1),
            dt(2024, 10, 1),
            0.08,
            1000.0,
            2,
            Some(3),
            None,
        )
        .unwrap();
        assert!(
            (result - expected).abs() < 0.000001,
            "got {result}, expected {expected}"
        );
    }

    #[test]
    fn test_basis_3_annual_long_period() {
        // =ACCRINT(DATE(2023,3,15),DATE(2023,9,15),DATE(2024,6,15),0.05,1000,2,3,TRUE)
        // [Mar15,Sep15] full → 1.0; [Sep15,Mar15 2024] full → 1.0;
        // partial [Mar15 2024,Jun15 2024]: actual=92 / NL=182.5.
        // result = 1000 * 0.025 * (1 + 1 + 92/182.5)
        let expected = 1000.0 * 0.025 * (1.0 + 1.0 + 92.0 / (365.0 / 2.0));
        let result = codcel_accr_int(
            dt(2023, 3, 15),
            dt(2023, 9, 15),
            dt(2024, 6, 15),
            0.05,
            1000.0,
            2,
            Some(3),
            Some(true),
        )
        .unwrap();
        assert!(
            (result - expected).abs() < 0.000001,
            "got {result}, expected {expected}"
        );
    }

    // -------------------------------------------------------------------------
    // Basis 4 (European 30/360)
    // -------------------------------------------------------------------------

    #[test]
    fn test_basis_4_semi() {
        // =ACCRINT(DATE(2024,1,1),DATE(2024,7,1),DATE(2024,10,1),0.08,1000,2,4)
        // European 30/360: [Jan,Jul] = 180 days, NL=180 → 1.0.
        // Partial [Jul,Oct]: 30E/360 days = 90 / NL=180.
        // result = 1000 * 0.04 * (1.0 + 90/180) = 60.0
        let result = codcel_accr_int(
            dt(2024, 1, 1),
            dt(2024, 7, 1),
            dt(2024, 10, 1),
            0.08,
            1000.0,
            2,
            Some(4),
            None,
        )
        .unwrap();
        assert!((result - 60.0).abs() < 0.000001, "got {result}");
    }

    // -------------------------------------------------------------------------
    // Default basis (omitted = 0)
    // -------------------------------------------------------------------------

    #[test]
    fn test_default_basis_is_zero() {
        // Omitting basis should give the same result as basis=0.
        let with_basis = codcel_accr_int(
            dt(2024, 1, 1),
            dt(2024, 7, 1),
            dt(2024, 10, 1),
            0.08,
            1000.0,
            2,
            Some(0),
            None,
        )
        .unwrap();
        let default_basis = codcel_accr_int(
            dt(2024, 1, 1),
            dt(2024, 7, 1),
            dt(2024, 10, 1),
            0.08,
            1000.0,
            2,
            None,
            None,
        )
        .unwrap();
        assert!((with_basis - default_basis).abs() < 0.000001);
    }

    // -------------------------------------------------------------------------
    // calc_method = FALSE
    // -------------------------------------------------------------------------

    #[test]
    fn test_calc_method_false_leaves_out_whole_periods() {
        // =ACCRINT(DATE(2024,1,1),DATE(2024,7,1),DATE(2024,10,1),0.08,1000,4,2,FALSE)
        // The issue is on a coupon date. [Jan,Apr] is left out; from Apr1, before first interest: 183/90.
        let result = codcel_accr_int(
            dt(2024, 1, 1),
            dt(2024, 7, 1),
            dt(2024, 10, 1),
            0.08,
            1000.0,
            4,
            Some(2),
            Some(false),
        )
        .unwrap();
        assert!((result - 40.666666666666664).abs() < 1e-9, "got {result}");
    }

    #[test]
    fn test_calc_method_false_issue_not_on_quasi() {
        // =ACCRINT(DATE(2024,2,1),DATE(2024,7,1),DATE(2024,7,1),0.08,1000,4,2,FALSE)
        // [Feb1,Apr1] is 60/90 and [Apr1,Jul1], up to the settlement, 91/90.
        let result = codcel_accr_int(
            dt(2024, 2, 1),
            dt(2024, 7, 1),
            dt(2024, 7, 1),
            0.08,
            1000.0,
            4,
            Some(2),
            Some(false),
        )
        .unwrap();
        assert!(
            (result - 33.55555555555555).abs() < 0.000001,
            "got {result}"
        );
    }

    // -------------------------------------------------------------------------
    // Settlement equals issue — #NUM!
    // -------------------------------------------------------------------------

    #[test]
    fn test_settlement_equals_issue_is_an_error() {
        let result = codcel_accr_int(
            dt(2024, 1, 1),
            dt(2024, 7, 1),
            dt(2024, 1, 1),
            0.08,
            1000.0,
            2,
            Some(0),
            None,
        );
        assert!(result.is_err());
    }

    // -------------------------------------------------------------------------
    // End-of-month: issue on Feb 29 leap day
    // -------------------------------------------------------------------------

    #[test]
    fn test_leap_year_issue_feb29_basis_2() {
        // =ACCRINT(DATE(2024,2,29),DATE(2024,8,31),DATE(2024,11,30),0.035,1000,2,2)
        // add_months(Aug31, -6) → Feb 29 (preserved end-of-month in leap year).
        // [Feb29,Aug31] full (< Nov30) → 1.0.
        // Partial [Aug31,Feb28 2025] clipped to [Aug31,Nov30]: actual=91, NL=180.
        // result = 1000 * 0.0175 * (1.0 + 91/180)
        let expected = 1000.0 * 0.0175 * (1.0 + 91.0 / 180.0);
        let result = codcel_accr_int(
            dt(2024, 2, 29),
            dt(2024, 8, 31),
            dt(2024, 11, 30),
            0.035,
            1000.0,
            2,
            Some(2),
            None,
        )
        .unwrap();
        assert!(
            (result - expected).abs() < 0.000001,
            "got {result}, expected {expected}"
        );
    }

    // -------------------------------------------------------------------------
    // Error cases
    // -------------------------------------------------------------------------

    #[test]
    fn test_error_invalid_frequency() {
        // Frequency must be in 1..=4; 5 is out of range.
        let err = codcel_accr_int(
            dt(2024, 1, 1),
            dt(2024, 7, 1),
            dt(2024, 10, 1),
            0.08,
            1000.0,
            5,
            Some(0),
            None,
        );
        assert!(err.is_err());
    }

    #[test]
    fn test_error_settlement_before_issue() {
        let err = codcel_accr_int(
            dt(2024, 6, 1),
            dt(2024, 12, 1),
            dt(2024, 1, 1),
            0.08,
            1000.0,
            2,
            Some(0),
            None,
        );
        assert!(err.is_err());
    }

    #[test]
    fn test_first_interest_before_issue() {
        let result = codcel_accr_int(
            dt(2024, 6, 1),
            dt(2024, 1, 1),
            dt(2024, 12, 1),
            0.08,
            1000.0,
            2,
            Some(0),
            None,
        )
        .unwrap();
        assert!((result - 40.0).abs() < 1e-9, "got {result}");
    }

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
        let err = codcel_accr_int(
            d(2024, 1, 1),
            d(2024, 7, 1),
            d(2024, 3, 1),
            0.05,
            1000.0,
            5,
            None,
            None,
        )
        .unwrap_err();
        assert_eq!(ExcelError::from_err(err.as_ref()), ExcelError::Num, "{err}");
    }
}
