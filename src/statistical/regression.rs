// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::compensated_sum::{CompensatedSum, CompensatedSumExt};
use crate::portable_math::sqrt;

/// The part of a variable's own size that has to be left, once the other variables are taken out
/// of it, for it to be a variable of its own.
const LEFT_OVER: f64 = 1e-12;

/// The least-squares line of `y` on one or more variables, as LINEST, LOGEST, TREND and GROWTH
/// work it out.
///
/// Excel leaves out a variable that is a multiple of the others, or that has the same value in
/// every observation: its coefficient and standard error are 0, and it does not count in the
/// degrees of freedom.
pub(crate) struct Regression {
    /// The coefficient of each variable, 0 for one that was left out.
    pub(crate) slopes: Vec<f64>,
    pub(crate) intercept: f64,
    /// How many variables were not left out.
    pub(crate) used: usize,
    /// For each variable, what its variance is a multiple of the residuals' variance by.
    slope_factors: Vec<f64>,
    intercept_factor: f64,
}

impl Regression {
    /// Fits `ys` on `variables`, each with one value per observation. With no `constant` the line
    /// goes through the origin.
    pub(crate) fn fit(ys: &[f64], variables: &[Vec<f64>], constant: bool) -> Regression {
        let n = ys.len() as f64;
        let mean = |values: &[f64]| {
            if constant {
                values.iter().compensated_sum() / n
            } else {
                0.0
            }
        };
        let less = |values: &[f64], mean: f64| values.iter().map(|v| v - mean).collect::<Vec<_>>();
        let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| a * b).compensated_sum();

        let y_mean = mean(ys);
        let mut y_left = less(ys, y_mean);
        let means: Vec<f64> = variables.iter().map(|x| mean(x)).collect();
        let sizes: Vec<f64> = variables.iter().map(|x| dot(x, x)).collect();
        let mut left: Vec<Vec<f64>> = variables
            .iter()
            .zip(&means)
            .map(|(x, mean)| less(x, *mean))
            .collect();

        // QR with the largest variable first (modified Gram-Schmidt, each step done twice), so a
        // variable that the others give has nothing left when its turn comes.
        let count = variables.len();
        let mut order: Vec<usize> = Vec::new();
        let mut upper: Vec<Vec<f64>> = vec![vec![0.0; count]; count];
        let mut projections: Vec<f64> = Vec::new();
        while order.len() < count.min(ys.len()) {
            let next = (0..count)
                .filter(|i| !order.contains(i))
                .map(|i| (i, dot(&left[i], &left[i])))
                .fold(None, |best: Option<(usize, f64)>, (i, size)| match best {
                    // Of two as large, Excel has the last one.
                    Some((_, largest)) if largest > size * (1.0 + 1e-9) => best,
                    _ if size > sizes[i] * LEFT_OVER * LEFT_OVER => Some((i, size)),
                    _ => best,
                });
            let Some((next, size)) = next else { break };
            let step = order.len();
            let length = sqrt(size);
            let direction: Vec<f64> = left[next].iter().map(|v| v / length).collect();
            upper[step][next] = length;
            for i in (0..count).filter(|i| *i != next && !order.contains(i)) {
                for _ in 0..2 {
                    let along = dot(&direction, &left[i]);
                    upper[step][i] += along;
                    for (value, d) in left[i].iter_mut().zip(&direction) {
                        *value -= along * d;
                    }
                }
            }
            let mut projection = 0.0;
            for _ in 0..2 {
                let along = dot(&direction, &y_left);
                projection += along;
                for (value, d) in y_left.iter_mut().zip(&direction) {
                    *value -= along * d;
                }
            }
            projections.push(projection);
            order.push(next);
        }

        // Solves the triangle for a right-hand side, from the last variable to the first.
        let used = order.len();
        let solve = |right: &[f64]| {
            let mut solution = vec![0.0; used];
            for row in (0..used).rev() {
                let known: f64 = (row + 1..used)
                    .map(|column| upper[row][order[column]] * solution[column])
                    .compensated_sum();
                solution[row] = (right[row] - known) / upper[row][order[row]];
            }
            solution
        };

        let mut slopes = vec![0.0; count];
        for (variable, slope) in order.iter().zip(solve(&projections)) {
            slopes[*variable] = slope;
        }
        let mut slope_factors = vec![CompensatedSum::new(); count];
        let mut intercept_factor = CompensatedSum::new();
        intercept_factor.add(1.0 / n);
        for step in 0..used {
            let mut unit = vec![0.0; used];
            unit[step] = 1.0;
            let column = solve(&unit);
            let mut at_means = CompensatedSum::new();
            for (variable, value) in order.iter().zip(&column) {
                slope_factors[*variable].add(value * value);
                at_means.add(value * means[*variable]);
            }
            intercept_factor.add(at_means.total().powi(2));
        }

        let intercept = if constant {
            y_mean
                - slopes
                    .iter()
                    .zip(&means)
                    .map(|(m, x)| m * x)
                    .compensated_sum()
        } else {
            0.0
        };
        Regression {
            slopes,
            intercept,
            used,
            slope_factors: slope_factors.iter().map(CompensatedSum::total).collect(),
            intercept_factor: intercept_factor.total(),
        }
    }

    /// The value of the line at one observation.
    pub(crate) fn at(&self, observation: &[f64]) -> f64 {
        let mut value = CompensatedSum::new();
        value.add(self.intercept);
        for (slope, x) in self.slopes.iter().zip(observation) {
            value.add(slope * x);
        }
        value.total()
    }

    /// The standard error of each coefficient, given the variance of the residuals.
    pub(crate) fn slope_errors(&self, variance: f64) -> Vec<f64> {
        self.slope_factors
            .iter()
            .map(|factor| sqrt(factor * variance))
            .collect()
    }

    pub(crate) fn intercept_error(&self, variance: f64) -> f64 {
        sqrt(self.intercept_factor * variance)
    }
}
