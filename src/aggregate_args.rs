// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

//! How the aggregate functions (SUM, AVERAGE, MAX, MEDIAN, ...) read their arguments.
//!
//! Excel reads an aggregate's arguments in two ways:
//! - a **reference or array** (`A1:A9`, `{1,2}`, a spilled range): its numbers count, and its
//!   text, logical values and blanks are skipped;
//! - a **value** passed directly (a literal or a calculated value): numeric text converts,
//!   `TRUE` is 1, and other text is `#VALUE!`.
//!
//! In both, an error value is the result. `strict_type_conversion` changes one thing: text in a
//! reference, numbers stored as text included, is a `#VALUE!` instead of being skipped, so bad
//! data in a rate table is an error rather than a silently wrong total. Empty text (`""`, as
//! `IF(x, "", v)` leaves) is a blank either way.

use std::error::Error;

use crate::excel_error::{err_to_box, ExcelError};
use crate::value::Value;
use crate::value_format::ValueFormat;

type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;

/// The function reading the arguments, for messages, and whether it is strict.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ArgPolicy {
    pub name: &'static str,
    pub strict: bool,
    /// Error values are skipped rather than the result (AGGREGATE's options 2, 3, 6 and 7).
    pub skip_errors: bool,
    /// An empty argument (`PRODUCT(2,)`) adds nothing, where most functions count it as 0
    /// (`AVERAGE(1,)` is 0.5).
    pub skip_empty_argument: bool,
    /// The number, in the formula, of the first argument read (2 for NPV's values after the rate),
    /// so an error names the argument as Excel numbers it.
    pub first_argument: usize,
}

impl ArgPolicy {
    pub(crate) const fn new(name: &'static str, strict: bool) -> Self {
        ArgPolicy {
            name,
            strict,
            skip_errors: false,
            skip_empty_argument: false,
            first_argument: 1,
        }
    }

    /// Numbers the arguments from `first` (the values follow `first - 1` other arguments).
    pub(crate) const fn numbered_from(mut self, first: usize) -> Self {
        self.first_argument = first;
        self
    }

    pub(crate) const fn skipping_empty_arguments(self) -> Self {
        ArgPolicy {
            skip_empty_argument: true,
            ..self
        }
    }

    pub(crate) const fn skipping_errors(self, skip_errors: bool) -> Self {
        ArgPolicy {
            skip_errors,
            ..self
        }
    }
}

/// Whether `value` is read as a reference or array (its cells skip text) rather than a value.
pub(crate) fn is_reference(value: &Value) -> bool {
    matches!(
        value,
        Value::VecValue(_)
            | Value::OptionVecValue(_)
            | Value::AreaValue(_)
            | Value::OptionAreaValue(_)
    )
}

/// A number read from a cell: `NaN` is how the engine carries `#N/A`.
fn number(value: f64) -> Result<f64> {
    if value.is_nan() {
        Err(err_to_box(ExcelError::Na))
    } else {
        Ok(value)
    }
}

/// The number one cell of a reference contributes: `None` for what Excel skips.
///
/// `argument` and `cell` (both from 1) only go into the strict message.
pub(crate) fn ref_cell(
    cell: &Value,
    policy: &ArgPolicy,
    argument: usize,
    position: usize,
    value_format: &ValueFormat,
) -> Result<Option<f64>> {
    match cell {
        Value::F64(v) | Value::OptionF64(Some(v)) if policy.skip_errors && v.is_nan() => Ok(None),
        Value::Error(_) if policy.skip_errors => Ok(None),
        Value::F64(v) | Value::OptionF64(Some(v)) => number(*v).map(Some),
        Value::I32(v) | Value::OptionI32(Some(v)) => Ok(Some(f64::from(*v))),
        Value::ChronoDateTime(_)
        | Value::OptionChronoDateTime(Some(_))
        | Value::Time(_)
        | Value::OptionTime(Some(_)) => cell.f64(value_format).map(Some),
        Value::String(text) | Value::OptionString(Some(text)) => {
            if policy.strict && !text.is_empty() {
                Err(text_in_reference(policy, argument, position, text))
            } else {
                Ok(None)
            }
        }
        Value::Error(error) => Err(err_to_box(*error)),
        // A cell holding a one-cell area or list (what an IF over an IS function's result
        // gives) is that cell's value, as `.f64()` reads it.
        Value::AreaValue(rows) | Value::OptionAreaValue(Some(rows))
            if rows.len() == 1 && rows[0].len() == 1 =>
        {
            ref_cell(&rows[0][0], policy, argument, position, value_format)
        }
        Value::VecValue(cells) | Value::OptionVecValue(Some(cells)) if cells.len() == 1 => {
            ref_cell(&cells[0], policy, argument, position, value_format)
        }
        // Logical values and blanks are skipped.
        _ => Ok(None),
    }
}

/// The strict error for text in a reference.
fn text_in_reference(
    policy: &ArgPolicy,
    argument: usize,
    position: usize,
    text: &str,
) -> Box<dyn Error + Send + Sync> {
    format!(
        "#VALUE! {}: argument {argument}, cell {position} is the text \"{text}\" (strict type conversion reads no text in a range; correct the data, or turn strict type conversion off to skip it as Excel does)",
        policy.name
    )
    .into()
}

/// The number a value passed directly (a literal or a calculated value) contributes, as Excel
/// reads it: numeric text converts (`SUM(2,"12")` is 14), `TRUE` is 1, other text is `#VALUE!`,
/// and an error value is the result. Strict does not change it: Excel already gives an error
/// wherever a value cannot be read. The generated code passes each reference as one array, so a
/// value here is never a reference's cell.
pub(crate) fn scalar_arg(
    value: &Value,
    policy: &ArgPolicy,
    argument: usize,
    value_format: &ValueFormat,
) -> Result<Option<f64>> {
    match value {
        Value::Bool(b) | Value::OptionBool(Some(b)) => Ok(Some(if *b { 1.0 } else { 0.0 })),
        Value::None
        | Value::OptionF64(None)
        | Value::OptionI32(None)
        | Value::OptionString(None)
        | Value::OptionBool(None)
        | Value::OptionChronoDateTime(None)
        | Value::OptionTime(None) => Ok((!policy.skip_empty_argument).then_some(0.0)),
        Value::String(text) | Value::OptionString(Some(text)) => match value.f64(value_format) {
            Ok(number) => Ok(Some(number)),
            Err(_) => Err(format!(
                "#VALUE! {}: argument {argument} is the text \"{text}\", which is not a number",
                policy.name
            )
            .into()),
        },
        _ => ref_cell(value, policy, argument, 1, value_format),
    }
}

/// Every cell of `value`, nested lists included, with its position from 1; stops at the first
/// error `visit` returns.
fn walk<F>(value: &Value, position: &mut usize, visit: &mut F) -> Result<()>
where
    F: FnMut(&Value, usize) -> Result<()>,
{
    match value {
        Value::VecValue(cells) | Value::OptionVecValue(Some(cells)) => {
            for cell in cells {
                walk(cell, position, visit)?;
            }
            Ok(())
        }
        Value::AreaValue(rows) | Value::OptionAreaValue(Some(rows)) => {
            for cell in rows.iter().flatten() {
                walk(cell, position, visit)?;
            }
            Ok(())
        }
        Value::OptionVecValue(None) | Value::OptionAreaValue(None) => Ok(()),
        cell => {
            *position += 1;
            visit(cell, *position)
        }
    }
}

/// Calls `add` with each number of a reference argument, in order.
pub(crate) fn for_each_number_in_ref(
    reference: &Value,
    policy: &ArgPolicy,
    argument: usize,
    value_format: &ValueFormat,
    add: &mut impl FnMut(f64),
) -> Result<()> {
    let mut position = 0;
    walk(reference, &mut position, &mut |cell, position| {
        if let Some(number) = ref_cell(cell, policy, argument, position, value_format)? {
            add(number);
        }
        Ok(())
    })
}

/// Calls `add` with each number the arguments contribute, in order, as Excel reads them.
pub(crate) fn for_each_number(
    arguments: &[Value],
    policy: &ArgPolicy,
    value_format: &ValueFormat,
    mut add: impl FnMut(f64),
) -> Result<()> {
    for (index, argument) in arguments.iter().enumerate() {
        if is_reference(argument) {
            for_each_number_in_ref(
                argument,
                policy,
                index + policy.first_argument,
                value_format,
                &mut add,
            )?;
        } else if let Some(number) = scalar_arg(
            argument,
            policy,
            index + policy.first_argument,
            value_format,
        )? {
            add(number);
        }
    }
    Ok(())
}

/// The numbers the arguments contribute, in order.
pub(crate) fn collect_numbers(
    arguments: &[Value],
    policy: &ArgPolicy,
    value_format: &ValueFormat,
) -> Result<Vec<f64>> {
    let mut numbers = Vec::new();
    for_each_number(arguments, policy, value_format, |n| numbers.push(n))?;
    Ok(numbers)
}

/// The numbers of one array argument (LARGE's array, PERCENTILE's array, ...), read as a
/// reference whether or not it came as one.
pub(crate) fn collect_numbers_in_ref(
    array: &Value,
    policy: &ArgPolicy,
    value_format: &ValueFormat,
) -> Result<Vec<f64>> {
    let mut numbers = Vec::new();
    if is_reference(array) {
        for_each_number_in_ref(array, policy, 1, value_format, &mut |n| numbers.push(n))?;
    } else if let Some(number) = scalar_arg(array, policy, 1, value_format)? {
        numbers.push(number);
    }
    Ok(numbers)
}

/// The cells of `value`, nested lists and areas read cell by cell, in order.
fn cells_of<'a>(value: &'a Value, cells: &mut Vec<&'a Value>) {
    match value {
        Value::VecValue(list) | Value::OptionVecValue(Some(list)) => {
            list.iter().for_each(|cell| cells_of(cell, cells))
        }
        Value::AreaValue(rows) | Value::OptionAreaValue(Some(rows)) => {
            rows.iter().flatten().for_each(|cell| cells_of(cell, cells))
        }
        Value::OptionVecValue(None) | Value::OptionAreaValue(None) => {}
        cell => cells.push(cell),
    }
}

/// The number one position of a paired argument contributes: a reference's cell is read as
/// [`ref_cell`] reads it, a value given directly as [`scalar_arg`] does.
fn paired_cell(
    cell: &Value,
    from_reference: bool,
    policy: &ArgPolicy,
    argument: usize,
    position: usize,
    value_format: &ValueFormat,
) -> Result<Option<f64>> {
    if from_reference {
        ref_cell(cell, policy, argument, position, value_format)
    } else {
        scalar_arg(cell, policy, argument, value_format)
    }
}

/// The numbers of two array arguments read position by position (CORREL, SLOPE, COVAR,
/// SUMXMY2, PROB, CHITEST, ...), as Excel reads them: a position counts only when both cells
/// hold a number, so text, logical values and blanks in either drop the pair. Arrays with
/// different numbers of cells are `#N/A`; an error value in either is the result; text in a
/// reference is the strict error when strict. The arguments are numbered
/// `policy.first_argument` and the one after.
pub(crate) fn collect_number_pairs(
    x: &Value,
    y: &Value,
    policy: &ArgPolicy,
    value_format: &ValueFormat,
) -> Result<(Vec<f64>, Vec<f64>)> {
    let (mut x_cells, mut y_cells) = (Vec::new(), Vec::new());
    cells_of(x, &mut x_cells);
    cells_of(y, &mut y_cells);
    if x_cells.len() != y_cells.len() {
        return Err(format!(
            "#N/A {}: the arrays have different numbers of cells ({} and {})",
            policy.name,
            x_cells.len(),
            y_cells.len()
        )
        .into());
    }
    let (x_reference, y_reference) = (is_reference(x), is_reference(y));
    let (first, second) = (policy.first_argument, policy.first_argument + 1);
    let mut pairs = (
        Vec::with_capacity(x_cells.len()),
        Vec::with_capacity(y_cells.len()),
    );
    for (index, (x_cell, y_cell)) in x_cells.into_iter().zip(y_cells).enumerate() {
        let x_number = paired_cell(x_cell, x_reference, policy, first, index + 1, value_format)?;
        let y_number = paired_cell(y_cell, y_reference, policy, second, index + 1, value_format)?;
        if let (Some(x_number), Some(y_number)) = (x_number, y_number) {
            pairs.0.push(x_number);
            pairs.1.push(y_number);
        }
    }
    Ok(pairs)
}

/// The cells of two array arguments read position by position, as [`collect_number_pairs`]
/// reads them, but every position kept: `None` where a cell holds no number (text, a logical
/// value, a blank). For functions that treat the two sides differently (FORECAST.ETS drops a
/// point without a date but fills in a missing value).
pub(crate) fn collect_cell_pairs(
    x: &Value,
    y: &Value,
    policy: &ArgPolicy,
    value_format: &ValueFormat,
) -> Result<Vec<(Option<f64>, Option<f64>)>> {
    let (mut x_cells, mut y_cells) = (Vec::new(), Vec::new());
    cells_of(x, &mut x_cells);
    cells_of(y, &mut y_cells);
    if x_cells.len() != y_cells.len() {
        return Err(format!(
            "#N/A {}: the arrays have different numbers of cells ({} and {})",
            policy.name,
            x_cells.len(),
            y_cells.len()
        )
        .into());
    }
    let (x_reference, y_reference) = (is_reference(x), is_reference(y));
    let (first, second) = (policy.first_argument, policy.first_argument + 1);
    x_cells
        .into_iter()
        .zip(y_cells)
        .enumerate()
        .map(|(index, (x_cell, y_cell))| {
            Ok((
                paired_cell(x_cell, x_reference, policy, first, index + 1, value_format)?,
                paired_cell(y_cell, y_reference, policy, second, index + 1, value_format)?,
            ))
        })
        .collect()
}

/// The numbers of one SUMPRODUCT operand, position for position: text, logical values and
/// blanks are 0, as Excel reads them (text is an error when strict), and an error value is the
/// result.
pub(crate) fn sum_product_operand(
    operand: &Value,
    policy: &ArgPolicy,
    argument: usize,
    value_format: &ValueFormat,
) -> Result<Vec<f64>> {
    let mut numbers = Vec::new();
    let mut position = 0;
    walk(operand, &mut position, &mut |cell, position| {
        numbers.push(ref_cell(cell, policy, argument, position, value_format)?.unwrap_or(0.0));
        Ok(())
    })?;
    Ok(numbers)
}

/// The number one cell contributes to an "A" function (AVERAGEA, MAXA, STDEVA, ...), as Excel
/// reads it: text is 0, empty text too, `TRUE` 1 and `FALSE` 0; blanks are skipped; errors are the
/// result. Strict does not apply: counting text as 0 is what these functions are for.
fn a_cell(cell: &Value, value_format: &ValueFormat) -> Result<Option<f64>> {
    match cell {
        Value::Bool(b) | Value::OptionBool(Some(b)) => Ok(Some(if *b { 1.0 } else { 0.0 })),
        Value::String(_) | Value::OptionString(Some(_)) => Ok(Some(0.0)),
        _ => ref_cell(cell, &ArgPolicy::new("", false), 0, 0, value_format),
    }
}

/// The numbers the arguments contribute to an "A" function, in order.
pub(crate) fn collect_numbers_a(
    arguments: &[Value],
    name: &'static str,
    value_format: &ValueFormat,
) -> Result<Vec<f64>> {
    let mut numbers = Vec::new();
    for (index, argument) in arguments.iter().enumerate() {
        if !is_reference(argument) {
            // A value given directly is read as SUM reads one (`AVERAGEA("12")` is 12).
            if let Some(n) = scalar_arg(
                argument,
                &ArgPolicy::new(name, false),
                index + 1,
                value_format,
            )? {
                numbers.push(n);
            }
            continue;
        }
        let mut position = 0;
        walk(argument, &mut position, &mut |cell, _| {
            if let Some(n) = a_cell(cell, value_format)? {
                numbers.push(n);
            }
            Ok(())
        })?;
    }
    Ok(numbers)
}

/// The logical value one cell of a reference contributes to AND, OR or XOR: numbers count
/// (0 is FALSE), text and blanks are skipped (text is an error when strict), errors propagate.
fn ref_logical(
    cell: &Value,
    policy: &ArgPolicy,
    argument: usize,
    position: usize,
    value_format: &ValueFormat,
) -> Result<Option<bool>> {
    match cell {
        Value::Bool(b) | Value::OptionBool(Some(b)) => Ok(Some(*b)),
        Value::String(_)
        | Value::OptionString(Some(_))
        | Value::Error(_)
        | Value::F64(_)
        | Value::OptionF64(Some(_)) => {
            ref_cell(cell, policy, argument, position, value_format).map(|n| n.map(|n| n != 0.0))
        }
        Value::I32(v) | Value::OptionI32(Some(v)) => Ok(Some(*v != 0)),
        Value::ChronoDateTime(_)
        | Value::Time(_)
        | Value::OptionChronoDateTime(Some(_))
        | Value::OptionTime(Some(_)) => cell.bool(value_format).map(Some),
        _ => Ok(None),
    }
}

/// The logical value a value passed directly contributes: numbers count (0 is FALSE), the text
/// "TRUE" or "FALSE" converts (`AND("TRUE")` is TRUE), other text is `#VALUE!`, an empty argument
/// adds nothing, and an error value is the result.
fn scalar_logical(
    value: &Value,
    policy: &ArgPolicy,
    argument: usize,
    value_format: &ValueFormat,
) -> Result<Option<bool>> {
    match value {
        Value::String(text) | Value::OptionString(Some(text)) => match text.trim().to_ascii_uppercase().as_str() {
            "TRUE" => Ok(Some(true)),
            "FALSE" => Ok(Some(false)),
            _ => Err(format!("#VALUE! {}: argument {argument} is the text \"{text}\", which is not a logical value", policy.name).into()),
        },
        Value::None | Value::OptionBool(None) | Value::OptionF64(None) | Value::OptionI32(None) | Value::OptionString(None) => Ok(None),
        _ => ref_logical(value, policy, argument, 1, value_format),
    }
}

/// Calls `visit` with each logical value the arguments contribute (AND, OR, XOR), and returns
/// how many there were; Excel's `#VALUE!` when there are none.
pub(crate) fn for_each_logical(
    arguments: &[Value],
    policy: &ArgPolicy,
    value_format: &ValueFormat,
    mut visit: impl FnMut(bool),
) -> Result<usize> {
    let mut count = 0;
    for (index, argument) in arguments.iter().enumerate() {
        if !is_reference(argument) {
            if let Some(b) = scalar_logical(
                argument,
                policy,
                index + policy.first_argument,
                value_format,
            )? {
                count += 1;
                visit(b);
            }
            continue;
        }
        let mut position = 0;
        walk(argument, &mut position, &mut |cell, position| {
            if let Some(b) = ref_logical(
                cell,
                policy,
                index + policy.first_argument,
                position,
                value_format,
            )? {
                count += 1;
                visit(b);
            }
            Ok(())
        })?;
    }
    if count == 0 {
        return Err(format!("#VALUE! {}: no logical values to test", policy.name).into());
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fmt() -> ValueFormat {
        ValueFormat::default()
    }

    fn text(s: &str) -> Value {
        Value::String(s.to_string())
    }

    fn range(cells: Vec<Value>) -> Value {
        Value::VecValue(cells)
    }

    fn mixed() -> Value {
        range(vec![
            Value::F64(1.0),
            text("12"),
            Value::Bool(true),
            Value::None,
            text(""),
            text("Hello"),
            Value::I32(2),
        ])
    }

    #[test]
    fn a_reference_skips_text_logicals_and_blanks() {
        let numbers = collect_numbers(&[mixed()], &ArgPolicy::new("SUM", false), &fmt()).unwrap();
        assert_eq!(numbers, vec![1.0, 2.0]);
    }

    #[test]
    fn strict_makes_text_in_a_reference_an_error_naming_it() {
        let error = collect_numbers(
            &[Value::F64(5.0), mixed()],
            &ArgPolicy::new("SUM", true),
            &fmt(),
        )
        .unwrap_err();
        assert_eq!(ExcelError::from_err(error.as_ref()), ExcelError::Value);
        let message = error.to_string();
        assert!(
            message.contains("SUM: argument 2, cell 2 is the text \"12\""),
            "{message}"
        );
    }

    /// Excel: `SUM(2,"12")` is 14, `SUM(2,TRUE)` 3, `SUM(2,"Hello")` #VALUE!, in both modes.
    #[test]
    fn values_given_directly_follow_excel_in_both_modes() {
        for strict in [false, true] {
            let policy = ArgPolicy::new("SUM", strict);
            let numbers = collect_numbers(
                &[Value::F64(2.0), text("12"), Value::Bool(true)],
                &policy,
                &fmt(),
            )
            .unwrap();
            assert_eq!(numbers, vec![2.0, 12.0, 1.0]);
            let error =
                collect_numbers(&[Value::F64(2.0), text("Hello")], &policy, &fmt()).unwrap_err();
            assert_eq!(ExcelError::from_err(error.as_ref()), ExcelError::Value);
            assert!(
                error
                    .to_string()
                    .contains("argument 2 is the text \"Hello\""),
                "{error}"
            );
        }
    }

    /// Excel: an empty argument counts as 0 (`AVERAGE(1,)` is 0.5), except in PRODUCT.
    #[test]
    fn an_empty_argument_counts_as_zero_except_in_product() {
        let numbers = collect_numbers(
            &[Value::F64(1.0), Value::None],
            &ArgPolicy::new("AVERAGE", true),
            &fmt(),
        )
        .unwrap();
        assert_eq!(numbers, vec![1.0, 0.0]);
        let policy = ArgPolicy::new("PRODUCT", true).skipping_empty_arguments();
        let numbers = collect_numbers(&[Value::F64(2.0), Value::None], &policy, &fmt()).unwrap();
        assert_eq!(numbers, vec![2.0]);
    }

    #[test]
    fn empty_text_is_a_blank_even_when_strict() {
        let numbers = collect_numbers(
            &[range(vec![text(""), Value::F64(3.0)])],
            &ArgPolicy::new("SUM", true),
            &fmt(),
        )
        .unwrap();
        assert_eq!(numbers, vec![3.0]);
    }

    #[test]
    fn errors_in_a_reference_propagate_in_both_modes() {
        for strict in [false, true] {
            let policy = ArgPolicy::new("SUM", strict);
            let div0 = range(vec![Value::F64(1.0), Value::Error(ExcelError::Div0)]);
            let error = collect_numbers(&[div0], &policy, &fmt()).unwrap_err();
            assert_eq!(ExcelError::from_err(error.as_ref()), ExcelError::Div0);
            let na = range(vec![Value::F64(f64::NAN)]);
            let error = collect_numbers(&[na], &policy, &fmt()).unwrap_err();
            assert_eq!(ExcelError::from_err(error.as_ref()), ExcelError::Na);
        }
    }

    #[test]
    fn nested_lists_and_areas_are_read_cell_by_cell() {
        let area = Value::AreaValue(vec![
            vec![Value::F64(1.0), text("x")],
            vec![range(vec![Value::F64(2.0)]), Value::F64(3.0)],
        ]);
        let numbers = collect_numbers(&[area], &ArgPolicy::new("SUM", false), &fmt()).unwrap();
        assert_eq!(numbers, vec![1.0, 2.0, 3.0]);
    }

    #[test]
    fn a_functions_count_text_as_zero_and_logicals_as_numbers() {
        let numbers = collect_numbers_a(&[mixed()], "AVERAGEA", &fmt()).unwrap();
        assert_eq!(numbers, vec![1.0, 0.0, 1.0, 0.0, 0.0, 2.0]);
        let error = collect_numbers_a(
            &[range(vec![Value::Error(ExcelError::Ref)])],
            "AVERAGEA",
            &fmt(),
        )
        .unwrap_err();
        assert_eq!(ExcelError::from_err(error.as_ref()), ExcelError::Ref);
    }

    #[test]
    fn logicals_count_numbers_and_skip_text() {
        let mut seen = Vec::new();
        let count = for_each_logical(
            &[range(vec![
                Value::Bool(true),
                Value::F64(0.0),
                text("TRUE"),
                Value::None,
            ])],
            &ArgPolicy::new("AND", false),
            &fmt(),
            |b| seen.push(b),
        )
        .unwrap();
        assert_eq!((count, seen), (2, vec![true, false]));
    }

    /// Excel: with W = {1, "x", TRUE, blank, 3} as both arrays, CORREL reads the pairs (1, 1)
    /// and (3, 3).
    #[test]
    fn pairs_keep_only_positions_where_both_cells_are_numbers() {
        let w = range(vec![
            Value::F64(1.0),
            text("x"),
            Value::Bool(true),
            Value::None,
            Value::F64(3.0),
        ]);
        let v = range(vec![
            Value::F64(5.0),
            Value::F64(6.0),
            Value::F64(7.0),
            Value::F64(8.0),
            text(""),
        ]);
        let (x, y) =
            collect_number_pairs(&w, &w, &ArgPolicy::new("CORREL", false), &fmt()).unwrap();
        assert_eq!((x, y), (vec![1.0, 3.0], vec![1.0, 3.0]));
        let (x, y) =
            collect_number_pairs(&w, &v, &ArgPolicy::new("CORREL", false), &fmt()).unwrap();
        assert_eq!((x, y), (vec![1.0], vec![5.0]));
        // An area and a list of the same size pair cell by cell, row by row.
        let area = Value::AreaValue(vec![
            vec![Value::F64(1.0), Value::F64(2.0)],
            vec![text("a"), Value::F64(4.0)],
        ]);
        let list = range(vec![
            Value::F64(10.0),
            Value::None,
            Value::F64(30.0),
            Value::F64(40.0),
        ]);
        let (x, y) =
            collect_number_pairs(&area, &list, &ArgPolicy::new("SLOPE", false), &fmt()).unwrap();
        assert_eq!((x, y), (vec![1.0, 4.0], vec![10.0, 40.0]));
    }

    #[test]
    fn pairs_of_different_sizes_are_na() {
        let error = collect_number_pairs(
            &range(vec![Value::F64(1.0), Value::F64(2.0)]),
            &range(vec![Value::F64(1.0)]),
            &ArgPolicy::new("CORREL", false),
            &fmt(),
        )
        .unwrap_err();
        assert_eq!(ExcelError::from_err(error.as_ref()), ExcelError::Na);
    }

    #[test]
    fn pairs_propagate_errors_and_make_text_the_strict_error() {
        for strict in [false, true] {
            let policy = ArgPolicy::new("CORREL", strict);
            let x = range(vec![Value::F64(1.0), Value::None]);
            let y = range(vec![Value::F64(1.0), Value::Error(ExcelError::Div0)]);
            let error = collect_number_pairs(&x, &y, &policy, &fmt()).unwrap_err();
            assert_eq!(ExcelError::from_err(error.as_ref()), ExcelError::Div0);
        }
        let x = range(vec![Value::F64(1.0), Value::F64(2.0)]);
        let y = range(vec![Value::F64(1.0), text("x")]);
        let error = collect_number_pairs(
            &x,
            &y,
            &ArgPolicy::new("FORECAST", true).numbered_from(2),
            &fmt(),
        )
        .unwrap_err();
        assert_eq!(ExcelError::from_err(error.as_ref()), ExcelError::Value);
        assert!(
            error
                .to_string()
                .contains("FORECAST: argument 3, cell 2 is the text \"x\""),
            "{error}"
        );
        // Blanks, empty text and logical values are skipped when strict too.
        let y = range(vec![Value::Bool(false), text("")]);
        let (x, y) = collect_number_pairs(&x, &y, &ArgPolicy::new("CORREL", true), &fmt()).unwrap();
        assert!(x.is_empty() && y.is_empty());
    }

    #[test]
    fn logicals_with_none_to_test_are_a_value_error() {
        let error = for_each_logical(
            &[range(vec![text("Hello")])],
            &ArgPolicy::new("AND", false),
            &fmt(),
            |_| {},
        )
        .unwrap_err();
        assert_eq!(ExcelError::from_err(error.as_ref()), ExcelError::Value);
    }
}

#[cfg(test)]
mod one_cell_area_tests {
    use super::*;

    #[test]
    fn a_cell_holding_a_one_cell_area_or_list_is_its_value() {
        let format = ValueFormat::default();
        let policy = ArgPolicy::new("SUMIFS", true);
        let area = Value::AreaValue(vec![vec![Value::F64(5.0)]]);
        assert_eq!(ref_cell(&area, &policy, 1, 1, &format).unwrap(), Some(5.0));
        let list = Value::VecValue(vec![Value::I32(3)]);
        assert_eq!(ref_cell(&list, &policy, 1, 1, &format).unwrap(), Some(3.0));
        // A larger area in one cell is still skipped.
        let block = Value::AreaValue(vec![vec![Value::F64(1.0), Value::F64(2.0)]]);
        assert_eq!(ref_cell(&block, &policy, 1, 1, &format).unwrap(), None);
    }
}
