//! Timing of aggregates in the argument shapes the generated code passes, in both strict modes.
//! Ignored by default. Run with:
//! `cargo test --release --test perf_strict -- --ignored --nocapture`

use std::hint::black_box;
use std::time::Instant;

use codcel_calculation_engine::arithmetic_base::{max, sum};
use codcel_calculation_engine::statistical_base::{average, median};
use codcel_calculation_engine::value::Value;
use codcel_calculation_engine::value_format::ValueFormat;

fn time(name: &str, n: usize, mut f: impl FnMut()) {
    f();
    let start = Instant::now();
    let mut calls = 0u32;
    while start.elapsed().as_secs_f64() < 0.5 {
        f();
        calls += 1;
    }
    let per_call = start.elapsed().as_secs_f64() / f64::from(calls) * 1e6;
    println!("PERF {name:<34} n={n:<6} {per_call:>12.3} us/call");
}

/// A range argument as the generated code passes it: one `VecValue` holding the range's cells.
fn range(cells: Vec<Value>) -> Vec<Value> {
    vec![Value::VecValue(cells)]
}

#[test]
#[ignore]
fn perf_strict() {
    let vf = ValueFormat::default();
    for n in [10, 1_000, 10_000] {
        let nums: Vec<Value> = (0..n).map(|i| Value::F64(i as f64 * 1.5)).collect();
        let with_blanks: Vec<Value> = (0..n)
            .map(|i| {
                if i % 10 == 9 {
                    Value::None
                } else {
                    Value::F64(i as f64)
                }
            })
            .collect();
        let mixed: Vec<Value> = (0..n)
            .map(|i| match i % 10 {
                7 => Value::String(format!("item {i}")),
                9 => Value::None,
                _ => Value::F64(i as f64),
            })
            .collect();
        time("(clone of input only)", n, || {
            drop(black_box(range(nums.clone())))
        });
        for strict in [false, true] {
            let s = if strict { "strict" } else { "lenient" };
            time(&format!("SUM range numbers {s}"), n, || {
                drop(black_box(sum(range(nums.clone()), strict, &vf)))
            });
            time(&format!("SUM range with blanks {s}"), n, || {
                drop(black_box(sum(range(with_blanks.clone()), strict, &vf)))
            });
            time(&format!("AVERAGE range numbers {s}"), n, || {
                drop(black_box(average(range(nums.clone()), strict, &vf)))
            });
            time(&format!("MAX range numbers {s}"), n, || {
                drop(black_box(max(range(nums.clone()), strict, &vf)))
            });
            time(&format!("MEDIAN range numbers {s}"), n, || {
                drop(black_box(median(range(nums.clone()), strict, &vf)))
            });
        }
        time("SUM range mixed lenient", n, || {
            drop(black_box(sum(range(mixed.clone()), false, &vf)))
        });
        if n == 10 {
            for strict in [false, true] {
                let s = if strict { "strict" } else { "lenient" };
                time(&format!("SUM 10 scalars {s}"), n, || {
                    drop(black_box(sum(nums.clone(), strict, &vf)))
                });
            }
        }
    }
}
