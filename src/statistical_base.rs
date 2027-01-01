// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::aggregate_args::{
    collect_cell_pairs, collect_number_pairs, collect_numbers, collect_numbers_a,
    collect_numbers_in_ref, for_each_number, ArgPolicy,
};
use crate::area::{
    is_several, map_args, numbers_only, process_area_float_bool_to_float,
    process_area_float_float_bool_to_float, process_area_float_float_float_bool_to_float,
    process_area_float_float_float_float_bool_to_float,
    process_area_float_float_float_opt_float_opt_float_to_float,
    process_area_float_float_int_to_float, process_area_float_multi_to_float,
    process_area_int_float_bool_to_float, process_area_int_float_float_to_int,
    process_area_int_float_int_opt_int, process_area_int_int_float_bool_to_float,
};
use crate::compensated_sum::{CompensatedSum, CompensatedSumExt};
use crate::excel_error::{err_to_box, ExcelError};
use crate::statistical::codcel_beta_dist::codcel_beta_dist;
use crate::statistical::codcel_beta_dot_inv::codcel_beta_dot_inv;
use crate::statistical::codcel_binom_dot_dist::codcel_binom_dot_dist;
use crate::statistical::codcel_binom_dot_dist_dot_range::codcel_binom_dot_dist_dot_range;
use crate::statistical::codcel_binom_inv::codcel_binom_inv;
use crate::statistical::codcel_chisq_dist::codcel_chisq_dist;
use crate::statistical::codcel_chisq_dist_rt::codcel_chisq_dist_rt_vec;
use crate::statistical::codcel_chisq_inv::codcel_chisq_inv_vec;
use crate::statistical::codcel_chisq_inv_rt::codcel_chisq_inv_rt_vec;
use crate::statistical::codcel_confidence_norm::codcel_confidence_norm;
use crate::statistical::codcel_confidence_t::codcel_confidence_t;
use crate::statistical::codcel_correl::codcel_correl;
use crate::statistical::codcel_covariance_p::codcel_covariance_p;
use crate::statistical::codcel_covariance_s::codcel_covariance_s;
use crate::statistical::codcel_expon_dot_dist::codcel_expon_dot_dist;
use crate::statistical::codcel_f_dist_rt::codcel_f_dist_rt_vec;
use crate::statistical::codcel_f_dot_dist::codcel_f_dot_dist;
use crate::statistical::codcel_f_dot_inv::codcel_f_dot_inv_vec;
use crate::statistical::codcel_f_dot_test::codcel_f_dot_test;
use crate::statistical::codcel_f_inv_rt::codcel_f_inv_rt_vec;
use crate::statistical::codcel_fisher::codcel_fischer_vec;
use crate::statistical::codcel_fisher_inv::codcel_fischer_inv_vec;
use crate::statistical::codcel_forecast::codcel_forecast;
use crate::statistical::codcel_forecast_ets::codcel_forecast_ets;
use crate::statistical::codcel_forecast_ets_confint::codcel_forecast_ets_confint;
use crate::statistical::codcel_forecast_ets_seasonality::codcel_forecast_ets_seasonality;
use crate::statistical::codcel_forecast_ets_stat::codcel_forecast_ets_stat;
use crate::statistical::codcel_frequency::codcel_frequency;
use crate::statistical::codcel_gamma::codcel_gamma_vec;
use crate::statistical::codcel_gamma_dot_dist::codcel_gamma_dot_dist;
use crate::statistical::codcel_gamma_dot_inv::codcel_gamma_dot_inv_vec;
use crate::statistical::codcel_gamma_ln::codcel_gamma_ln_vec;
use crate::statistical::codcel_gamma_ln_precise::codcel_gamma_ln_precise_vec;
use crate::statistical::codcel_gauss::codcel_gauss_vec;
use crate::statistical::codcel_geo_mean::codcel_geo_mean;
use crate::statistical::codcel_growth::codcel_growth_of_several;
use crate::statistical::codcel_har_mean::codcel_har_mean;
use crate::statistical::codcel_hypgeom_dot_dist::codcel_hypgeom_dot_dist;
use crate::statistical::codcel_intercept::codcel_intercept;
use crate::statistical::codcel_kurt::codcel_kurt;
use crate::statistical::codcel_large::codcel_large;
use crate::statistical::codcel_linest::codcel_linest;
use crate::statistical::codcel_log_norm_dot_dist::codcel_log_norm_dot_dist;
use crate::statistical::codcel_log_norm_inv::codcel_log_norm_inv_vec;
use crate::statistical::codcel_logest::codcel_logest;
use crate::statistical::codcel_median::codcel_median;
use crate::statistical::codcel_mode_mult::codcel_mode_mult;
use crate::statistical::codcel_mode_sngl::codcel_mode_sngl;
use crate::statistical::codcel_neg_binom_dot_dist::codcel_neg_binom_dot_dist;
use crate::statistical::codcel_norm_dot_dist::codcel_norm_dot_dist;
use crate::statistical::codcel_norm_dot_inv::codcel_norm_dot_inv_vec;
use crate::statistical::codcel_norm_dot_s_dot_dist::codcel_norm_dot_s_dot_dist;
use crate::statistical::codcel_norm_dot_s_dot_inv::codcel_norm_dot_s_dot_inv_vec;
use crate::statistical::codcel_pearson::codcel_pearson;
use crate::statistical::codcel_percent_rank_exc::codcel_percent_rank_exc;
use crate::statistical::codcel_percent_rank_inc::codcel_percent_rank_inc;
use crate::statistical::codcel_percentile_exc::codcel_percentile_exc;
use crate::statistical::codcel_percentile_inc::codcel_percentile_inc;
use crate::statistical::codcel_phi::codcel_phi_vec;
use crate::statistical::codcel_poisson_dist::codcel_poisson_dist;
use crate::statistical::codcel_prob::codcel_prob;
use crate::statistical::codcel_quartile_exc::codcel_quartile_exc;
use crate::statistical::codcel_quartile_inc::codcel_quartile_inc;
use crate::statistical::codcel_rank_avg::codcel_rank_avg;
use crate::statistical::codcel_rank_eq::codcel_rank_eq;
use crate::statistical::codcel_rsq::codcel_rsq;
use crate::statistical::codcel_skew::codcel_skew;
use crate::statistical::codcel_skew_p::codcel_skew_p;
use crate::statistical::codcel_slope::codcel_slope;
use crate::statistical::codcel_small::codcel_small;
use crate::statistical::codcel_st_dev_dot_p::codcel_st_dev_dot_p;
use crate::statistical::codcel_st_dev_s::codcel_st_dev_s;
use crate::statistical::codcel_standardize::codcel_standardize_vec;
use crate::statistical::codcel_stdeva::codcel_stdeva;
use crate::statistical::codcel_stdevpa::codcel_stdevpa;
use crate::statistical::codcel_steyx::codcel_steyx;
use crate::statistical::codcel_t_dist_rt::codcel_t_dist_rt_vec;
use crate::statistical::codcel_t_dot_dist::codcel_t_dot_dist;
use crate::statistical::codcel_t_dot_inv::codcel_t_dot_inv_vec;
use crate::statistical::codcel_t_dot_test::codcel_t_dot_test;
use crate::statistical::codcel_trend::codcel_trend_of_several;
use crate::statistical::codcel_trim_mean::codcel_trim_mean;
use crate::statistical::codcel_var_dot_p::{codcel_var_dot_p, codcel_var_p};
use crate::statistical::codcel_var_s::codcel_var_s;
use crate::statistical::codcel_vara::codcel_vara;
use crate::statistical::codcel_varpa::codcel_varpa;
use crate::statistical::codcel_weibull_dist::codcel_weibull_dist;
use crate::statistical::codcel_z_dot_test::codcel_z_dot_test;
use crate::value::Value;
use crate::value_format::ValueFormat;
use std::error::Error;

// Probability Distributions (29 functions)

/// Excel-compatible `BETA.DIST` function.
/// Evaluates the beta distribution.
/// - `x`: value at which to evaluate the distribution (between `a` and `b`).
/// - `alpha`: first shape parameter of the distribution (must be > 0).
/// - `beta`: second shape parameter of the distribution (must be > 0).
/// - `cumulative`: `true` for cumulative distribution function, `false` for probability density function.
/// - `a`: optional lower bound of the interval (defaults to 0).
/// - `b`: optional upper bound of the interval (defaults to 1).
///
/// Returns an error if `alpha` <= 0, `beta` <= 0, `x` < `a`, `x` > `b`, or `a` >= `b`.
pub fn beta_dist(
    x: Value,
    alpha: Value,
    beta: Value,
    cumulative: Value,
    a: Value,
    b: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    // A list or area gives the result for each cell, not for its first.
    crate::area::map_args(
        [x, alpha, beta, cumulative, a, b],
        |[x, alpha, beta, cumulative, a, b]| {
            let x = x.f64(value_format)?;
            let alpha = alpha.f64(value_format)?;
            let beta = beta.f64(value_format)?;
            let cumulative = cumulative.bool(value_format)?;

            let a = a.option_f64(value_format)?;
            let b = b.option_f64(value_format)?;

            Ok(Value::F64(codcel_beta_dist(
                x, alpha, beta, cumulative, a, b,
            )?))
        },
    )
}

/// Excel-compatible `BETA.INV` function.
/// Returns the inverse of the cumulative beta distribution.
/// - `probability`: probability associated with the beta distribution (between 0 and 1).
/// - `alpha`: first shape parameter of the distribution (must be > 0).
/// - `beta`: second shape parameter of the distribution (must be > 0).
/// - `a`: optional lower bound of the interval (defaults to 0).
/// - `b`: optional upper bound of the interval (defaults to 1).
///
/// Returns the value `x` such that `BETA.DIST(x, alpha, beta, TRUE, a, b) = probability`.
pub fn beta_dot_inv(
    probability: Value,
    alpha: Value,
    beta: Value,
    a: Value,
    b: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_float_float_float_opt_float_opt_float_to_float(
        probability,
        alpha,
        beta,
        a,
        b,
        value_format,
        "BETA.INV",
        codcel_beta_dot_inv,
    )
}

/// Excel-compatible `BINOM.DIST` function.
/// Evaluates the binomial distribution probability.
/// - `number_s`: number of successes in trials (must be >= 0 and <= `trials`).
/// - `trials`: total number of independent trials (must be >= 0).
/// - `probability_s`: probability of success on each trial (between 0 and 1).
/// - `cumulative`: `true` for cumulative probability `P(X <= number_s)`, `false` for probability mass `P(X = number_s)`.
///
/// Returns an error if parameters are out of valid ranges.
pub fn binom_dot_dist(
    number_s: Value,
    trials: Value,
    probability_s: Value,
    cumulative: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_int_int_float_bool_to_float(
        number_s,
        trials,
        probability_s,
        cumulative,
        value_format,
        "BINOM.DIST",
        codcel_binom_dot_dist,
    )
}

/// Excel-compatible `BINOM.DIST.RANGE` function.
/// Returns the probability of a trial result using a binomial distribution.
/// - `trials`: total number of independent trials (must be >= 0).
/// - `probability`: probability of success on each trial (between 0 and 1).
/// - `number_s`: minimum number of successes in trials.
/// - `number_s2`: optional maximum number of successes. If omitted, returns `P(X = number_s)`.
///
/// Returns `P(number_s <= X <= number_s2)` when `number_s2` is provided.
pub fn binom_dot_dist_dot_range(
    trials: Value,
    probability: Value,
    number_s: Value,
    number_s2: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_int_float_int_opt_int(
        trials,
        probability,
        number_s,
        number_s2,
        value_format,
        "BINOM.DIST.RANGE",
        codcel_binom_dot_dist_dot_range,
    )
}

/// Excel-compatible `BINOM.INV` function.
/// Returns the smallest value for which the cumulative binomial distribution is >= `alpha`.
/// - `trials`: total number of independent trials (must be >= 0).
/// - `probability_s`: probability of success on each trial (between 0 and 1).
/// - `alpha`: criterion probability (between 0 and 1).
///
/// Returns the smallest integer `k` such that `BINOM.DIST(k, trials, probability_s, TRUE) >= alpha`.
pub fn binom_inv(
    trails: Value,
    probability_s: Value,
    alpha: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_int_float_float_to_int(
        trails,
        probability_s,
        alpha,
        value_format,
        "BINOMINV",
        codcel_binom_inv,
    )
}

/// Excel-compatible `CHISQ.DIST` function.
/// Evaluates the chi-squared distribution.
/// - `x`: value at which to evaluate the distribution (must be >= 0).
/// - `degrees_freedom`: degrees of freedom (must be >= 1 and <= 10^10).
/// - `cumulative`: `true` for cumulative distribution function, `false` for probability density function.
///
/// Returns an error if `x` < 0 or `degrees_freedom` is out of range.
pub fn chisq_dist(
    x: Value,
    degrees_freedom: Value,
    cumulative: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_float_float_bool_to_float(
        x,
        degrees_freedom,
        cumulative,
        value_format,
        "CHISQ.DIST",
        codcel_chisq_dist,
    )
}

/// Excel-compatible `CHISQ.DIST.RT` function.
/// Returns the right-tailed probability of the chi-squared distribution.
/// - `x`: value at which to evaluate the distribution (must be >= 0).
/// - `degrees_freedom`: degrees of freedom (must be >= 1 and <= 10^10).
///
/// Returns `P(X > x)` where X follows a chi-squared distribution.
pub fn chisq_dist_rt(
    x: Value,
    degrees_freedom: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_float_multi_to_float(
        vec![x, degrees_freedom],
        value_format,
        "CHISQ.DIST.RT",
        codcel_chisq_dist_rt_vec,
    )
}

/// Excel-compatible `CHISQ.INV` function.
/// Returns the inverse of the left-tailed probability of the chi-squared distribution.
/// - `probability`: probability associated with the chi-squared distribution (between 0 and 1).
/// - `degrees_freedom`: degrees of freedom (must be >= 1 and <= 10^10).
///
/// Returns the value `x` such that `CHISQ.DIST(x, degrees_freedom, TRUE) = probability`.
pub fn chisq_inv(
    probability: Value,
    degrees_freedom: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_float_multi_to_float(
        vec![probability, degrees_freedom],
        value_format,
        "CHISQ.INV",
        codcel_chisq_inv_vec,
    )
}

/// Excel-compatible `CHISQ.INV.RT` function.
/// Returns the inverse of the right-tailed probability of the chi-squared distribution.
/// - `probability`: right-tailed probability (between 0 and 1).
/// - `degrees_freedom`: degrees of freedom (must be >= 1 and <= 10^10).
///
/// Returns the value `x` such that `CHISQ.DIST.RT(x, degrees_freedom) = probability`.
pub fn chisq_inv_rt(
    probability: Value,
    degrees_freedom: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_float_multi_to_float(
        vec![probability, degrees_freedom],
        value_format,
        "CHISQ.INV.RT",
        codcel_chisq_inv_rt_vec,
    )
}

/// Excel-compatible `EXPON.DIST` function.
/// Evaluates the exponential distribution.
/// - `x`: value at which to evaluate the distribution (must be >= 0).
/// - `lambda`: rate parameter of the distribution (must be > 0).
/// - `cumulative`: `true` for cumulative distribution function `1 - e^(-lambda*x)`, `false` for probability density function `lambda * e^(-lambda*x)`.
///
/// Returns an error if `x` < 0 or `lambda` <= 0.
pub fn expon_dot_dist(
    x: Value,
    lambda: Value,
    cumulative: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_float_float_bool_to_float(
        x,
        lambda,
        cumulative,
        value_format,
        "EXPON.DIST",
        codcel_expon_dot_dist,
    )
}

/// Excel-compatible `F.DIST` function.
/// Evaluates the F probability distribution.
/// - `x`: value at which to evaluate the distribution (must be >= 0).
/// - `df1`: numerator degrees of freedom (must be >= 1).
/// - `df2`: denominator degrees of freedom (must be >= 1).
/// - `cumulative`: `true` for cumulative distribution function, `false` for probability density function.
///
/// Returns an error if parameters are out of valid ranges.
pub fn f_dot_dist(
    x: Value,
    df1: Value,
    df2: Value,
    cumulative: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_float_float_float_bool_to_float(
        x,
        df1,
        df2,
        cumulative,
        value_format,
        "F.DIST",
        codcel_f_dot_dist,
    )
}

/// Excel-compatible `F.DIST.RT` function.
/// Returns the right-tailed F probability distribution.
/// - `x`: value at which to evaluate the distribution (must be >= 0).
/// - `df1`: numerator degrees of freedom (must be >= 1).
/// - `df2`: denominator degrees of freedom (must be >= 1).
///
/// Returns `P(X > x)` where X follows an F distribution.
pub fn f_dist_rt(
    x: Value,
    df1: Value,
    df2: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_float_multi_to_float(
        vec![x, df1, df2],
        value_format,
        "F.DIST.RT",
        codcel_f_dist_rt_vec,
    )
}

/// Excel-compatible `F.INV` function.
/// Returns the inverse of the F probability distribution (left-tailed).
/// - `p`: probability associated with the F distribution (between 0 and 1).
/// - `df1`: numerator degrees of freedom (must be >= 1).
/// - `df2`: denominator degrees of freedom (must be >= 1).
///
/// Returns the value `x` such that `F.DIST(x, df1, df2, TRUE) = p`.
pub fn f_dot_inv(
    p: Value,
    df1: Value,
    df2: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_float_multi_to_float(
        vec![p, df1, df2],
        value_format,
        "F.INV",
        codcel_f_dot_inv_vec,
    )
}

/// Excel-compatible `F.INV.RT` function.
/// Returns the inverse of the right-tailed F probability distribution.
/// - `p`: right-tailed probability (between 0 and 1).
/// - `df1`: numerator degrees of freedom (must be >= 1).
/// - `df2`: denominator degrees of freedom (must be >= 1).
///
/// Returns the value `x` such that `F.DIST.RT(x, df1, df2) = p`.
pub fn f_inv_rt(
    p: Value,
    df1: Value,
    df2: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_float_multi_to_float(
        vec![p, df1, df2],
        value_format,
        "F.INV.RT",
        codcel_f_inv_rt_vec,
    )
}

/// Excel-compatible `GAMMA` function.
/// Returns the gamma function value.
/// - `x`: value at which to evaluate the gamma function.
///
/// Returns `Γ(x)`. Returns an error if `x` is zero or a negative integer.
pub fn gamma(x: Value, value_format: &ValueFormat) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_float_multi_to_float(vec![x], value_format, "GAMMA", codcel_gamma_vec)
}

/// Excel-compatible `GAMMA.DIST` function.
/// Evaluates the gamma distribution.
/// - `x`: value at which to evaluate the distribution (must be >= 0).
/// - `alpha`: shape parameter (must be > 0).
/// - `beta`: scale parameter (must be > 0).
/// - `cumulative`: `true` for cumulative distribution function, `false` for probability density function.
///
/// Returns an error if parameters are out of valid ranges.
pub fn gamma_dot_dist(
    x: Value,
    alpha: Value,
    beta: Value,
    cumulative: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_float_float_float_bool_to_float(
        x,
        alpha,
        beta,
        cumulative,
        value_format,
        "GAMMA.DIST",
        codcel_gamma_dot_dist,
    )
}

/// Excel-compatible `GAMMA.INV` function.
/// Returns the inverse of the gamma cumulative distribution.
/// - `probability`: probability associated with the gamma distribution (between 0 and 1).
/// - `alpha`: shape parameter (must be > 0).
/// - `beta`: scale parameter (must be > 0).
///
/// Returns the value `x` such that `GAMMA.DIST(x, alpha, beta, TRUE) = probability`.
pub fn gamma_dot_inv(
    probability: Value,
    alpha: Value,
    beta: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_float_multi_to_float(
        vec![probability, alpha, beta],
        value_format,
        "GAMMA.INV",
        codcel_gamma_dot_inv_vec,
    )
}

/// Excel-compatible `GAMMALN` function.
/// Returns the natural logarithm of the gamma function.
/// - `x`: value at which to evaluate (must be > 0).
///
/// Returns `ln(Γ(x))`.
pub fn gamma_ln(
    x: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_float_multi_to_float(vec![x], value_format, "GAMMALN", codcel_gamma_ln_vec)
}

/// Excel-compatible `GAMMALN.PRECISE` function.
/// Returns the natural logarithm of the gamma function with higher precision.
/// - `x`: value at which to evaluate (must be > 0).
///
/// Returns `ln(Γ(x))` with improved numerical precision compared to `GAMMALN`.
pub fn gamma_ln_precise(
    x: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_float_multi_to_float(
        vec![x],
        value_format,
        "GAMMALN.PRECISE",
        codcel_gamma_ln_precise_vec,
    )
}

/// Excel-compatible `HYPGEOM.DIST` function.
/// Evaluates the hypergeometric distribution.
/// - `x`: number of successes in the sample (must be >= 0).
/// - `n`: size of the sample (must be >= 0).
/// - `m`: number of successes in the population (must be >= 0).
/// - `k`: population size (must be >= 0).
/// - `cumulative`: `true` for cumulative probability, `false` for probability mass.
///
/// Returns an error if parameters are out of valid ranges or inconsistent.
pub fn hypgeom_dot_dist(
    x: Value,
    n: Value,
    m: Value,
    k: Value,
    cumulative: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_float_float_float_float_bool_to_float(
        x,
        n,
        m,
        k,
        cumulative,
        value_format,
        "HYPGEOM.DIST",
        codcel_hypgeom_dot_dist,
    )
}

/// Excel-compatible `LOGNORM.DIST` function.
/// Evaluates the lognormal distribution.
/// - `x`: value at which to evaluate the distribution (must be > 0).
/// - `mean`: mean of `ln(x)`.
/// - `std_dev`: standard deviation of `ln(x)` (must be > 0).
/// - `cumulative`: `true` for cumulative distribution function, `false` for probability density function.
///
/// Returns an error if `x` <= 0 or `std_dev` <= 0.
pub fn log_norm_dot_dist(
    x: Value,
    mean: Value,
    std_dev: Value,
    cumulative: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_float_float_float_bool_to_float(
        x,
        mean,
        std_dev,
        cumulative,
        value_format,
        "LOGNORM.DIST",
        codcel_log_norm_dot_dist,
    )
}

/// Excel-compatible `LOGNORM.INV` function.
/// Returns the inverse of the lognormal cumulative distribution.
/// - `p`: probability associated with the lognormal distribution (between 0 and 1).
/// - `mean`: mean of `ln(x)`.
/// - `std_dev`: standard deviation of `ln(x)` (must be > 0).
///
/// Returns the value `x` such that `LOGNORM.DIST(x, mean, std_dev, TRUE) = p`.
pub fn log_norm_inv(
    p: Value,
    mean: Value,
    std_dev: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_float_multi_to_float(
        vec![p, mean, std_dev],
        value_format,
        "LOGNORMINV",
        codcel_log_norm_inv_vec,
    )
}

/// Excel-compatible `NEGBINOM.DIST` function.
/// Evaluates the negative binomial distribution.
/// - `failures`: number of failures before the last success (must be >= 0).
/// - `successes`: threshold number of successes (must be >= 1).
/// - `probability`: probability of success on each trial (between 0 and 1).
/// - `cumulative`: `true` for cumulative probability, `false` for probability mass.
///
/// Returns an error if parameters are out of valid ranges.
pub fn neg_binom_dot_dist(
    failures: Value,
    successes: Value,
    probability: Value,
    cumulative: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_int_int_float_bool_to_float(
        failures,
        successes,
        probability,
        cumulative,
        value_format,
        "NEGBINOM.DIST",
        codcel_neg_binom_dot_dist,
    )
}

/// Excel-compatible `NORM.DIST` function.
/// Evaluates the normal distribution.
/// - `x`: value at which to evaluate the distribution.
/// - `mean`: arithmetic mean of the distribution.
/// - `std_dev`: standard deviation of the distribution (must be > 0).
/// - `cumulative`: `true` for cumulative distribution function, `false` for probability density function.
///
/// Returns an error if `std_dev` <= 0.
pub fn norm_dot_dist(
    x: Value,
    mean: Value,
    std_dev: Value,
    cumulative: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_float_float_float_bool_to_float(
        x,
        mean,
        std_dev,
        cumulative,
        value_format,
        "NORM.DIST",
        codcel_norm_dot_dist,
    )
}

/// Excel-compatible `NORM.INV` function.
/// Returns the inverse of the normal cumulative distribution.
/// - `probability`: probability associated with the normal distribution (between 0 and 1).
/// - `mean`: arithmetic mean of the distribution.
/// - `std_dev`: standard deviation of the distribution (must be > 0).
///
/// Returns the value `x` such that `NORM.DIST(x, mean, std_dev, TRUE) = probability`.
pub fn norm_dot_inv(
    probability: Value,
    mean: Value,
    std_dev: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_float_multi_to_float(
        vec![probability, mean, std_dev],
        value_format,
        "NORM.INV",
        codcel_norm_dot_inv_vec,
    )
}

/// Excel-compatible `NORM.S.DIST` function.
/// Evaluates the standard normal distribution (mean = 0, standard deviation = 1).
/// - `z`: value at which to evaluate the distribution.
/// - `cumulative`: `true` for cumulative distribution function, `false` for probability density function.
///
/// Returns the standard normal distribution value at `z`.
pub fn norm_dot_s_dot_dist(
    z: Value,
    cumulative: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_float_bool_to_float(
        z,
        cumulative,
        value_format,
        "NORM.S.DIST",
        codcel_norm_dot_s_dot_dist,
    )
}

/// Excel-compatible `NORM.S.INV` function.
/// Returns the inverse of the standard normal cumulative distribution.
/// - `probability`: probability corresponding to the normal distribution (between 0 and 1).
///
/// Returns the value `z` such that `NORM.S.DIST(z, TRUE) = probability`.
pub fn norm_dot_s_dot_inv(
    probability: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_float_multi_to_float(
        vec![probability],
        value_format,
        "NORM.S.INV",
        codcel_norm_dot_s_dot_inv_vec,
    )
}

/// Excel-compatible `POISSON`/`POISSON.DIST` function.
/// Evaluates the Poisson distribution.
/// - `x`: number of events (must be non-negative).
/// - `mean`: expected number of events (must be non-negative).
/// - `cumulative`: `true` for cumulative probability `P(X <= x)`, `false` for probability mass `P(X = x)`.
///
/// Returns an error on negative counts or negative mean.
pub fn poisson_dist(
    x: Value,
    mean: Value,
    cumulative: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_int_float_bool_to_float(
        x,
        mean,
        cumulative,
        value_format,
        "POISSON.DIST",
        codcel_poisson_dist,
    )
}

/// Excel-compatible `WEIBULL.DIST` function.
/// Evaluates the Weibull distribution.
/// - `x`: value at which to evaluate the distribution (must be >= 0).
/// - `alpha`: shape parameter (must be > 0).
/// - `beta`: scale parameter (must be > 0).
/// - `cumulative`: `true` for cumulative distribution function, `false` for probability density function.
///
/// Returns an error if `x` < 0, `alpha` <= 0, or `beta` <= 0.
pub fn weibull_dist(
    x: Value,
    alpha: Value,
    beta: Value,
    cumulative: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_float_float_float_bool_to_float(
        x,
        alpha,
        beta,
        cumulative,
        value_format,
        "WEIBULL.DIST",
        codcel_weibull_dist,
    )
}

// Correlation & Regression (14 functions)

/// Excel-compatible `CORREL` function.
/// Returns the correlation coefficient between two data sets.
/// - `x`: first data set (array of numeric values).
/// - `y`: second data set (array of numeric values, must have same length as `x`).
///
/// Returns a value between -1 and 1 indicating the linear correlation.
///
/// Returns an error if arrays have different lengths or are empty.
pub fn correl(
    x: Value,
    y: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let (x, y) = collect_number_pairs(
        &x,
        &y,
        &ArgPolicy::new("CORREL", strict_type_conversion),
        value_format,
    )?;
    Ok(Value::F64(codcel_correl(x, y)?))
}

/// Excel-compatible `COVARIANCE.P` function.
/// Returns the population covariance of two data sets.
/// - `x`: first data set (array of numeric values).
/// - `y`: second data set (array of numeric values, must have same length as `x`).
///
/// Returns the average of the products of deviations for each data point pair.
///
/// Returns an error if arrays have different lengths or are empty.
pub fn covariance_p(
    x: Value,
    y: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let (x, y) = collect_number_pairs(
        &x,
        &y,
        &ArgPolicy::new("COVARIANCE.P", strict_type_conversion),
        value_format,
    )?;
    Ok(Value::F64(codcel_covariance_p(x, y)?))
}

/// Excel-compatible `COVARIANCE.S` function.
/// Returns the sample covariance of two data sets.
/// - `x`: first data set (array of numeric values).
/// - `y`: second data set (array of numeric values, must have same length as `x`).
///
/// Returns the sample covariance (divides by n-1 instead of n).
///
/// Returns an error if arrays have different lengths or fewer than 2 data points.
pub fn covariance_s(
    x: Value,
    y: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let (x, y) = collect_number_pairs(
        &x,
        &y,
        &ArgPolicy::new("COVARIANCE.S", strict_type_conversion),
        value_format,
    )?;
    Ok(Value::F64(codcel_covariance_s(x, y)?))
}

/// Excel-compatible `FORECAST` function.
/// Calculates a predicted value using linear regression.
/// - `x`: the data point for which you want to predict a value.
/// - `known_ys`: dependent data set (array of known y-values).
/// - `known_xs`: independent data set (array of known x-values, must have same length as `known_ys`).
///
/// Returns the predicted y-value for the given x using the line of best fit.
///
/// Returns an error if arrays have different lengths or are empty.
pub fn forecast(
    x: Value,
    known_ys: Value,
    known_xs: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if is_several(&x) {
        return map_args([x], |[x]| {
            forecast(
                x,
                known_ys.clone(),
                known_xs.clone(),
                strict_type_conversion,
                value_format,
            )
        });
    }
    let (known_ys, known_xs) = collect_number_pairs(
        &known_ys,
        &known_xs,
        &ArgPolicy::new("FORECAST", strict_type_conversion).numbered_from(2),
        value_format,
    )?;
    let x = x.f64(value_format)?;
    Ok(Value::F64(codcel_forecast(x, known_ys, known_xs)?))
}

/// Excel-compatible `FORECAST.LINEAR` function.
/// Calculates a predicted value using linear regression.
/// - `x`: the data point for which you want to predict a value.
/// - `known_ys`: dependent data set (array of known y-values).
/// - `known_xs`: independent data set (array of known x-values, must have same length as `known_ys`).
///
/// Returns the predicted y-value for the given x using the line of best fit.
///
/// This is functionally identical to `FORECAST`.
pub fn forecast_linear(
    x: Value,
    known_ys: Value,
    known_xs: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if is_several(&x) {
        return map_args([x], |[x]| {
            forecast_linear(
                x,
                known_ys.clone(),
                known_xs.clone(),
                strict_type_conversion,
                value_format,
            )
        });
    }
    // FORECAST.LINEAR is the newer version of FORECAST, it is exactly the same
    let x = x.f64(value_format)?;
    let (known_ys, known_xs) = collect_number_pairs(
        &known_ys,
        &known_xs,
        &ArgPolicy::new("FORECAST.LINEAR", strict_type_conversion).numbered_from(2),
        value_format,
    )?;
    Ok(Value::F64(codcel_forecast(x, known_ys, known_xs)?))
}

/// Excel-compatible `FORECAST.ETS` function.
/// Predicts a future value using Exponential Triple Smoothing (Holt-Winters).
/// - `target_date`: numeric value for which to predict.
/// - `values`: historical data array.
/// - `timeline`: time periods array matching values.
/// - `seasonality`: 0=none, 1=auto (default), positive int=manual period.
/// - `data_completion`: 0=missing as zero, 1=interpolate (default).
/// - `aggregation`: 1=AVERAGE (default), 2=COUNT, 3=COUNTA, 4=MAX, 5=MEDIAN, 6=MIN, 7=SUM.
#[allow(clippy::too_many_arguments)]
pub fn forecast_ets(
    target_date: Value,
    values: Value,
    timeline: Value,
    seasonality: Value,
    data_completion: Value,
    aggregation: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let (values, timeline) = ets_points(
        &values,
        &timeline,
        &ArgPolicy::new("FORECAST.ETS", strict_type_conversion).numbered_from(2),
        value_format,
    )?;
    let target_date = target_date.f64(value_format)?;
    let seasonality = seasonality.option_i32(value_format)?;
    let data_completion = data_completion.option_i32(value_format)?;
    let aggregation = aggregation.option_i32(value_format)?;
    Ok(Value::F64(codcel_forecast_ets(
        target_date,
        values,
        timeline,
        seasonality,
        data_completion,
        aggregation,
        value_format.date_semantics(),
    )?))
}

/// FORECAST.ETS's points, as Excel reads them: a point whose timeline cell holds no number is
/// left out, and a value cell without a number (text, a logical value, a blank) is a missing
/// value (NaN here), which data completion fills in. FORECAST.ETS(6, {1,"x",TRUE,,3},
/// {1,2,3,4,5}) is 3.5 and FORECAST.ETS(6, {2,4,6,8,10}, {1,"x",TRUE,,3}) is 22 in Excel.
fn ets_points(
    values: &Value,
    timeline: &Value,
    policy: &ArgPolicy,
    value_format: &ValueFormat,
) -> Result<(Vec<f64>, Vec<f64>), Box<dyn Error + Send + Sync>> {
    Ok(collect_cell_pairs(values, timeline, policy, value_format)?
        .into_iter()
        .filter_map(|(value, date)| date.map(|date| (value.unwrap_or(f64::NAN), date)))
        .unzip())
}

/// Excel-compatible `FORECAST.ETS.CONFINT` function.
/// Returns the half-width of the confidence interval for an ETS forecast.
/// - `target_date`: numeric value for which to predict.
/// - `values`: historical data array.
/// - `timeline`: time periods array matching values.
/// - `confidence_level`: confidence level (0-1 exclusive, default 0.95).
/// - `seasonality`: 0=none, 1=auto (default), positive int=manual period.
/// - `data_completion`: 0=missing as zero, 1=interpolate (default).
/// - `aggregation`: 1=AVERAGE (default), 2=COUNT, 3=COUNTA, 4=MAX, 5=MEDIAN, 6=MIN, 7=SUM.
#[allow(clippy::too_many_arguments)]
pub fn forecast_ets_confint(
    target_date: Value,
    values: Value,
    timeline: Value,
    confidence_level: Value,
    seasonality: Value,
    data_completion: Value,
    aggregation: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let (values, timeline) = ets_points(
        &values,
        &timeline,
        &ArgPolicy::new("FORECAST.ETS.CONFINT", strict_type_conversion).numbered_from(2),
        value_format,
    )?;
    let target_date = target_date.f64(value_format)?;
    let confidence_level = confidence_level.option_f64(value_format)?;
    let seasonality = seasonality.option_i32(value_format)?;
    let data_completion = data_completion.option_i32(value_format)?;
    let aggregation = aggregation.option_i32(value_format)?;
    Ok(Value::F64(codcel_forecast_ets_confint(
        target_date,
        values,
        timeline,
        confidence_level,
        seasonality,
        data_completion,
        aggregation,
        value_format.date_semantics(),
    )?))
}

/// Excel-compatible `FORECAST.ETS.SEASONALITY` function.
/// Returns the detected seasonal period length for the given time series.
/// - `values`: historical data array.
/// - `timeline`: time periods array matching values.
/// - `data_completion`: 0=missing as zero, 1=interpolate (default).
/// - `aggregation`: 1=AVERAGE (default), 2=COUNT, 3=COUNTA, 4=MAX, 5=MEDIAN, 6=MIN, 7=SUM.
pub fn forecast_ets_seasonality(
    values: Value,
    timeline: Value,
    data_completion: Value,
    aggregation: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let (values, timeline) = ets_points(
        &values,
        &timeline,
        &ArgPolicy::new("FORECAST.ETS.SEASONALITY", strict_type_conversion),
        value_format,
    )?;
    let data_completion = data_completion.option_i32(value_format)?;
    let aggregation = aggregation.option_i32(value_format)?;
    Ok(Value::I32(codcel_forecast_ets_seasonality(
        values,
        timeline,
        data_completion,
        aggregation,
        value_format.date_semantics(),
    )?))
}

/// Excel-compatible `FORECAST.ETS.STAT` function.
/// Returns a statistical value for the ETS model.
/// - `values`: historical data array.
/// - `timeline`: time periods array matching values.
/// - `stat_type`: 1=Alpha, 2=Beta, 3=Gamma, 4=MASE, 5=SMAPE, 6=MAE, 7=RMSE, 8=Step.
/// - `seasonality`: 0=none, 1=auto (default), positive int=manual period.
/// - `data_completion`: 0=missing as zero, 1=interpolate (default).
/// - `aggregation`: 1=AVERAGE (default), 2=COUNT, 3=COUNTA, 4=MAX, 5=MEDIAN, 6=MIN, 7=SUM.
#[allow(clippy::too_many_arguments)]
pub fn forecast_ets_stat(
    values: Value,
    timeline: Value,
    stat_type: Value,
    seasonality: Value,
    data_completion: Value,
    aggregation: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let (values, timeline) = ets_points(
        &values,
        &timeline,
        &ArgPolicy::new("FORECAST.ETS.STAT", strict_type_conversion),
        value_format,
    )?;
    let stat_type = stat_type.i32(value_format)?;
    let seasonality = seasonality.option_i32(value_format)?;
    let data_completion = data_completion.option_i32(value_format)?;
    let aggregation = aggregation.option_i32(value_format)?;
    Ok(Value::F64(codcel_forecast_ets_stat(
        values,
        timeline,
        stat_type,
        seasonality,
        data_completion,
        aggregation,
        value_format.date_semantics(),
    )?))
}

/// Excel-compatible `GROWTH` function.
/// Calculates predicted exponential growth using existing data.
/// - `known_y`: dependent data set (array of known y-values, must be positive).
/// - `known_x`: optional independent data set (defaults to {1, 2, 3, ...}).
/// - `new_x`: optional new x-values for which to predict y-values.
/// - `const_b`: optional; if `false`, forces the curve through the origin (b = 1).
///
/// Returns an array of predicted y-values based on exponential regression `y = b * m^x`.
pub fn growth(
    known_y: Value,
    known_x: Value,
    new_x: Value,
    const_b: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let const_b = const_b.option_bool(value_format)?.unwrap_or(true);
    let line = |ys, xs, new_xs| codcel_growth_of_several(ys, xs, new_xs, const_b);
    values_on_a_line("GROWTH", known_y, known_x, new_x, value_format, line)
}

/// TREND and GROWTH: the values that `line` gives at `new_x`, from the known y-values and the
/// known and new x-values with one observation per row.
///
/// Excel reads the variables as it does for LINEST. x-values with as many cells as the y-values are
/// one variable, and the result has the shape of `new_x`. Otherwise each column of `known_x` and
/// `new_x` is a variable when the y-values are a column, and each row when they are a row, and the
/// result has one value per observation in the same direction.
fn values_on_a_line(
    name: &str,
    known_y: Value,
    known_x: Value,
    new_x: Value,
    value_format: &ValueFormat,
    line: impl Fn(
        Vec<f64>,
        Vec<Vec<f64>>,
        Vec<Vec<f64>>,
    ) -> Result<Vec<f64>, Box<dyn Error + Send + Sync>>,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    numbers_only(&known_y)?;
    for optional in [&known_x, &new_x] {
        if !optional.is_none() {
            numbers_only(optional)?;
        }
    }
    let y_shape = size_of(&known_y);
    let shape = size_of(&new_x).or(size_of(&known_x)).or(y_shape);
    let ys_is_a_list = matches!(known_y, Value::VecValue(_) | Value::OptionVecValue(_));
    let known_y = known_y.to_flatterned_vec_f64(value_format)?;
    if known_y.is_empty() {
        return Err(format!("{name}: known_y cannot be empty.").into());
    }
    let count = known_y.len();
    let known_x = known_x.option_area_of_f64(value_format)?;
    let new_x = new_x.option_area_of_f64(value_format)?;

    let several = known_x
        .as_ref()
        .is_some_and(|rows| rows.iter().map(Vec::len).sum::<usize>() != count);
    if !several {
        let one_each = |rows: Vec<Vec<f64>>| -> Vec<Vec<f64>> {
            rows.into_iter().flatten().map(|x| vec![x]).collect()
        };
        let known_x = match known_x {
            Some(rows) => one_each(rows),
            None => (1..=count).map(|i| vec![i as f64]).collect(),
        };
        let new_x = new_x.map_or_else(|| known_x.clone(), one_each);
        return Ok(shaped_as(line(known_y, known_x, new_x)?, shape));
    }

    let known_x = known_x.unwrap_or_default();
    let wrong_size = || -> Box<dyn Error + Send + Sync> {
        format!("#REF! {name}: known_x must have one value of each variable for each known_y.")
            .into()
    };
    let y_is_a_row = y_shape.is_some_and(|(rows, columns)| rows == 1 && columns > 1);
    let y_is_a_column = y_shape.is_some_and(|(_, columns)| columns == 1) || ys_is_a_list;
    let by_columns = y_is_a_column && known_x.len() == count;
    if !by_columns && !(y_is_a_row && known_x.iter().all(|row| row.len() == count)) {
        return Err(wrong_size());
    }
    let turned = |rows: Vec<Vec<f64>>| -> Vec<Vec<f64>> {
        if by_columns {
            return rows;
        }
        (0..rows.first().map_or(0, Vec::len))
            .map(|i| rows.iter().map(|row| row[i]).collect())
            .collect()
    };
    let known_x = turned(known_x);
    let new_x = new_x.map_or_else(|| known_x.clone(), turned);
    let observations = new_x.len();
    let shape = if by_columns {
        (observations, 1)
    } else {
        (1, observations)
    };
    Ok(shaped_as(line(known_y, known_x, new_x)?, Some(shape)))
}

/// Excel-compatible `INTERCEPT` function.
/// Returns the y-intercept of the linear regression line.
/// - `known_ys`: dependent data set (array of known y-values).
/// - `known_xs`: independent data set (array of known x-values, must have same length as `known_ys`).
///
/// Returns the point where the regression line crosses the y-axis.
///
/// Returns an error if arrays have different lengths or are empty.
pub fn intercept(
    known_ys: Value,
    known_xs: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let (known_ys, known_xs) = collect_number_pairs(
        &known_ys,
        &known_xs,
        &ArgPolicy::new("INTERCEPT", strict_type_conversion),
        value_format,
    )?;
    Ok(Value::F64(codcel_intercept(known_ys, known_xs)?))
}

/// The y-values and the x-values of a regression, as [`regression_inputs`] returns them: the
/// x-values with one observation per row, or None when the call left them out.
type RegressionInputs = (Vec<f64>, Option<Vec<Vec<f64>>>);

/// The y-values and x-values of a LINEST or LOGEST call, the x-values with one observation per
/// row and one independent variable per column, as `codcel_linest` takes them.
///
/// Excel reads the variables from the shape of `known_ys`: when it is a single row, each row of
/// `known_xs` is a variable (so `known_xs` is turned round here); otherwise each column is one.
fn regression_inputs(
    known_ys: Value,
    known_xs: Value,
    value_format: &ValueFormat,
) -> Result<RegressionInputs, Box<dyn Error + Send + Sync>> {
    numbers_only(&known_ys)?;
    if !known_xs.is_none() {
        numbers_only(&known_xs)?;
    }
    let ys_is_a_row =
        matches!(&known_ys, Value::AreaValue(rows) if rows.len() == 1 && rows[0].len() > 1);
    let known_ys = known_ys.to_flatterned_vec_f64(value_format)?;

    let Some(known_xs) = known_xs.into_option_area_of_value()? else {
        return Ok((known_ys, None));
    };
    let mut xs: Vec<Vec<f64>> = known_xs
        .iter()
        .map(|row| row.iter().map(|cell| cell.f64(value_format)).collect())
        .collect::<Result<_, _>>()?;

    // Variables in rows: turn them into columns, when every row has one value per observation
    if ys_is_a_row && !xs.is_empty() && xs.iter().all(|row| row.len() == known_ys.len()) {
        xs = (0..known_ys.len())
            .map(|i| xs.iter().map(|row| row[i]).collect())
            .collect();
    }

    Ok((known_ys, Some(xs)))
}

/// The array of LINEST or LOGEST. An infinite F statistic is `#NUM!`, as in Excel.
fn regression_result(rows: Vec<Vec<f64>>) -> Value {
    let cell = |value: f64| match value.is_infinite() {
        true => Value::Error(ExcelError::Num),
        false => Value::F64(value),
    };
    Value::AreaValue(
        rows.into_iter()
            .map(|row| row.into_iter().map(cell).collect())
            .collect(),
    )
}

/// Excel-compatible `LINEST` function.
/// Returns statistics describing a linear trend fitting the data using least squares.
/// - `known_ys`: dependent data set (array of known y-values).
/// - `known_xs`: optional independent data set (defaults to {1, 2, 3, ...}).
/// - `constant`: optional; if `false`, forces the line through the origin.
/// - `stats`: optional; if `true`, returns additional regression statistics.
///
/// Returns slope and intercept, or an extended array with additional statistics if `stats` is `true`.
pub fn linest(
    known_ys: Value,
    known_xs: Value,
    constant: Value,
    stats: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let (known_ys, known_xs) = regression_inputs(known_ys, known_xs, value_format)?;
    let constant = constant.option_bool(value_format)?;
    let stats = stats.option_bool(value_format)?;

    let result = codcel_linest(known_ys, known_xs, constant, stats)?;

    Ok(regression_result(result))
}

/// Excel-compatible `LOGEST` function.
/// Returns statistics describing an exponential curve fitting the data.
/// - `known_ys`: dependent data set (array of known y-values, must be positive).
/// - `known_xs`: optional independent data set (defaults to {1, 2, 3, ...}).
/// - `constant`: optional; if `false`, forces the curve so that b = 1.
/// - `stats`: optional; if `true`, returns additional regression statistics.
///
/// Returns parameters for the curve `y = b * m^x`, or extended statistics if `stats` is `true`.
pub fn logest(
    known_ys: Value,
    known_xs: Value,
    constant: Value,
    stats: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let (known_ys, known_xs) = regression_inputs(known_ys, known_xs, value_format)?;
    let constant = constant.option_bool(value_format)?;
    let stats = stats.option_bool(value_format)?;

    let result = codcel_logest(known_ys, known_xs, constant, stats)?;

    Ok(regression_result(result))
}

/// Excel-compatible `PEARSON` function.
/// Returns the Pearson product-moment correlation coefficient.
/// - `array1`: first data set (array of numeric values).
/// - `array2`: second data set (array of numeric values, must have same length as `array1`).
///
/// Returns a value between -1 and 1 indicating the linear correlation.
///
/// This is functionally equivalent to `CORREL`.
pub fn pearson(
    array1: Value,
    array2: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let (array1, array2) = collect_number_pairs(
        &array1,
        &array2,
        &ArgPolicy::new("PEARSON", strict_type_conversion),
        value_format,
    )?;
    Ok(Value::F64(codcel_pearson(array1, array2)?))
}

/// Excel-compatible `RSQ` function.
/// Returns the square of the Pearson product-moment correlation coefficient (R²).
/// - `known_ys`: dependent data set (array of known y-values).
/// - `known_xs`: independent data set (array of known x-values, must have same length as `known_ys`).
///
/// Returns a value between 0 and 1 representing the proportion of variance explained by the linear model.
///
/// Returns an error if arrays have different lengths or are empty.
pub fn rsq(
    known_ys: Value,
    known_xs: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let (known_ys, known_xs) = collect_number_pairs(
        &known_ys,
        &known_xs,
        &ArgPolicy::new("RSQ", strict_type_conversion),
        value_format,
    )?;
    Ok(Value::F64(codcel_rsq(known_ys, known_xs)?))
}

/// Excel-compatible `SLOPE` function.
/// Returns the slope of the linear regression line.
/// - `known_ys`: dependent data set (array of known y-values).
/// - `known_xs`: independent data set (array of known x-values, must have same length as `known_ys`).
///
/// Returns the slope (m) of the line `y = mx + b` that best fits the data.
///
/// Returns an error if arrays have different lengths or are empty.
pub fn slope(
    known_ys: Value,
    known_xs: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let (known_ys, known_xs) = collect_number_pairs(
        &known_ys,
        &known_xs,
        &ArgPolicy::new("SLOPE", strict_type_conversion),
        value_format,
    )?;
    Ok(Value::F64(codcel_slope(known_ys, known_xs)?))
}

/// Excel-compatible `STEYX` function.
/// Returns the standard error of the predicted y-value for each x in a linear regression.
/// - `known_ys`: dependent data set (array of known y-values).
/// - `known_xs`: independent data set (array of known x-values, must have same length as `known_ys`).
///
/// Returns the standard error of the estimate, measuring the accuracy of predictions.
///
/// Returns an error if arrays have different lengths or have fewer than 3 data points.
pub fn steyx(
    known_ys: Value,
    known_xs: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let (known_ys, known_xs) = collect_number_pairs(
        &known_ys,
        &known_xs,
        &ArgPolicy::new("STEYX", strict_type_conversion),
        value_format,
    )?;
    Ok(Value::F64(codcel_steyx(known_ys, known_xs)?))
}

/// Excel-compatible `TREND` function.
/// Returns values along a linear trend using least squares regression.
/// - `known_y`: dependent data set (array of known y-values).
/// - `known_x`: optional independent data set (defaults to {1, 2, 3, ...}).
/// - `new_x`: optional new x-values for which to calculate trend values.
/// - `const_flag`: optional; if `false`, forces the line through the origin.
///
/// Returns an array of predicted y-values based on linear regression `y = mx + b`.
pub fn trend(
    known_y: Value,
    known_x: Value,
    new_x: Value,
    const_flag: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let const_flag = const_flag.option_bool(value_format)?.unwrap_or(true);
    let line = |ys, xs, new_xs| codcel_trend_of_several(ys, xs, new_xs, const_flag);
    values_on_a_line("TREND", known_y, known_x, new_x, value_format, line)
}

// Descriptive Statistics & Analysis (42 functions)

/// Excel-compatible `AVERAGE` function.
/// Returns the arithmetic mean of the provided values.
/// - `values`: one or more numeric values, arrays, or ranges.
///
/// Text, logical values and blanks in references are skipped, as Excel skips them; with
/// `strict_type_conversion`, text in a reference is `#VALUE!` instead. Error values are the
/// result, and no numbers at all is `#DIV/0!`.
pub fn average(
    values: Vec<Value>,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    // Accumulate with compensation so the mean is not skewed by rounding drift
    // over long ranges.
    let mut sum = CompensatedSum::new();
    let mut count: usize = 0;
    for_each_number(
        &values,
        &ArgPolicy::new("AVERAGE", strict_type_conversion),
        value_format,
        |n| {
            sum.add(n);
            count += 1;
        },
    )?;
    if count == 0 {
        // Excel: AVERAGE of no numbers is #DIV/0!.
        return Err(err_to_box(ExcelError::Div0));
    }
    Ok(Value::F64(sum.total() / count as f64))
}

/// Excel-compatible `AVERAGEA` function.
/// Returns the arithmetic mean of the provided values, including text and logical values.
/// - `values`: one or more values, arrays, or ranges.
///
/// Text values are counted as 0, `TRUE` as 1, `FALSE` as 0.
///
/// Returns 0 if no values are provided.
pub fn average_a(
    values: Vec<Value>,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let numbers = collect_numbers_a(&values, "AVERAGEA", value_format)?;
    if numbers.is_empty() {
        // Excel: AVERAGEA of no values is #DIV/0!.
        return Err(err_to_box(ExcelError::Div0));
    }
    Ok(Value::F64(
        numbers.iter().compensated_sum() / numbers.len() as f64,
    ))
}

/// Excel-compatible `MAXA` function.
/// Returns the largest value in a set of values, including text and logical values.
/// - `values`: one or more values, arrays, or ranges.
///
/// Text values are counted as 0, `TRUE` as 1, `FALSE` as 0.
///
/// Returns 0 if no values are provided.
pub fn maxa(
    values: Vec<Value>,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let numbers = collect_numbers_a(&values, "MAXA", value_format)?;
    // Excel gives 0 when there are no values.
    Ok(Value::F64(
        numbers.into_iter().reduce(f64::max).unwrap_or(0.0),
    ))
}

/// Excel-compatible `MINA` function.
///
/// Returns the smallest value in a set of values, including text and logical values.
///
/// Text values are counted as 0, `TRUE` as 1, `FALSE` as 0.
///
/// Returns 0 if no values are provided.
pub fn mina(
    values: Vec<Value>,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let numbers = collect_numbers_a(&values, "MINA", value_format)?;
    // Excel gives 0 when there are no values.
    Ok(Value::F64(
        numbers.into_iter().reduce(f64::min).unwrap_or(0.0),
    ))
}

/// Excel-compatible `AVEDEV` function.
/// Returns the average of the absolute deviations from the mean.
/// - `values`: one or more numeric values, arrays, or ranges.
///
/// Returns the average absolute deviation, a measure of variability.
///
/// Returns an error if no numeric values are provided or if strict mode encounters non-numeric data.
pub fn ave_dev(
    values: Vec<Value>,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let numbers = collect_numbers(
        &values,
        &ArgPolicy::new("AVEDEV", strict_type_conversion),
        value_format,
    )?;
    if numbers.is_empty() {
        // Excel: AVEDEV of no numbers is #NUM!.
        return Err(err_to_box(ExcelError::Num));
    }
    // One compensated accumulator per pass, so no correction is lost between values.
    let mean = numbers.iter().compensated_sum() / numbers.len() as f64;
    let deviation_sum = numbers.iter().map(|n| (n - mean).abs()).compensated_sum();
    Ok(Value::F64(deviation_sum / numbers.len() as f64))
}

/// Excel-compatible `CONFIDENCE.NORM` function.
/// Returns the confidence interval for a population mean using a normal distribution.
/// - `alpha`: significance level (between 0 and 1, e.g., 0.05 for 95% confidence).
/// - `standard_dev`: population standard deviation (must be > 0).
/// - `size`: sample size (must be >= 1).
///
/// Returns the margin of error for the confidence interval.
pub fn confidence_norm(
    alpha: Value,
    standard_dev: Value,
    size: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_float_float_int_to_float(
        alpha,
        standard_dev,
        size,
        value_format,
        "CONFIDENCE.NORM",
        codcel_confidence_norm,
    )
}

/// Excel-compatible `CONFIDENCE.T` function.
/// Returns the confidence interval for a population mean using a Student's t-distribution.
/// - `alpha`: significance level (between 0 and 1, e.g., 0.05 for 95% confidence).
/// - `standard_dev`: sample standard deviation (must be > 0).
/// - `size`: sample size (must be >= 2).
///
/// Returns the margin of error for the confidence interval.
pub fn confidence_t(
    alpha: Value,
    standard_dev: Value,
    size: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_float_float_int_to_float(
        alpha,
        standard_dev,
        size,
        value_format,
        "CONFIDENCE.T",
        codcel_confidence_t,
    )
}

/// Excel-compatible `CHISQ.TEST` function.
/// Returns the chi-squared test for independence.
/// - `actual_range`: observed data (2D array of frequencies).
/// - `expected_range`: expected data (2D array of expected frequencies, same dimensions).
///
/// Returns the p-value from the chi-squared distribution.
///
/// Returns an error if ranges have different dimensions or contain invalid values.
pub fn chisq_test(
    actual_range: Value,
    expected_range: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    // The positions where both ranges hold a number; the others are skipped.
    let (observed, expected) = collect_number_pairs(
        &actual_range,
        &expected_range,
        &ArgPolicy::new("CHISQ.TEST", strict_type_conversion),
        value_format,
    )?;
    let actual_area = actual_range.into_area_of_value()?;

    // Use original range dimensions for degrees of freedom
    let num_rows = actual_area.len();
    let num_cols = if num_rows > 0 {
        actual_area[0].len()
    } else {
        0
    };

    // Compute chi-squared statistic
    let mut chi_squared_statistic = CompensatedSum::new();
    for (obs_val, exp_val) in observed.into_iter().zip(expected) {
        if exp_val <= 0.0 {
            // A zero expected value divides by zero; a negative one gives Excel #NUM!.
            let kind = if exp_val == 0.0 { "#DIV/0!" } else { "#NUM!" };
            return Err(
                format!("{kind} CHISQ.TEST: Expected values must be greater than 0.").into(),
            );
        }
        chi_squared_statistic.add((obs_val - exp_val).powi(2) / exp_val);
    }

    // Degrees of freedom based on original range dimensions
    let degrees_of_freedom = if num_rows > 1 && num_cols > 1 {
        (num_rows - 1) * (num_cols - 1)
    } else if num_rows == 1 && num_cols > 1 {
        num_cols - 1
    } else if num_rows > 1 && num_cols == 1 {
        num_rows - 1
    } else {
        return Err("CHISQ.TEST: Degrees of freedom must be positive.".into());
    };

    use statrs::distribution::ContinuousCDF;
    match statrs::distribution::ChiSquared::new(degrees_of_freedom as f64) {
        Ok(dist) => Ok(Value::F64(1.0 - dist.cdf(chi_squared_statistic.total()))),
        Err(_) => Err("#NUM! CHISQ.TEST: Error creating chi-squared distribution.".into()),
    }
}

/// Excel-compatible `F.TEST` function.
/// Returns the result of an F-test comparing variances of two data sets.
/// - `array1`: first data set (array of numeric values).
/// - `array2`: second data set (array of numeric values).
///
/// Returns the two-tailed probability that the variances are not significantly different.
///
/// Returns an error if either array has fewer than 2 data points.
pub fn f_dot_test(
    array1: Value,
    array2: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let policy = ArgPolicy::new("F.TEST", strict_type_conversion);
    let array1 = collect_numbers_in_ref(&array1, &policy, value_format)?;
    let array2 = collect_numbers_in_ref(&array2, &policy.numbered_from(2), value_format)?;

    Ok(Value::F64(codcel_f_dot_test(array1, array2)?))
}

/// Excel-compatible `FISHER` function.
/// Returns the Fisher transformation of a value.
/// - `x`: value for which to compute the transformation (must be between -1 and 1 exclusive).
///
/// Returns `0.5 * ln((1 + x) / (1 - x))`, useful for hypothesis testing on correlation coefficients.
///
/// Returns an error if `x` <= -1 or `x` >= 1.
pub fn fisher(x: Value, value_format: &ValueFormat) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_float_multi_to_float(vec![x], value_format, "FISHER", codcel_fischer_vec)
}

/// Excel-compatible `FISHERINV` function.
/// Returns the inverse of the Fisher transformation.
/// - `y`: value for which to compute the inverse transformation.
///
/// Returns `(e^(2*y) - 1) / (e^(2*y) + 1)`, the inverse of `FISHER`.
pub fn fisher_inv(
    y: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_float_multi_to_float(vec![y], value_format, "FISHERINV", codcel_fischer_inv_vec)
}

/// Cells one under the other. A list (`VecValue`) is read as one row by functions such as `TAKE`.
fn column_of(cells: impl Iterator<Item = Value>) -> Value {
    Value::AreaValue(cells.map(|cell| vec![cell]).collect())
}

/// The rows and columns of an array. `None` for a single value and for an argument left out.
pub(crate) fn size_of(value: &Value) -> Option<(usize, usize)> {
    match value {
        Value::VecValue(cells) | Value::OptionVecValue(Some(cells)) => Some((1, cells.len())),
        Value::AreaValue(rows) | Value::OptionAreaValue(Some(rows)) => {
            Some((rows.len(), rows.first().map_or(0, Vec::len)))
        }
        _ => None,
    }
}

/// The results of `TREND` and `GROWTH` with the rows and columns of the x values they are for.
fn shaped_as(results: Vec<f64>, shape: Option<(usize, usize)>) -> Value {
    let columns = match shape {
        Some((rows, columns)) if rows * columns == results.len() => columns,
        _ => results.len(),
    };
    let cells: Vec<Value> = results.into_iter().map(Value::F64).collect();
    Value::AreaValue(
        cells
            .chunks(columns.max(1))
            .map(<[Value]>::to_vec)
            .collect(),
    )
}

/// Excel-compatible `FREQUENCY` function.
/// Calculates how often values occur within a range of values.
/// - `data_array`: array of values for which to count frequencies.
/// - `bins_array`: array of intervals (bin boundaries) for grouping values.
///
/// Returns a vertical array of frequencies, with one more element than `bins_array`.
pub fn frequency(
    data_array: Value,
    bins_array: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let policy = ArgPolicy::new("FREQUENCY", strict_type_conversion);
    let data_array = collect_numbers_in_ref(&data_array, &policy, value_format)?;
    let bins_array = collect_numbers_in_ref(&bins_array, &policy.numbered_from(2), value_format)?;

    let array = codcel_frequency(data_array, bins_array)?;

    Ok(column_of(array.into_iter().map(Value::I32)))
}

/// Excel-compatible `GAUSS` function.
/// Returns the probability that a standard normal random variable falls between 0 and z.
/// - `z`: value for which to compute the probability.
///
/// Returns `NORM.S.DIST(z, TRUE) - 0.5`, the area under the standard normal curve from 0 to z.
pub fn gauss(z: Value, value_format: &ValueFormat) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_float_multi_to_float(vec![z], value_format, "GAUSS", codcel_gauss_vec)
}

/// Excel-compatible `GEOMEAN` function.
/// Returns the geometric mean of positive numeric values.
/// - `values`: one or more positive numeric values, arrays, or ranges.
///
/// Returns the nth root of the product of n values.
///
/// Returns an error if any value is <= 0.
pub fn geo_mean(
    values: Vec<Value>,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let values = collect_numbers(
        &values,
        &ArgPolicy::new("GEOMEAN", strict_type_conversion),
        value_format,
    )?;
    Ok(Value::F64(codcel_geo_mean(values)?))
}

/// Excel-compatible `HARMEAN` function.
/// Returns the harmonic mean of positive numeric values.
/// - `values`: one or more positive numeric values, arrays, or ranges.
///
/// Returns the reciprocal of the arithmetic mean of the reciprocals.
///
/// Returns an error if any value is <= 0.
pub fn har_mean(
    values: Vec<Value>,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let values = collect_numbers(
        &values,
        &ArgPolicy::new("HARMEAN", strict_type_conversion),
        value_format,
    )?;
    Ok(Value::F64(codcel_har_mean(values)?))
}

/// Excel-compatible `KURT` function.
/// Returns the kurtosis of a data set.
/// - `values`: one or more numeric values, arrays, or ranges (requires at least 4 values).
///
/// Returns a measure of the "tailedness" of the distribution relative to a normal distribution.
///
/// Returns an error if fewer than 4 data points are provided or if standard deviation is zero.
pub fn kurt(
    values: Vec<Value>,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let values = collect_numbers(
        &values,
        &ArgPolicy::new("KURT", strict_type_conversion),
        value_format,
    )?;
    Ok(Value::F64(codcel_kurt(values)?))
}

/// Excel-compatible `LARGE` function.
/// Returns the k-th largest value in a data set.
/// - `array`: array of numeric values.
/// - `k`: position from the largest (1 returns the largest, 2 returns the second largest, etc.).
///
/// Returns an error if `k` is less than 1 or greater than the number of data points.
pub fn large(
    array: Value,
    k: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if is_several(&k) {
        return map_args([k], |[k]| {
            large(array.clone(), k, strict_type_conversion, value_format)
        });
    }
    let array = collect_numbers_in_ref(
        &array,
        &ArgPolicy::new("LARGE", strict_type_conversion),
        value_format,
    )?;
    // Between two places it is the smaller value: =LARGE({1,2,3},1.2) is 2.
    let k = k.f64(value_format)?;
    let k = if k < 1.0 { 0 } else { k.ceil() as i32 };

    Ok(Value::F64(codcel_large(array, k)?))
}

/// Excel-compatible `MEDIAN` function.
/// Returns the median (middle value) of a data set.
/// - `values`: one or more numeric values, arrays, or ranges.
///
/// Returns the middle value when sorted; if even count, returns average of two middle values.
///
/// Returns an error if no numeric values are provided.
pub fn median(
    values: Vec<Value>,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let values = collect_numbers(
        &values,
        &ArgPolicy::new("MEDIAN", strict_type_conversion),
        value_format,
    )?;
    Ok(Value::F64(codcel_median(values)?))
}

/// Excel-compatible `MODE.SNGL` function.
/// Returns the most frequently occurring value in a data set.
/// - `values`: one or more numeric values, arrays, or ranges.
///
/// Returns the mode; if multiple modes exist, returns the first one encountered.
///
/// Returns an error if no value appears more than once.
pub fn mode_sngl(
    values: Vec<Value>,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let values = collect_numbers(
        &values,
        &ArgPolicy::new("MODE.SNGL", strict_type_conversion),
        value_format,
    )?;
    Ok(Value::F64(codcel_mode_sngl(values)?))
}

/// Excel-compatible `MODE.MULT` function.
/// Returns a vertical array of the most frequently occurring values in a data set.
/// - `values`: one or more numeric values, arrays, or ranges.
///
/// Returns all modes if multiple values have the same highest frequency.
///
/// Returns an error if no value appears more than once.
pub fn mode_mult(
    values: Vec<Value>,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let values = collect_numbers(
        &values,
        &ArgPolicy::new("MODE.MULT", strict_type_conversion),
        value_format,
    )?;
    Ok(column_of(
        codcel_mode_mult(values)?.into_iter().map(Value::F64),
    ))
}

/// Excel-compatible `PERCENTRANK.EXC` function.
/// Returns the rank of a value as a percentage, excluding 0 and 1.
/// - `array`: array of numeric values defining the data set.
/// - `x`: value for which to find the percentile rank.
/// - `significance`: optional number of significant digits (defaults to 3).
///
/// Returns a value strictly between 0 and 1.
pub fn percent_rank_exc(
    array: Value,
    x: Value,
    significance: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if is_several(&x) {
        return map_args([x], |[x]| {
            percent_rank_exc(
                array.clone(),
                x,
                significance.clone(),
                strict_type_conversion,
                value_format,
            )
        });
    }
    let array = collect_numbers_in_ref(
        &array,
        &ArgPolicy::new("PERCENTRANK.EXC", strict_type_conversion),
        value_format,
    )?;
    let x = x.f64(value_format)?;
    let significance = significance.option_i32(value_format)?;
    Ok(Value::F64(codcel_percent_rank_exc(array, x, significance)?))
}

/// Excel-compatible `PERCENTRANK.INC` function.
/// Returns the rank of a value as a percentage, including 0 and 1.
/// - `array`: array of numeric values defining the data set.
/// - `x`: value for which to find the percentile rank.
/// - `significance`: optional number of significant digits (defaults to 3).
///
/// Returns a value between 0 and 1 (inclusive).
pub fn percent_rank_inc(
    array: Value,
    x: Value,
    significance: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if is_several(&x) {
        return map_args([x], |[x]| {
            percent_rank_inc(
                array.clone(),
                x,
                significance.clone(),
                strict_type_conversion,
                value_format,
            )
        });
    }
    let array = collect_numbers_in_ref(
        &array,
        &ArgPolicy::new("PERCENTRANK.INC", strict_type_conversion),
        value_format,
    )?;
    let x = x.f64(value_format)?;
    let significance = significance.option_i32(value_format)?;
    Ok(Value::F64(codcel_percent_rank_inc(array, x, significance)?))
}

/// Excel-compatible `PERCENTILE.EXC` function.
/// Returns the k-th percentile of values, excluding the 0th and 100th percentiles.
/// - `array`: array of numeric values defining the data set.
/// - `k`: percentile value (strictly between 0 and 1).
///
/// Returns an error if `k` <= 0 or `k` >= 1, or if array is empty.
pub fn percentile_exc(
    array: Value,
    k: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if is_several(&k) {
        return map_args([k], |[k]| {
            percentile_exc(array.clone(), k, strict_type_conversion, value_format)
        });
    }
    let array = collect_numbers_in_ref(
        &array,
        &ArgPolicy::new("PERCENTILE.EXC", strict_type_conversion),
        value_format,
    )?;
    let k = k.f64(value_format)?;
    Ok(Value::F64(codcel_percentile_exc(array, k)?))
}

/// Excel-compatible `PERCENTILE.INC` function.
/// Returns the k-th percentile of values, including the 0th and 100th percentiles.
/// - `array`: array of numeric values defining the data set.
/// - `k`: percentile value (between 0 and 1 inclusive).
///
/// Returns an error if `k` < 0 or `k` > 1, or if array is empty.
pub fn percentile_inc(
    array: Value,
    k: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if is_several(&k) {
        return map_args([k], |[k]| {
            percentile_inc(array.clone(), k, strict_type_conversion, value_format)
        });
    }
    let array = collect_numbers_in_ref(
        &array,
        &ArgPolicy::new("PERCENTILE.INC", strict_type_conversion),
        value_format,
    )?;
    let k = k.f64(value_format)?;
    Ok(Value::F64(codcel_percentile_inc(array, k)?))
}

/// Excel-compatible `PHI` function.
/// Returns the value of the standard normal distribution density function.
/// - `x`: value at which to evaluate the density function.
///
/// Returns `(1/√(2π)) * e^(-x²/2)`, the probability density at `x`.
pub fn phi(x: Value, value_format: &ValueFormat) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_float_multi_to_float(vec![x], value_format, "PHI", codcel_phi_vec)
}

/// Excel-compatible `PROB` function.
/// Returns the probability that values fall within specified limits.
/// - `values`: array of numeric values.
/// - `probabilities`: array of corresponding probabilities (must sum to 1).
/// - `lower_limit`: lower bound of the range.
/// - `upper_limit`: optional upper bound (defaults to `lower_limit` for exact match).
///
/// Returns the sum of probabilities for values between the limits.
pub fn prob(
    values: Value,
    probabilities: Value,
    lower_limit: Value,
    upper_limit: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if is_several(&lower_limit) || is_several(&upper_limit) {
        return map_args([lower_limit, upper_limit], |[lower_limit, upper_limit]| {
            prob(
                values.clone(),
                probabilities.clone(),
                lower_limit,
                upper_limit,
                strict_type_conversion,
                value_format,
            )
        });
    }
    let (values, probabilities) = collect_number_pairs(
        &values,
        &probabilities,
        &ArgPolicy::new("PROB", strict_type_conversion),
        value_format,
    )?;
    let lower_limit = lower_limit.f64(value_format)?;
    let upper_limit = upper_limit.option_f64(value_format)?;
    Ok(Value::F64(codcel_prob(
        values,
        probabilities,
        lower_limit,
        upper_limit,
    )?))
}

/// Excel-compatible `QUARTILE.EXC` function.
/// Returns the quartile of a data set, excluding the minimum and maximum.
/// - `values`: array of numeric values.
/// - `quart`: quartile to return (1 = 25th percentile, 2 = median, 3 = 75th percentile).
///
/// Returns an error if `quart` is not 1, 2, or 3.
pub fn quartile_exc(
    values: Value,
    quart: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if is_several(&quart) {
        return map_args([quart], |[quart]| {
            quartile_exc(values.clone(), quart, strict_type_conversion, value_format)
        });
    }
    let values = collect_numbers_in_ref(
        &values,
        &ArgPolicy::new("QUARTILE.EXC", strict_type_conversion),
        value_format,
    )?;
    let quart = quart.i32(value_format)?;
    Ok(Value::F64(codcel_quartile_exc(values, quart)?))
}

/// Excel-compatible `QUARTILE.INC` function.
/// Returns the quartile of a data set, including the minimum and maximum.
/// - `values`: array of numeric values.
/// - `quart`: quartile to return (0 = min, 1 = 25th percentile, 2 = median, 3 = 75th percentile, 4 = max).
///
/// Returns an error if `quart` is not 0, 1, 2, 3, or 4.
pub fn quartile_inc(
    values: Value,
    quart: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if is_several(&quart) {
        return map_args([quart], |[quart]| {
            quartile_inc(values.clone(), quart, strict_type_conversion, value_format)
        });
    }
    let values = collect_numbers_in_ref(
        &values,
        &ArgPolicy::new("QUARTILE.INC", strict_type_conversion),
        value_format,
    )?;
    let quart = quart.i32(value_format)?;
    Ok(Value::F64(codcel_quartile_inc(values, quart)?))
}

/// Excel-compatible `RANK.AVG` function.
/// Returns the rank of a value in a data set, averaging ranks for duplicate values.
/// - `value`: the value whose rank you want to find.
/// - `values`: array of numeric values defining the data set.
/// - `order`: optional; if `true` or non-zero, ranks in ascending order (default is descending).
///
/// Returns the average rank when there are duplicate values.
pub fn rank_avg(
    value: Value,
    values: Value,
    order: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if is_several(&value) {
        return map_args([value], |[value]| {
            rank_avg(
                value,
                values.clone(),
                order.clone(),
                strict_type_conversion,
                value_format,
            )
        });
    }
    let value = value.f64(value_format)?;
    let values = collect_numbers_in_ref(
        &values,
        &ArgPolicy::new("RANK.AVG", strict_type_conversion),
        value_format,
    )?;
    let order = order.option_bool(value_format)?;

    Ok(Value::F64(codcel_rank_avg(value, values, order)?))
}

/// Excel-compatible `RANK.EQ` function.
/// Returns the rank of a value in a data set, giving duplicate values the same rank.
/// - `value`: the value whose rank you want to find.
/// - `values`: array of numeric values defining the data set.
/// - `order`: optional; if `true` or non-zero, ranks in ascending order (default is descending).
///
/// Returns the rank as an integer; duplicates receive the same rank.
pub fn rank_eq(
    value: Value,
    values: Value,
    order: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if is_several(&value) {
        return map_args([value], |[value]| {
            rank_eq(
                value,
                values.clone(),
                order.clone(),
                strict_type_conversion,
                value_format,
            )
        });
    }
    let value = value.f64(value_format)?;
    let values = collect_numbers_in_ref(
        &values,
        &ArgPolicy::new("RANK.EQ", strict_type_conversion),
        value_format,
    )?;
    let order = order.option_bool(value_format)?;

    Ok(Value::I32(codcel_rank_eq(value, values, order)?))
}

/// Excel-compatible `SKEW` function.
/// Returns the skewness of a distribution based on a sample.
/// - `values`: one or more numeric values, arrays, or ranges (requires at least 3 values).
///
/// Returns a measure of the asymmetry of the distribution around its mean.
///
/// Positive skew indicates a longer right tail; negative skew indicates a longer left tail.
pub fn skew(
    values: Vec<Value>,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let values = collect_numbers(
        &values,
        &ArgPolicy::new("SKEW", strict_type_conversion),
        value_format,
    )?;
    Ok(Value::F64(codcel_skew(values)?))
}

/// Excel-compatible `SKEW.P` function.
/// Returns the skewness of a distribution based on a population.
/// - `values`: one or more numeric values, arrays, or ranges (requires at least 3 values).
///
/// Returns a measure of the asymmetry of the distribution (population-based formula).
///
/// Uses n instead of n-1 in the denominator compared to `SKEW`.
pub fn skew_p(
    values: Vec<Value>,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let values = collect_numbers(
        &values,
        &ArgPolicy::new("SKEW.P", strict_type_conversion),
        value_format,
    )?;
    Ok(Value::F64(codcel_skew_p(values)?))
}

/// Excel-compatible `SMALL` function.
/// Returns the k-th smallest value in a data set.
/// - `array`: array of numeric values.
/// - `k`: position from the smallest (1 returns the smallest, 2 returns the second smallest, etc.).
///
/// Returns an error if `k` is less than 1 or greater than the number of data points.
pub fn small(
    array: Value,
    k: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if is_several(&k) {
        return map_args([k], |[k]| {
            small(array.clone(), k, strict_type_conversion, value_format)
        });
    }
    let array = collect_numbers_in_ref(
        &array,
        &ArgPolicy::new("SMALL", strict_type_conversion),
        value_format,
    )?;
    // Between two places it is the smaller value, and past the last one an error:
    // =SMALL({1,2,3},1.9) is 1 and =SMALL({1,2,3},3.1) is #NUM!.
    let k = k.f64(value_format)?;
    let k = if k > array.len() as f64 { 0 } else { k as i32 };

    Ok(Value::F64(codcel_small(array, k)?))
}

/// Excel-compatible `STANDARDIZE` function.
/// Returns a normalized value (z-score) from a distribution.
/// - `x`: value to normalize.
/// - `mean`: arithmetic mean of the distribution.
/// - `standard_dev`: standard deviation of the distribution (must be > 0).
///
/// Returns `(x - mean) / standard_dev`.
pub fn standardize(
    x: Value,
    mean: Value,
    standard_dev: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_float_multi_to_float(
        vec![x, mean, standard_dev],
        value_format,
        "STANDARDIZE",
        codcel_standardize_vec,
    )
}

/// Excel-compatible `STDEV.P` function.
/// Calculates the standard deviation based on the entire population.
/// - `values`: one or more numeric values, arrays, or ranges.
///
/// Returns the population standard deviation (divides by n).
///
/// Returns an error if no numeric values are provided.
pub fn st_dev_dot_p(
    values: Vec<Value>,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let values = collect_numbers(
        &values,
        &ArgPolicy::new("STDEV.P", strict_type_conversion),
        value_format,
    )?;
    Ok(Value::F64(codcel_st_dev_dot_p(values)?))
}

/// Excel-compatible `STDEV.S` function.
/// Estimates the standard deviation based on a sample.
/// - `values`: one or more numeric values, arrays, or ranges (requires at least 2 values).
///
/// Returns the sample standard deviation (divides by n-1).
///
/// Returns an error if fewer than 2 numeric values are provided.
pub fn st_dev_s(
    values: Vec<Value>,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let values = collect_numbers(
        &values,
        &ArgPolicy::new("STDEV.S", strict_type_conversion),
        value_format,
    )?;
    Ok(Value::F64(codcel_st_dev_s(values)?))
}

/// Excel-compatible `STDEVA` function.
/// Estimates the standard deviation based on a sample, including text and logical values.
/// - `values`: one or more values, arrays, or ranges (requires at least 2 values).
///
/// Text values are treated as 0, `TRUE` as 1, `FALSE` as 0.
///
/// Returns the sample standard deviation (divides by n-1).
///
/// Returns an error if fewer than 2 values are provided.
pub fn stdeva(
    values: Vec<Value>,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if values.is_empty() {
        return Err(
            "#DIV/0! STDEVA: At least two values are required to calculate standard deviation."
                .into(),
        );
    }

    let collected_values = collect_numbers_a(&values, "STDEVA", value_format)?;

    Ok(Value::F64(codcel_stdeva(collected_values)?))
}

/// Excel-compatible `STDEVPA` function.
/// Calculates the population standard deviation, including text and logical values.
/// - `values`: one or more values, arrays, or ranges (requires at least 1 value).
///
/// Text values are treated as 0, `TRUE` as 1, `FALSE` as 0.
///
/// Returns the population standard deviation (divides by n).
///
/// Returns an error if no values are provided.
pub fn stdevpa(
    values: Vec<Value>,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if values.is_empty() {
        return Err(
            "#DIV/0! STDEVPA: At least one value is required to calculate standard deviation."
                .into(),
        );
    }

    let collected_values = collect_numbers_a(&values, "STDEVPA", value_format)?;

    Ok(Value::F64(codcel_stdevpa(collected_values)?))
}

/// Excel-compatible `T.DIST` function.
/// Evaluates the Student's t-distribution.
/// - `x`: value at which to evaluate the distribution.
/// - `degrees_freedom`: degrees of freedom (must be >= 1).
/// - `cumulative`: `true` for cumulative distribution function, `false` for probability density function.
///
/// Returns an error if `degrees_freedom` < 1.
pub fn t_dot_dist(
    x: Value,
    degrees_freedom: Value,
    cumulative: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_float_float_bool_to_float(
        x,
        degrees_freedom,
        cumulative,
        value_format,
        "T.DIST",
        codcel_t_dot_dist,
    )
}

/// Excel-compatible `T.DIST.RT` function.
/// Returns the right-tailed Student's t-distribution.
/// - `x`: value at which to evaluate the distribution.
/// - `degrees_freedom`: degrees of freedom (must be >= 1).
///
/// Returns `P(X > x)` where X follows a t-distribution.
pub fn t_dist_rt(
    x: Value,
    degrees_freedom: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_float_multi_to_float(
        vec![x, degrees_freedom],
        value_format,
        "T.DIST.RT",
        codcel_t_dist_rt_vec,
    )
}

/// Excel-compatible `T.INV` function.
/// Returns the left-tailed inverse of the Student's t-distribution.
/// - `probability`: probability associated with the t-distribution (between 0 and 1).
/// - `degrees_freedom`: degrees of freedom (must be >= 1).
///
/// Returns the value `x` such that `T.DIST(x, degrees_freedom, TRUE) = probability`.
pub fn t_dot_inv(
    probability: Value,
    degrees_freedom: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    process_area_float_multi_to_float(
        vec![probability, degrees_freedom],
        value_format,
        "T.INV",
        codcel_t_dot_inv_vec,
    )
}

/// The two arrays of a T.TEST or TTEST, as Excel reads them: the paired test (type 1) keeps the
/// positions where both arrays hold a number; the two-sample tests read each array's numbers on
/// their own.
pub(crate) fn t_test_arrays(
    array1: &Value,
    array2: &Value,
    type_value: i32,
    policy: &ArgPolicy,
    value_format: &ValueFormat,
) -> Result<(Vec<f64>, Vec<f64>), Box<dyn Error + Send + Sync>> {
    if type_value == 1 {
        collect_number_pairs(array1, array2, policy, value_format)
    } else {
        Ok((
            collect_numbers_in_ref(array1, policy, value_format)?,
            collect_numbers_in_ref(
                array2,
                &policy.numbered_from(policy.first_argument + 1),
                value_format,
            )?,
        ))
    }
}

/// Excel-compatible `T.TEST` function.
/// Returns the probability associated with a Student's t-test.
/// - `array1`: first data set (array of numeric values).
/// - `array2`: second data set (array of numeric values).
/// - `tails`: number of distribution tails (1 for one-tailed, 2 for two-tailed).
/// - `type_value`: type of t-test (1 = paired, 2 = two-sample equal variance, 3 = two-sample unequal variance).
///
/// Returns the p-value associated with the t-test.
pub fn t_dot_test(
    array1: Value,
    array2: Value,
    tails: Value,
    type_value: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let tails = tails.i32(value_format)?;
    let type_value = type_value.i32(value_format)?;
    let (array1, array2) = t_test_arrays(
        &array1,
        &array2,
        type_value,
        &ArgPolicy::new("T.TEST", strict_type_conversion),
        value_format,
    )?;

    Ok(Value::F64(codcel_t_dot_test(
        array1, array2, tails, type_value,
    )?))
}

/// Excel-compatible `TRIMMEAN` function.
/// Returns the mean of a data set after excluding a percentage of outliers.
/// - `data`: array of numeric values.
/// - `percent`: fraction of data points to exclude (between 0 and 1, e.g., 0.2 excludes 10% from each end).
///
/// Returns the mean of the interior data points after trimming.
///
/// Returns an error if `percent` < 0 or `percent` >= 1.
pub fn trim_mean(
    data: Value,
    percent: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if is_several(&percent) {
        return map_args([percent], |[percent]| {
            trim_mean(data.clone(), percent, strict_type_conversion, value_format)
        });
    }
    let data = collect_numbers_in_ref(
        &data,
        &ArgPolicy::new("TRIMMEAN", strict_type_conversion),
        value_format,
    )?;
    let percent = percent.f64(value_format)?;

    Ok(Value::F64(codcel_trim_mean(data, percent)?))
}

/// Excel-compatible `VAR.P` function.
/// Calculates the variance based on the entire population.
/// - `values`: one or more numeric values, arrays, or ranges.
///
/// Returns the population variance (divides by n).
///
/// Returns an error if no numeric values are provided.
pub fn var_dot_p(
    values: Vec<Value>,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let values = collect_numbers(
        &values,
        &ArgPolicy::new("VAR.P", strict_type_conversion),
        value_format,
    )?;
    Ok(Value::F64(codcel_var_dot_p(values)?))
}

/// Excel-compatible `VARP` function (legacy).
/// Calculates the variance based on the entire population.
/// - `values`: one or more numeric values, arrays, or ranges.
///
/// Returns the population variance (divides by n).
///
/// This is functionally equivalent to `VAR.P`.
pub fn var_p(
    values: Vec<Value>,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let values = collect_numbers(
        &values,
        &ArgPolicy::new("VARP", strict_type_conversion),
        value_format,
    )?;
    Ok(Value::F64(codcel_var_p(values)?))
}

/// Excel-compatible `VAR.S` function.
/// Estimates the variance based on a sample.
/// - `values`: one or more numeric values, arrays, or ranges (requires at least 2 values).
///
/// Returns the sample variance (divides by n-1).
///
/// Returns an error if fewer than 2 numeric values are provided.
pub fn var_s(
    values: Vec<Value>,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let values = collect_numbers(
        &values,
        &ArgPolicy::new("VAR.S", strict_type_conversion),
        value_format,
    )?;
    Ok(Value::F64(codcel_var_s(values)?))
}

/// Excel-compatible `VARA` function.
/// Calculates the sample variance, including text and logical values.
/// - `values`: one or more values, arrays, or ranges (requires at least 2 values).
///
/// Text values are treated as 0, `TRUE` as 1, `FALSE` as 0.
///
/// Returns the sample variance (divides by n-1).
///
/// Returns an error if fewer than 2 values are provided.
pub fn vara(
    values: Vec<Value>,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if values.is_empty() {
        return Err("#DIV/0! VARA: At least two values are required to calculate variance.".into());
    }

    let collected_values = collect_numbers_a(&values, "VARA", value_format)?;

    Ok(Value::F64(codcel_vara(collected_values)?))
}

/// Excel-compatible `VARPA` function.
/// Returns the population variance, including text and logical values in the calculation.
/// Text values are treated as 0, TRUE as 1, FALSE as 0.
///
/// Returns an error if no values are provided.
pub fn varpa(
    values: Vec<Value>,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if values.is_empty() {
        return Err("#DIV/0! VARPA: At least one value is required to calculate variance.".into());
    }

    let collected_values = collect_numbers_a(&values, "VARPA", value_format)?;

    Ok(Value::F64(codcel_varpa(collected_values)?))
}

/// Excel-compatible `Z.TEST` function.
/// Returns the one-tailed p-value of a z-test.
/// - `data`: array of sample data.
/// - `hyp_mean`: hypothesized population mean to test against.
/// - `sigma`: optional known population standard deviation. If omitted, uses sample standard deviation.
///
/// Returns the probability that the sample mean is greater than the observed mean if the population mean equals `hyp_mean`.
pub fn z_dot_test(
    data: Value,
    hyp_mean: Value,
    sigma: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if is_several(&hyp_mean) {
        return map_args([hyp_mean], |[hyp_mean]| {
            z_dot_test(
                data.clone(),
                hyp_mean,
                sigma.clone(),
                strict_type_conversion,
                value_format,
            )
        });
    }
    let data = collect_numbers_in_ref(
        &data,
        &ArgPolicy::new("Z.TEST", strict_type_conversion),
        value_format,
    )?;
    let hyp_mean = hyp_mean.f64(value_format)?;
    let sigma = sigma.option_f64(value_format)?;

    Ok(Value::F64(codcel_z_dot_test(data, hyp_mean, sigma)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::{area_f64 as value_area_f64, f64 as value_f64};
    use crate::value_format::ValueFormat;

    fn create_value_format() -> ValueFormat {
        ValueFormat {
            use_excel_rounding: true,
            ..Default::default()
        }
    }

    /// A column of `count` cells each holding 0.1, as a range.
    fn tenths_column(count: usize) -> Value {
        value_area_f64((0..count).map(|_| vec![0.1]).collect())
    }

    #[test]
    fn test_average_of_scalars() {
        let value_format = create_value_format();

        // =AVERAGE(1,2,3) in US format
        // =AVERAGE(1;2;3) in German format
        let result = average(
            vec![value_f64(1.0), value_f64(2.0), value_f64(3.0)],
            true,
            &value_format,
        )
        .unwrap();
        assert_eq!(result.f64(&value_format).unwrap(), 2.0);
    }

    #[test]
    fn test_average_over_range_has_no_drift() {
        let value_format = create_value_format();

        // =AVERAGE(A1:A10000) where every cell holds 0.1, in US format
        // =AVERAGE(A1:A10000) where every cell holds 0,1, in German format
        let result = average(vec![tenths_column(10_000)], true, &value_format).unwrap();
        assert_eq!(result.f64(&value_format).unwrap(), 0.1);
    }

    #[test]
    fn test_average_keeps_correction_across_range_boundary() {
        let value_format = create_value_format();

        // =AVERAGE(1E+16,A1:A2,-1E+16) in US format
        // =AVERAGE(1E+16;A1:A2;-1E+16) in German format
        // A naive fold loses the range entirely and averages to 0.
        let result = average(
            vec![
                value_f64(1e16),
                value_area_f64(vec![vec![1.0], vec![2.0]]),
                value_f64(-1e16),
            ],
            true,
            &value_format,
        )
        .unwrap();
        assert_eq!(result.f64(&value_format).unwrap(), 0.75);
    }

    #[test]
    fn test_average_a_over_range_has_no_drift() {
        let value_format = create_value_format();

        // =AVERAGEA(A1:A10000) where every cell holds 0.1, in US format
        // =AVERAGEA(A1:A10000) where every cell holds 0,1, in German format
        let result = average_a(vec![tenths_column(10_000)], &value_format).unwrap();
        assert_eq!(result.f64(&value_format).unwrap(), 0.1);
    }

    #[test]
    fn test_ave_dev_of_scalars() {
        let value_format = create_value_format();

        // =AVEDEV(2,4,6) in US format
        // =AVEDEV(2;4;6) in German format
        let result = ave_dev(
            vec![value_f64(2.0), value_f64(4.0), value_f64(6.0)],
            true,
            &value_format,
        )
        .unwrap();
        // mean 4, deviations 2/0/2, average deviation 4/3
        assert!((result.f64(&value_format).unwrap() - 4.0 / 3.0).abs() < 1e-12);
    }

    #[test]
    fn test_ave_dev_over_uniform_range_is_zero() {
        let value_format = create_value_format();

        // =AVEDEV(A1:A10000) where every cell holds 0.1, in US format
        // =AVEDEV(A1:A10000) where every cell holds 0,1, in German format
        // Every value equals the mean exactly once the mean is computed without drift.
        let result = ave_dev(vec![tenths_column(10_000)], true, &value_format).unwrap();
        assert_eq!(result.f64(&value_format).unwrap(), 0.0);
    }

    fn f64_area(rows: &[&[f64]]) -> Value {
        Value::AreaValue(
            rows.iter()
                .map(|row| row.iter().map(|v| Value::F64(*v)).collect())
                .collect(),
        )
    }

    fn coefficients(result: Value) -> Vec<f64> {
        match result {
            Value::AreaValue(rows) => rows[0]
                .iter()
                .map(|v| v.f64(&ValueFormat::default()).unwrap())
                .collect(),
            other => panic!("expected an area, got {other:?}"),
        }
    }

    #[test]
    fn logest_takes_one_variable_per_column_when_ys_is_a_column() {
        // y = 2 * 3^x1 * 5^x2, observations in rows
        let xs: [[f64; 2]; 5] = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0], [2.0, 1.0]];
        let ys: Vec<[f64; 1]> = xs
            .iter()
            .map(|[a, b]| [2.0 * 3f64.powf(*a) * 5f64.powf(*b)])
            .collect();
        let ys: Vec<&[f64]> = ys.iter().map(|r| r.as_slice()).collect();
        let xs: Vec<&[f64]> = xs.iter().map(|r| r.as_slice()).collect();
        let format = ValueFormat::default();
        let result = logest(
            f64_area(&ys),
            f64_area(&xs),
            Value::None,
            Value::None,
            &format,
        )
        .unwrap();
        let m = coefficients(result);
        assert_eq!(m.len(), 3);
        assert!(
            (m[0] - 5.0).abs() < 1e-9 && (m[1] - 3.0).abs() < 1e-9 && (m[2] - 2.0).abs() < 1e-9
        );
    }

    #[test]
    fn logest_and_linest_take_one_variable_per_row_when_ys_is_a_row() {
        // The same data turned round: ys in one row, each row of xs one variable
        let x1 = [0.0, 1.0, 0.0, 1.0, 2.0];
        let x2 = [0.0, 0.0, 1.0, 1.0, 1.0];
        let ys: Vec<f64> = x1
            .iter()
            .zip(&x2)
            .map(|(a, b)| 2.0 * 3f64.powf(*a) * 5f64.powf(*b))
            .collect();
        let format = ValueFormat::default();
        let result = logest(
            f64_area(&[&ys]),
            f64_area(&[&x1, &x2]),
            Value::None,
            Value::None,
            &format,
        )
        .unwrap();
        let m = coefficients(result);
        assert!(
            (m[0] - 5.0).abs() < 1e-9 && (m[1] - 3.0).abs() < 1e-9 && (m[2] - 2.0).abs() < 1e-9
        );

        // y = 1 + 2*x1 + 4*x2
        let ys: Vec<f64> = x1
            .iter()
            .zip(&x2)
            .map(|(a, b)| 1.0 + 2.0 * a + 4.0 * b)
            .collect();
        let result = linest(
            f64_area(&[&ys]),
            f64_area(&[&x1, &x2]),
            Value::None,
            Value::None,
            &format,
        )
        .unwrap();
        let m = coefficients(result);
        assert!(
            (m[0] - 4.0).abs() < 1e-9 && (m[1] - 2.0).abs() < 1e-9 && (m[2] - 1.0).abs() < 1e-9
        );
    }

    #[test]
    fn logest_with_one_x_row_and_ys_in_a_column() {
        // A single row of x-values against a column of ys is still one variable, as before
        let ys = [[2.0], [6.0], [18.0], [54.0]];
        let ys: Vec<&[f64]> = ys.iter().map(|r| r.as_slice()).collect();
        let format = ValueFormat::default();
        let result = logest(
            f64_area(&ys),
            f64_area(&[&[0.0, 1.0, 2.0, 3.0]]),
            Value::None,
            Value::None,
            &format,
        )
        .unwrap();
        let m = coefficients(result);
        assert!((m[0] - 3.0).abs() < 1e-9 && (m[1] - 2.0).abs() < 1e-9);
    }

    #[test]
    fn test_statistical_base_error_kinds() {
        let value_format = create_value_format();

        // =STDEVA() / =STDEVPA() / =VARA() / =VARPA() with nothing to average
        for result in [
            stdeva(vec![], &value_format),
            stdevpa(vec![], &value_format),
            vara(vec![], &value_format),
            varpa(vec![], &value_format),
        ] {
            let err = result.unwrap_err();
            assert_eq!(
                ExcelError::from_err(err.as_ref()),
                ExcelError::Div0,
                "{err}"
            );
        }

        // =CHISQ.TEST({1;2},{0;2}) divides by the zero expected value
        let err = chisq_test(
            value_area_f64(vec![vec![1.0], vec![2.0]]),
            value_area_f64(vec![vec![0.0], vec![2.0]]),
            false,
            &value_format,
        )
        .unwrap_err();
        assert_eq!(
            ExcelError::from_err(err.as_ref()),
            ExcelError::Div0,
            "{err}"
        );
    }
}

/// Excel skips text, logical values and blanks in the ranges these functions read: with
/// W2:W6 = {1, "x", TRUE, blank, 3} as both arrays, the paired functions read the pairs (1, 1)
/// and (3, 3), and the others the numbers {1, 3}. The expected results are Excel's. Strict type
/// conversion makes the text a `#VALUE!` instead.
#[cfg(test)]
mod range_skipping_tests {
    use crate::arithmetic_base as ab;
    use crate::compatibility_base as compat;
    use crate::excel_error::ExcelError;
    use crate::statistical_base as st;
    use crate::value::Value;
    use crate::value_format::ValueFormat;
    use std::error::Error;

    type R = Result<Value, Box<dyn Error + Send + Sync>>;

    fn w() -> Value {
        Value::VecValue(vec![
            Value::F64(1.0),
            Value::String("x".to_string()),
            Value::Bool(true),
            Value::None,
            Value::F64(3.0),
        ])
    }

    fn n(v: f64) -> Value {
        Value::F64(v)
    }

    fn fmt() -> ValueFormat {
        ValueFormat::default()
    }

    /// The result with strict off, after checking strict on is `#VALUE!` naming the text.
    fn lenient(name: &str, call: impl Fn(bool) -> R) -> R {
        let strict = call(true).expect_err(name);
        assert_eq!(
            ExcelError::from_err(strict.as_ref()),
            ExcelError::Value,
            "{name}: {strict}"
        );
        assert!(strict.to_string().contains("\"x\""), "{name}: {strict}");
        call(false)
    }

    fn assert_number(name: &str, call: impl Fn(bool) -> R, expected: f64) {
        let value = lenient(name, call).unwrap_or_else(|e| panic!("{name}: {e}"));
        let actual = value.f64(&fmt()).unwrap();
        assert!(
            (actual - expected).abs() < 1e-12,
            "{name}: {actual} != {expected}"
        );
    }

    fn assert_error(name: &str, call: impl Fn(bool) -> R, expected: ExcelError) {
        let error = lenient(name, call).expect_err(name);
        assert_eq!(
            ExcelError::from_err(error.as_ref()),
            expected,
            "{name}: {error}"
        );
    }

    #[test]
    fn paired_functions_keep_positions_where_both_are_numbers() {
        let f = &fmt();
        assert_number("CORREL", |s| st::correl(w(), w(), s, f), 1.0);
        assert_number("PEARSON", |s| st::pearson(w(), w(), s, f), 1.0);
        assert_number("RSQ", |s| st::rsq(w(), w(), s, f), 1.0);
        assert_number("SLOPE", |s| st::slope(w(), w(), s, f), 1.0);
        assert_number("INTERCEPT", |s| st::intercept(w(), w(), s, f), 0.0);
        assert_number("COVAR", |s| compat::co_var(w(), w(), s, f), 1.0);
        assert_number("COVARIANCE.P", |s| st::covariance_p(w(), w(), s, f), 1.0);
        assert_number("COVARIANCE.S", |s| st::covariance_s(w(), w(), s, f), 2.0);
        assert_number("FORECAST", |s| st::forecast(n(0.0), w(), w(), s, f), 0.0);
        assert_number(
            "FORECAST.LINEAR",
            |s| st::forecast_linear(n(0.0), w(), w(), s, f),
            0.0,
        );
        assert_number("SUMX2MY2", |s| ab::sum_x2my2(w(), w(), s, f), 0.0);
        assert_number("SUMX2PY2", |s| ab::sum_x2py2(w(), w(), s, f), 20.0);
        assert_number("SUMXMY2", |s| ab::sum_xmy2(w(), w(), s, f), 0.0);
        assert_error("STEYX", |s| st::steyx(w(), w(), s, f), ExcelError::Div0);
    }

    #[test]
    fn tests_skip_what_is_not_a_number() {
        let f = &fmt();
        assert_number("CHITEST", |s| compat::chi_test(w(), w(), s, f), 1.0);
        assert_number("CHISQ.TEST", |s| st::chisq_test(w(), w(), s, f), 1.0);
        assert_number(
            "FTEST",
            |s| compat::f_test(w(), w(), s, f),
            0.9999999999999998,
        );
        assert_number(
            "F.TEST",
            |s| st::f_dot_test(w(), w(), s, f),
            0.9999999999999998,
        );
        assert_number(
            "ZTEST",
            |s| compat::z_test(w(), n(0.0), Value::None, s, f),
            0.02275013194817919,
        );
        assert_number(
            "Z.TEST",
            |s| st::z_dot_test(w(), n(0.0), Value::None, s, f),
            0.02275013194817919,
        );
        // Tails and type 0 are not allowed.
        assert_error(
            "TTEST",
            |s| compat::t_test(w(), w(), n(0.0), n(0.0), s, f),
            ExcelError::Num,
        );
        assert_error(
            "T.TEST",
            |s| st::t_dot_test(w(), w(), n(0.0), n(0.0), s, f),
            ExcelError::Num,
        );
    }

    #[test]
    fn t_test_pairs_only_the_paired_test() {
        let f = &fmt();
        let a = || {
            Value::VecValue(vec![
                n(1.0),
                n(2.0),
                Value::String("x".into()),
                n(4.0),
                n(8.0),
            ])
        };
        let b = || Value::VecValue(vec![n(2.0), Value::None, n(5.0), n(6.0), n(11.0)]);
        let t_test = crate::statistical::codcel_t_dot_test::codcel_t_dot_test;
        // Paired: (1, 2), (4, 6), (8, 11).
        let paired = st::t_dot_test(a(), b(), n(2.0), n(1.0), false, f)
            .unwrap()
            .f64(f)
            .unwrap();
        assert_eq!(
            paired,
            t_test(vec![1.0, 4.0, 8.0], vec![2.0, 6.0, 11.0], 2, 1).unwrap()
        );
        // Two samples: {1, 2, 4, 8} and {2, 5, 6, 11} each on their own.
        let two = st::t_dot_test(a(), b(), n(2.0), n(2.0), false, f)
            .unwrap()
            .f64(f)
            .unwrap();
        assert_eq!(
            two,
            t_test(vec![1.0, 2.0, 4.0, 8.0], vec![2.0, 5.0, 6.0, 11.0], 2, 2).unwrap()
        );
    }

    #[test]
    fn prob_frequency_and_ets_skip_what_is_not_a_number() {
        let f = &fmt();
        // PROB(W, dates, 0, 0): the probabilities of the pairs (dates) do not sum to 1.
        let dates = || Value::VecValue((45000..45005).map(|d| n(f64::from(d))).collect());
        assert_error(
            "PROB",
            |s| st::prob(w(), dates(), n(0.0), n(0.0), s, f),
            ExcelError::Num,
        );
        // FREQUENCY(W, {300;400}) reads the data {1, 3}.
        let bins = || Value::VecValue(vec![n(300.0), n(400.0)]);
        let counts = lenient("FREQUENCY", |s| st::frequency(w(), bins(), s, f)).unwrap();
        assert_eq!(counts.vec_i32(f).unwrap(), vec![2, 0, 0]);
        let none = || Value::None;
        // Excel gives 0 for FORECAST.ETS(0, W, W) and FORECAST.ETS.SEASONALITY(W, W), from the
        // two points with a date, (1, 1) and (3, 3); strict still rejects the text first.
        assert_number(
            "FORECAST.ETS",
            |s| st::forecast_ets(n(0.0), w(), w(), none(), none(), none(), s, f),
            0.0,
        );
        assert_number(
            "FORECAST.ETS.SEASONALITY",
            |s| st::forecast_ets_seasonality(w(), w(), none(), none(), s, f),
            0.0,
        );
        // A target inside the timeline has no confidence interval: #NUM!.
        assert_error(
            "FORECAST.ETS.CONFINT",
            |s| st::forecast_ets_confint(n(0.0), w(), w(), none(), none(), none(), none(), s, f),
            ExcelError::Num,
        );
        // The step between the two dates.
        assert_number(
            "FORECAST.ETS.STAT",
            |s| st::forecast_ets_stat(w(), w(), n(8.0), none(), none(), none(), s, f),
            2.0,
        );
    }

    #[test]
    fn ets_fills_in_values_that_are_not_numbers_and_drops_dates_that_are_not() {
        let f = &fmt();
        let none = || Value::None;
        let t = || Value::VecValue((1..=5).map(|d| n(f64::from(d))).collect());
        let u = || Value::VecValue((1..=5).map(|d| n(f64::from(2 * d))).collect());
        // =FORECAST.ETS(6, W2:W6, T2:T6) is 3.5 in Excel: the missing values on the line 1..3.
        assert_number(
            "FORECAST.ETS",
            |s| st::forecast_ets(n(6.0), w(), t(), none(), none(), none(), s, f),
            3.5,
        );
        // =FORECAST.ETS(6, U2:U6, W2:W6) is 22 in Excel: the points dated 1 and 3, (2, 10).
        assert_number(
            "FORECAST.ETS",
            |s| st::forecast_ets(n(6.0), u(), w(), none(), none(), none(), s, f),
            22.0,
        );
        // =FORECAST.ETS.CONFINT(6, W2:W6, T2:T6) and (6, U2:U6, W2:W6) are 0 in Excel.
        assert_number(
            "FORECAST.ETS.CONFINT",
            |s| st::forecast_ets_confint(n(6.0), w(), t(), none(), none(), none(), none(), s, f),
            0.0,
        );
        assert_number(
            "FORECAST.ETS.CONFINT",
            |s| st::forecast_ets_confint(n(6.0), u(), w(), none(), none(), none(), none(), s, f),
            0.0,
        );
        // =FORECAST.ETS.SEASONALITY(W2:W6, T2:T6) is 0 in Excel.
        assert_number(
            "FORECAST.ETS.SEASONALITY",
            |s| st::forecast_ets_seasonality(w(), t(), none(), none(), s, f),
            0.0,
        );
    }

    #[test]
    fn ets_forecasts_before_the_end_of_the_timeline_from_the_trend() {
        let f = &fmt();
        let none = || Value::None;
        let t = || Value::VecValue((1..=5).map(|d| n(f64::from(d))).collect());
        let u = || Value::VecValue((1..=5).map(|d| n(f64::from(2 * d))).collect());
        let ets =
            |target: f64| st::forecast_ets(n(target), u(), t(), none(), none(), none(), false, f);
        // =FORECAST.ETS(0.5, U2:U6, T2:T6) is 1 in Excel, (2.5, ..) 5 and (0.01, ..) 0.02.
        assert!((ets(0.5).unwrap().f64(f).unwrap() - 1.0).abs() < 1e-12);
        assert!((ets(2.5).unwrap().f64(f).unwrap() - 5.0).abs() < 1e-12);
        assert!((ets(0.01).unwrap().f64(f).unwrap() - 0.02).abs() < 1e-12);
        // =FORECAST.ETS(0, ..) and (-1, ..) are #NUM!: a whole step before the timeline.
        for target in [0.0, -1.0] {
            let error = ets(target).unwrap_err();
            assert_eq!(ExcelError::from_err(error.as_ref()), ExcelError::Num);
        }
        // =FORECAST.ETS(6, {2}, {1}) is #DIV/0!: one point.
        let one =
            st::forecast_ets(n(6.0), n(2.0), n(1.0), none(), none(), none(), false, f).unwrap_err();
        assert_eq!(ExcelError::from_err(one.as_ref()), ExcelError::Div0);
    }

    #[test]
    fn array_results_lead_with_excels_first_cell() {
        let f = &fmt();
        let t = || Value::VecValue((1..=5).map(|d| n(f64::from(d))).collect());
        let u = || Value::VecValue((1..=5).map(|d| n(f64::from(2 * d))).collect());
        let first = |v: Value| match v {
            Value::AreaValue(rows) => rows[0][0].f64(f).unwrap(),
            other => panic!("{other:?}"),
        };
        // =FREQUENCY(T2:T6, T7:T8) with T7:T8 {-1000; 300} starts 0 in Excel.
        let bins = Value::VecValue(vec![n(-1000.0), n(300.0)]);
        assert_eq!(first(st::frequency(t(), bins, false, f).unwrap()), 0.0);
        // =GROWTH(U2:U6, T2:T6) starts 2.382715796334184 in Excel.
        let growth = first(st::growth(u(), t(), Value::None, Value::None, f).unwrap());
        assert!(
            (growth - 2.382_715_796_334_184).abs() < 1e-14 * 2.4,
            "{growth}"
        );
        // =TREND(U2:U6, T2:T6) starts 2.000000000000001 in Excel.
        let trend = first(st::trend(u(), t(), Value::None, Value::None, f).unwrap());
        assert!((trend - 2.0).abs() < 1e-14, "{trend}");
        // =MODE.MULT(T2:T6, U2:U6) starts 2, =MODE.MULT(T2:T6, W2:W6) 1 and
        // =MODE.MULT(W2:W6, U2:U6) is #N/A (1, 3, 2, 4, .. 10: nothing repeats).
        assert_eq!(first(st::mode_mult(vec![t(), u()], false, f).unwrap()), 2.0);
        assert_eq!(first(st::mode_mult(vec![t(), w()], false, f).unwrap()), 1.0);
        let none = st::mode_mult(vec![w(), u()], false, f).unwrap_err();
        assert_eq!(ExcelError::from_err(none.as_ref()), ExcelError::Na);
        // =MODE.SNGL(W2:W6, U2:U6) is #N/A in Excel.
        let none = st::mode_sngl(vec![w(), u()], false, f).unwrap_err();
        assert_eq!(ExcelError::from_err(none.as_ref()), ExcelError::Na);
    }

    #[test]
    fn array_results_have_excels_rows_and_columns() {
        let f = &fmt();
        let column = || Value::AreaValue((1..=4).map(|d| vec![n(f64::from(d))]).collect());
        let row = || Value::AreaValue(vec![(1..=4).map(|d| n(f64::from(d))).collect()]);
        let none = || Value::None;
        let size = |v: Value| match v {
            Value::AreaValue(rows) => (rows.len(), rows[0].len()),
            other => panic!("{other:?}"),
        };
        assert_eq!(size(st::frequency(row(), row(), false, f).unwrap()), (5, 1));
        assert_eq!(
            size(st::mode_mult(vec![row(), row()], false, f).unwrap()),
            (4, 1)
        );
        for of in [st::trend, st::growth] {
            assert_eq!(
                size(of(column(), none(), none(), none(), f).unwrap()),
                (4, 1)
            );
            assert_eq!(size(of(row(), none(), none(), none(), f).unwrap()), (1, 4));
            // The new x values give the shape.
            assert_eq!(
                size(of(column(), column(), row(), none(), f).unwrap()),
                (1, 4)
            );
            let block = Value::AreaValue(vec![vec![n(1.0), n(2.0), n(3.0)]; 2]);
            assert_eq!(
                size(of(column(), column(), block, none(), f).unwrap()),
                (2, 3)
            );
        }
    }
}
