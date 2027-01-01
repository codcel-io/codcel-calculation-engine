// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

use crate::aggregate_args::{for_each_logical, ref_cell, ArgPolicy};
use crate::area::{is_array, is_several, map_args};
use crate::compensated_sum::CompensatedSum;
use crate::condition::Condition;
use crate::criterion::{readable_condition, Criterion};
use crate::excel_error::{err_to_box, ExcelError};
use crate::logical::codcel_and::codcel_and;
use crate::logical::codcel_or::codcel_or;
use crate::logical::codcel_xor::codcel_xor;
use crate::match_type_and_compare_macro::compare;
use crate::value::{flatten_value_to_partial_refs, flatten_value_to_partial_vec, Value};
use crate::value_format::ValueFormat;
use std::error::Error;

pub fn equals(
    input_lhs: Value,
    input_rhs: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    compare(&input_lhs, &input_rhs, &Condition::Equal, value_format)
}

pub fn not_equal(
    input_lhs: Value,
    input_rhs: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    compare(&input_lhs, &input_rhs, &Condition::NotEqual, value_format)
}

pub fn greater_than(
    input_lhs: Value,
    input_rhs: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    compare(
        &input_lhs,
        &input_rhs,
        &Condition::GreaterThan,
        value_format,
    )
}

pub fn less_than(
    input_lhs: Value,
    input_rhs: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    compare(&input_lhs, &input_rhs, &Condition::LessThan, value_format)
}

pub fn less_than_or_equal(
    input_lhs: Value,
    input_rhs: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    compare(
        &input_lhs,
        &input_rhs,
        &Condition::LessThanOrEqual,
        value_format,
    )
}

pub fn greater_than_or_equal(
    input_lhs: Value,
    input_rhs: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    compare(
        &input_lhs,
        &input_rhs,
        &Condition::GreaterThanOrEqual,
        value_format,
    )
}

pub fn logical_and(
    input_lhs: Value,
    input_rhs: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let input1 = input_lhs.to_single_value();
    let input2 = input_rhs.to_single_value();
    Ok(Value::Bool(
        input1.bool(value_format)? && input2.bool(value_format)?,
    ))
}

pub fn logical_or(
    input_lhs: Value,
    input_rhs: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let input1 = input_lhs.to_single_value();
    let input2 = input_rhs.to_single_value();
    Ok(Value::Bool(
        input1.bool(value_format)? || input2.bool(value_format)?,
    ))
}

pub fn xor(
    values: Vec<Value>,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let mut all_values = Vec::new();
    for_each_logical(
        &values,
        &ArgPolicy::new("XOR", strict_type_conversion),
        value_format,
        |b| all_values.push(b),
    )?;
    Ok(Value::Bool(codcel_xor(all_values)?))
}

pub fn and(
    values: Vec<Value>,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let mut all_values = Vec::new();
    for_each_logical(
        &values,
        &ArgPolicy::new("AND", strict_type_conversion),
        value_format,
        |b| all_values.push(b),
    )?;
    Ok(Value::Bool(codcel_and(all_values)?))
}

pub fn or(
    values: Vec<Value>,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let mut all_values = Vec::new();
    for_each_logical(
        &values,
        &ArgPolicy::new("OR", strict_type_conversion),
        value_format,
        |b| all_values.push(b),
    )?;
    Ok(Value::Bool(codcel_or(all_values)?))
}

pub fn count_if(
    values: Value,
    condition: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let condition = readable_condition(condition);
    // Several conditions give a result for each.
    if is_array(&condition) {
        return map_args([condition], |[condition]| {
            count_if(values.clone(), condition, value_format)
        });
    }
    // A range's cells are read where they are. Anything else becomes an area first, which is
    // also where a value that cannot be read fails, before the condition is read.
    let values = match values {
        Value::VecValue(_)
        | Value::OptionVecValue(Some(_))
        | Value::AreaValue(_)
        | Value::OptionAreaValue(Some(_)) => values,
        other => Value::AreaValue(other.area_of_value()?),
    };
    let condition_string = condition.string(value_format)?;

    // Parse the condition and the value to compare against
    // Excel conditional functions (AVERAGEIF, SUMIF, COUNTIF) are case-insensitive
    let criterion = Criterion::new(&condition_string, value_format);

    // Count the cells matching the condition
    let mut count = 0;
    values.for_each_cell(|cell| {
        if criterion.matches(cell, value_format) {
            count += 1;
        }
    })?;

    Ok(Value::I32(count))
}

pub fn average_if(
    values: Value,
    condition: Value,
    average_range_values: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let condition = readable_condition(condition);
    // Several conditions give a result for each.
    if is_array(&condition) {
        return map_args([condition], |[condition]| {
            average_if(
                values.clone(),
                condition,
                average_range_values.clone(),
                strict_type_conversion,
                value_format,
            )
        });
    }
    // Extract the area of values and the condition string
    let values_area = values.into_area_of_value()?;
    let condition_string = condition.string(value_format)?;

    // Parse the condition and the value to compare against
    // Excel conditional functions (AVERAGEIF, SUMIF, COUNTIF) are case-insensitive
    let criterion = Criterion::new(&condition_string, value_format);

    // Determine the averaging area: use the optional average_range if provided, otherwise use values_area
    let average_range_area = average_range_values.into_option_area_of_value()?;
    let average_area = average_range_area.as_ref().unwrap_or(&values_area);

    // Ensure the dimensions of the values_area and average_area match
    let is_in_order = is_same_cells_in_one_row(
        (values_area.len(), values_area.iter().map(Vec::len).sum()),
        (average_area.len(), average_area.iter().map(Vec::len).sum()),
    );
    if is_in_order {
        // Paired cell by cell below.
    } else if average_area.len() != values_area.len()
        || average_area
            .iter()
            .zip(values_area.iter())
            .any(|(average_row, values_row)| average_row.len() != values_row.len())
    {
        return Err(
            "AVERAGEIF: The dimensions of the average range do not match the values range.".into(),
        );
    }

    // Average the matched cells of the average range, read as a reference's cells are: only
    // matched cells count, so text in an unmatched row is never an error.
    let policy = ArgPolicy::new("AVERAGEIF", strict_type_conversion);
    let argument = if average_range_area.is_some() { 3 } else { 1 };
    let mut sum = CompensatedSum::new();
    let mut count = 0;
    let cells = values_area
        .iter()
        .flatten()
        .zip(average_area.iter().flatten());
    for (position, (value_cell, average_cell)) in cells.enumerate() {
        if criterion.matches(value_cell, value_format) {
            if let Some(n) = ref_cell(average_cell, &policy, argument, position + 1, value_format)?
            {
                sum.add(n);
                count += 1;
            }
        }
    }

    if count > 0 {
        Ok(Value::F64(sum.total() / count as f64))
    } else {
        // Excel: no number to average is #DIV/0!.
        Err(err_to_box(ExcelError::Div0))
    }
}

/// Whether two ranges, each as its (rows, cells), have as many cells and one of them is a single
/// row: a range can be given as the list of its cells, without its shape.
fn is_same_cells_in_one_row(values: (usize, usize), results: (usize, usize)) -> bool {
    values.1 == results.1 && (values.0 == 1 || results.0 == 1)
}

pub fn sum_ifs(
    sum_range_values: Value,
    criteria: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let criteria = criteria.into_vec_value()?;
    let criteria: Vec<&Value> = criteria.iter().collect();
    sum_ifs_ref(
        &sum_range_values,
        &criteria,
        strict_type_conversion,
        value_format,
    )
}

/// Whether a condition of the (range, condition) pairs is an array:
/// `SUMIFS(A1:A9,B1:B9,{"a","b"})`.
fn has_several_conditions<V: std::borrow::Borrow<Value>>(criteria: &[V]) -> bool {
    let mut conditions = criteria.iter().skip(1).step_by(2);
    conditions.any(|condition| is_several(condition.borrow()))
}

/// The result of `calculate` for each cell of the conditions, as for one condition of `COUNTIF`.
fn for_each_condition(
    criteria: &[&Value],
    calculate: impl Fn(&[&Value]) -> Result<Value, Box<dyn Error + Send + Sync>>,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let conditions = criteria.iter().skip(1).step_by(2);
    let conditions = conditions.map(|condition| (*condition).clone()).collect();
    crate::area::map_cells_and_errors(conditions, |conditions| {
        let conditions: Vec<Value> = conditions.into_iter().map(readable_condition).collect();
        let ranges = criteria.iter().step_by(2).copied();
        let pairs: Vec<&Value> = ranges
            .zip(&conditions)
            .flat_map(|(range, condition)| [range, condition])
            .collect();
        calculate(&pairs)
    })
}

fn pairs(criteria: &[&Value]) -> Value {
    Value::VecValue(criteria.iter().copied().cloned().collect())
}

/// [`sum_ifs`] reading its ranges where they are: `criteria` is the list of (range, condition)
/// pairs that `sum_ifs` takes as one value.
pub fn sum_ifs_ref(
    sum_range_values: &Value,
    criteria: &[&Value],
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    if has_several_conditions(criteria) {
        return for_each_condition(criteria, |criteria| {
            sum_ifs_ref(
                sum_range_values,
                criteria,
                strict_type_conversion,
                value_format,
            )
        });
    }
    let sum_range_values = flatten_value_to_partial_refs(sum_range_values);

    // The indexes of the cells that meet every criteria pair
    let common_indexes =
        process_criteria("SUMIFS", criteria, sum_range_values.len(), value_format)?;

    // Sum values at matching indexes, with compensation so long ranges do not drift
    let policy = ArgPolicy::new("SUMIFS", strict_type_conversion);
    let mut sum = CompensatedSum::new();
    for &idx in &common_indexes {
        if let Some(n) = matched_cell(&sum_range_values, idx, &policy, value_format)? {
            sum.add(n);
        }
    }

    Ok(Value::F64(sum.total()))
}

/// The number the matched cell `index` of an IFS function's sum, average, max or min range (its
/// first argument) contributes, read as a reference's cell is: text, logical values and blanks
/// are skipped (text is an error when strict), and an error value is the result. A cell beyond
/// the range adds nothing.
fn matched_cell<V: std::borrow::Borrow<Value>>(
    range: &[V],
    index: usize,
    policy: &ArgPolicy,
    value_format: &ValueFormat,
) -> Result<Option<f64>, Box<dyn Error + Send + Sync>> {
    match range.get(index) {
        Some(cell) => ref_cell(cell.borrow(), policy, 1, index + 1, value_format),
        None => Ok(None),
    }
}

/// `range`, when each of `others` has the same number of cells, and `cells` of them unless it is 0.
/// SUMIFS, COUNTIFS, AVERAGEIFS, MAXIFS and MINIFS are `#VALUE!` in Excel for ranges of different
/// sizes. They do not check it themselves: the caller knows which ranges are whole columns, which are
/// given without the blank cells after their last value.
pub fn same_size(
    cells: usize,
    range: Value,
    others: &[Value],
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let mut sizes = others
        .iter()
        .map(|other| other.count_cells(|_| true))
        .chain((cells > 0).then_some(cells));
    let first = sizes.next();
    if sizes.any(|size| Some(size) != first) {
        return Err(err_to_box(ExcelError::Value));
    }
    Ok(range)
}

/// The indexes, in ascending order, of the cells that meet every criteria pair.
///
/// The first range is tested in full; each later one only at the indexes that still match,
/// which gives the same indexes as testing every range in full and intersecting them. Every
/// pair's condition is still read, so a condition that cannot be read is an error even when no
/// index is left.
///
/// A range can have fewer cells than the others: whole columns (`A:A`) are given up to their sheet's
/// last value. The cells after it are blank. `cells` is the size of the range that is not a
/// criteria range (0 without one).
fn process_criteria(
    function_name: &str,
    criteria: &[&Value],
    cells: usize,
    value_format: &ValueFormat,
) -> Result<Vec<usize>, Box<dyn Error + Send + Sync>> {
    if criteria.is_empty() || !criteria.len().is_multiple_of(2) {
        return Err(format!("{function_name}: Criteria must be provided in pairs").into());
    }

    let mut matching: Option<Vec<usize>> = None;
    let cells = criteria
        .iter()
        .step_by(2)
        .map(|range| range.count_cells(|_| true))
        .fold(cells, usize::max);

    let mut criteria = criteria.iter();
    while let (Some(range), Some(condition)) = (criteria.next(), criteria.next()) {
        // The range is read where it is, not copied.
        let criteria_range = flatten_value_to_partial_refs(range);

        // Excel conditional functions are case-insensitive
        let condition_string = readable_condition((*condition).clone()).string(value_format)?;
        let criterion = Criterion::new(&condition_string, value_format);
        let past_the_end = criterion.matches(&Value::None, value_format);
        let meets = |index: usize| {
            criteria_range
                .get(index)
                .map_or(past_the_end, |cell| criterion.matches(cell, value_format))
        };

        matching = Some(match matching {
            None => (0..cells).filter(|&i| meets(i)).collect(),
            Some(indexes) => indexes.into_iter().filter(|&i| meets(i)).collect(),
        });
    }

    Ok(matching.unwrap_or_default())
}

pub fn average_ifs(
    average_range_values: Value,
    criteria: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let criteria = criteria.into_vec_value()?;
    if has_several_conditions(&criteria) {
        return for_each_condition(&criteria.iter().collect::<Vec<_>>(), |criteria| {
            average_ifs(
                average_range_values.clone(),
                pairs(criteria),
                strict_type_conversion,
                value_format,
            )
        });
    }
    let average_range_values = flatten_value_to_partial_vec(average_range_values);

    // The indexes of the cells that meet every criteria pair
    let common_indexes = process_criteria(
        "AVERAGEIFS",
        &criteria.iter().collect::<Vec<_>>(),
        average_range_values.len(),
        value_format,
    )?;

    let policy = ArgPolicy::new("AVERAGEIFS", strict_type_conversion);
    let mut sum = CompensatedSum::new();
    let mut count: usize = 0;
    for &idx in &common_indexes {
        if let Some(n) = matched_cell(&average_range_values, idx, &policy, value_format)? {
            sum.add(n);
            count += 1;
        }
    }
    if count == 0 {
        // Excel: no number to average is #DIV/0!.
        return Err(err_to_box(ExcelError::Div0));
    }
    Ok(Value::F64(sum.total() / count as f64))
}

pub fn count_ifs(
    criteria: Value,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let criteria = criteria.into_vec_value()?;
    if has_several_conditions(&criteria) {
        return for_each_condition(&criteria.iter().collect::<Vec<_>>(), |criteria| {
            count_ifs(pairs(criteria), value_format)
        });
    }

    // The indexes of the cells that meet every criteria pair
    let common_indexes = process_criteria(
        "COUNTIFS",
        &criteria.iter().collect::<Vec<_>>(),
        0,
        value_format,
    )?;

    // Count the matching indexes
    Ok(Value::I32(common_indexes.len() as i32))
}

pub fn max_ifs(
    max_range_values: Value,
    criteria: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let criteria = criteria.into_vec_value()?;
    if has_several_conditions(&criteria) {
        return for_each_condition(&criteria.iter().collect::<Vec<_>>(), |criteria| {
            max_ifs(
                max_range_values.clone(),
                pairs(criteria),
                strict_type_conversion,
                value_format,
            )
        });
    }
    let max_range_values = flatten_value_to_partial_vec(max_range_values);

    // The indexes of the cells that meet every criteria pair
    let common_indexes = process_criteria(
        "MAXIFS",
        &criteria.iter().collect::<Vec<_>>(),
        max_range_values.len(),
        value_format,
    )?;

    // As in Excel, no number among the matched cells gives 0.
    let policy = ArgPolicy::new("MAXIFS", strict_type_conversion);
    let mut result: Option<f64> = None;
    for &idx in &common_indexes {
        if let Some(n) = matched_cell(&max_range_values, idx, &policy, value_format)? {
            result = Some(result.map_or(n, |r| r.max(n)));
        }
    }
    Ok(Value::F64(result.unwrap_or(0.0)))
}

pub fn min_ifs(
    min_range_values: Value,
    criteria: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let criteria = criteria.into_vec_value()?;
    if has_several_conditions(&criteria) {
        return for_each_condition(&criteria.iter().collect::<Vec<_>>(), |criteria| {
            min_ifs(
                min_range_values.clone(),
                pairs(criteria),
                strict_type_conversion,
                value_format,
            )
        });
    }
    let min_range_values = flatten_value_to_partial_vec(min_range_values);

    // The indexes of the cells that meet every criteria pair
    let common_indexes = process_criteria(
        "MINIFS",
        &criteria.iter().collect::<Vec<_>>(),
        min_range_values.len(),
        value_format,
    )?;

    // As in Excel, no number among the matched cells gives 0.
    let policy = ArgPolicy::new("MINIFS", strict_type_conversion);
    let mut result: Option<f64> = None;
    for &idx in &common_indexes {
        if let Some(n) = matched_cell(&min_range_values, idx, &policy, value_format)? {
            result = Some(result.map_or(n, |r| r.min(n)));
        }
    }
    Ok(Value::F64(result.unwrap_or(0.0)))
}

pub fn sum_if(
    values: Value,
    condition: Value,
    sum_range_values: Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    sum_if_ref(
        &values,
        condition,
        &sum_range_values,
        strict_type_conversion,
        value_format,
    )
}

/// [`sum_if`] reading its ranges where they are.
pub fn sum_if_ref(
    values: &Value,
    condition: Value,
    sum_range_values: &Value,
    strict_type_conversion: bool,
    value_format: &ValueFormat,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let condition = readable_condition(condition);
    // Several conditions give a result for each.
    if is_array(&condition) {
        return map_args([condition], |[condition]| {
            sum_if_ref(
                values,
                condition,
                sum_range_values,
                strict_type_conversion,
                value_format,
            )
        });
    }
    // Extract the area of values and the condition string
    let values_area = values.area_ref()?;
    let condition_string = condition.string(value_format)?;

    // Parse the condition and the value to compare against
    // Excel conditional functions (AVERAGEIF, SUMIF, COUNTIF) are case-insensitive
    let criterion = Criterion::new(&condition_string, value_format);

    // Determine the summation area: use the optional sum_range if provided, otherwise use values_area
    let sum_range_area = sum_range_values.option_area_ref()?;
    let sum_area = sum_range_area.as_ref().unwrap_or(&values_area);

    // Ensure the dimensions of the values_area and sum_area match
    let is_in_order = is_same_cells_in_one_row(
        (
            values_area.len(),
            values_area.rows().map(|row| row.len()).sum(),
        ),
        (sum_area.len(), sum_area.rows().map(|row| row.len()).sum()),
    );
    if is_in_order {
        // Paired cell by cell below.
    } else if sum_area.len() != values_area.len()
        || sum_area
            .rows()
            .zip(values_area.rows())
            .any(|(sum_row, values_row)| sum_row.len() != values_row.len())
    {
        return Err("The dimensions of the sum range do not match the values range.".into());
    }

    // Sum the matched cells of the sum range, read as a reference's cells are: only matched cells
    // count, so text in an unmatched row is never an error.
    let policy = ArgPolicy::new("SUMIF", strict_type_conversion);
    let argument = if sum_range_area.is_some() { 3 } else { 1 };
    let mut sum = CompensatedSum::new();
    let cells = values_area
        .rows()
        .flat_map(|row| row.iter())
        .zip(sum_area.rows().flat_map(|row| row.iter()));
    for (position, (value_cell, sum_cell)) in cells.enumerate() {
        if criterion.matches(value_cell, value_format) {
            if let Some(n) = ref_cell(sum_cell, &policy, argument, position + 1, value_format)? {
                sum.add(n);
            }
        }
    }

    Ok(Value::F64(sum.total()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::{area_f64 as value_area_f64, str as value_str};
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

    /// A column of `count` cells each holding 1, as a range.
    fn ones_column(count: usize) -> Value {
        value_area_f64((0..count).map(|_| vec![1.0]).collect())
    }

    #[test]
    fn a_range_without_its_shape_is_paired_in_order() {
        let format = create_value_format();
        let list = || value_area_f64(vec![vec![1.0, 2.0, 3.0]]);
        let column = || value_area_f64(vec![vec![10.0], vec![20.0], vec![30.0]]);
        let total = sum_if_ref(&list(), value_str(">1"), &column(), false, &format);
        assert_eq!(total.unwrap().f64(&format).unwrap(), 50.0);
        let average = average_if(list(), value_str(">1"), column(), false, &format);
        assert_eq!(average.unwrap().f64(&format).unwrap(), 25.0);
        let shorter = value_area_f64(vec![vec![10.0], vec![20.0]]);
        assert!(sum_if_ref(&list(), value_str(">1"), &shorter, false, &format).is_err());
    }

    #[test]
    fn a_blank_cell_as_the_condition_is_zero() {
        // Excel, with 0, 1 and a blank cell: COUNTIF(A1:A3,Z1) is 1, and so is COUNTIF(A1:A3,"").
        let format = create_value_format();
        let cells = || {
            Value::VecValue(vec![
                Value::F64(0.0),
                Value::F64(1.0),
                Value::None,
                Value::None,
            ])
        };
        let count = |condition: Value| {
            count_if(cells(), condition, &format)
                .unwrap()
                .f64(&format)
                .unwrap()
        };
        for blank in [
            Value::None,
            Value::OptionF64(None),
            Value::OptionString(None),
        ] {
            assert_eq!(count(blank.clone()), 1.0);
            let counted = count_ifs(Value::VecValue(vec![cells(), blank]), &format).unwrap();
            assert_eq!(counted.f64(&format).unwrap(), 1.0);
        }
        assert_eq!(count(Value::String(String::new())), 2.0);
    }

    #[test]
    fn same_size_compares_the_number_of_cells() {
        let column = ones_column;
        assert!(same_size(0, column(3), &[column(3), column(3)]).is_ok());
        assert!(same_size(4, column(4), &[column(4)]).is_ok());
        // The range itself can have fewer cells than its size, at the end of a table.
        assert!(same_size(4, column(3), &[column(4)]).is_ok());
        for uneven in [
            same_size(0, column(3), &[column(3), column(4)]),
            same_size(4, column(4), &[column(5)]),
        ] {
            assert_eq!(
                ExcelError::from_err(uneven.unwrap_err().as_ref()),
                ExcelError::Value
            );
        }
    }

    #[test]
    fn cells_after_the_last_value_of_a_whole_column_are_blank() {
        let value_format = create_value_format();
        // =COUNTIFS(A:A,1,B:B,"") and =SUMIFS(A:A,B:B,""), with five rows in A and three in B
        let criteria = vec![
            ones_column(5),
            value_str("1"),
            ones_column(3),
            value_str(""),
        ];
        let count = count_ifs(Value::VecValue(criteria), &value_format).unwrap();
        assert_eq!(count.i32(&value_format).unwrap(), 2);
        let criteria = Value::VecValue(vec![ones_column(3), value_str("")]);
        let sum = sum_ifs(ones_column(5), criteria, false, &value_format).unwrap();
        assert_eq!(sum.f64(&value_format).unwrap(), 2.0);
    }

    #[test]
    fn test_sum_if_matches_all_cells() {
        let value_format = create_value_format();

        // =SUMIF(A1:A3,">0",B1:B3) in US format
        // =SUMIF(A1:A3;">0";B1:B3) in German format
        let result = sum_if(
            value_area_f64(vec![vec![1.0], vec![2.0], vec![3.0]]),
            value_str(">0"),
            value_area_f64(vec![vec![10.0], vec![20.0], vec![30.0]]),
            false,
            &value_format,
        )
        .unwrap();
        assert_eq!(result.f64(&value_format).unwrap(), 60.0);
    }

    #[test]
    fn test_sum_if_excludes_non_matching_cells() {
        let value_format = create_value_format();

        // =SUMIF(A1:A3,">1",B1:B3) in US format
        // =SUMIF(A1:A3;">1";B1:B3) in German format
        let result = sum_if(
            value_area_f64(vec![vec![1.0], vec![2.0], vec![3.0]]),
            value_str(">1"),
            value_area_f64(vec![vec![10.0], vec![20.0], vec![30.0]]),
            false,
            &value_format,
        )
        .unwrap();
        assert_eq!(result.f64(&value_format).unwrap(), 50.0);
    }

    #[test]
    fn test_sum_if_has_no_drift_over_long_range() {
        let value_format = create_value_format();

        // =SUMIF(A1:A10000,">0",B1:B10000) in US format
        // =SUMIF(A1:A10000;">0";B1:B10000) in German format
        let result = sum_if(
            ones_column(10_000),
            value_str(">0"),
            tenths_column(10_000),
            false,
            &value_format,
        )
        .unwrap();
        assert_eq!(result.f64(&value_format).unwrap(), 1000.0);
    }

    #[test]
    fn test_average_if_matches_all_cells() {
        let value_format = create_value_format();

        // =AVERAGEIF(A1:A3,">0",B1:B3) in US format
        // =AVERAGEIF(A1:A3;">0";B1:B3) in German format
        let result = average_if(
            value_area_f64(vec![vec![1.0], vec![2.0], vec![3.0]]),
            value_str(">0"),
            value_area_f64(vec![vec![10.0], vec![20.0], vec![30.0]]),
            false,
            &value_format,
        )
        .unwrap();
        assert_eq!(result.f64(&value_format).unwrap(), 20.0);
    }

    #[test]
    fn test_average_if_has_no_drift_over_long_range() {
        let value_format = create_value_format();

        // =AVERAGEIF(A1:A10000,">0",B1:B10000) in US format
        // =AVERAGEIF(A1:A10000;">0";B1:B10000) in German format
        let result = average_if(
            ones_column(10_000),
            value_str(">0"),
            tenths_column(10_000),
            false,
            &value_format,
        )
        .unwrap();
        assert_eq!(result.f64(&value_format).unwrap(), 0.1);
    }

    #[test]
    fn test_sum_ifs_matches_all_cells() {
        let value_format = create_value_format();

        // =SUMIFS(B1:B3,A1:A3,">0") in US format
        // =SUMIFS(B1:B3;A1:A3;">0") in German format
        let result = sum_ifs(
            value_area_f64(vec![vec![10.0], vec![20.0], vec![30.0]]),
            Value::VecValue(vec![
                value_area_f64(vec![vec![1.0], vec![2.0], vec![3.0]]),
                value_str(">0"),
            ]),
            false,
            &value_format,
        )
        .unwrap();
        assert_eq!(result.f64(&value_format).unwrap(), 60.0);
    }

    #[test]
    fn test_sum_ifs_has_no_drift_over_long_range() {
        let value_format = create_value_format();

        // =SUMIFS(B1:B10000,A1:A10000,">0") in US format
        // =SUMIFS(B1:B10000;A1:A10000;">0") in German format
        let result = sum_ifs(
            tenths_column(10_000),
            Value::VecValue(vec![ones_column(10_000), value_str(">0")]),
            false,
            &value_format,
        )
        .unwrap();
        assert_eq!(result.f64(&value_format).unwrap(), 1000.0);
    }

    #[test]
    fn test_average_ifs_has_no_drift_over_long_range() {
        let value_format = create_value_format();

        // =AVERAGEIFS(B1:B10000,A1:A10000,">0") in US format
        // =AVERAGEIFS(B1:B10000;A1:A10000;">0") in German format
        let result = average_ifs(
            tenths_column(10_000),
            Value::VecValue(vec![ones_column(10_000), value_str(">0")]),
            false,
            &value_format,
        )
        .unwrap();
        assert_eq!(result.f64(&value_format).unwrap(), 0.1);
    }

    #[test]
    fn maxifs_and_minifs_with_no_matching_cell_are_zero_like_excel() {
        let format = create_value_format();
        let range = value_area_f64(vec![vec![1.0], vec![5.0], vec![3.0]]);
        let no_match = || Value::VecValue(vec![range.clone(), value_str(">100")]);
        assert_eq!(
            max_ifs(range.clone(), no_match(), false, &format).unwrap(),
            Value::F64(0.0)
        );
        assert_eq!(
            min_ifs(range.clone(), no_match(), false, &format).unwrap(),
            Value::F64(0.0)
        );

        let some_match = || Value::VecValue(vec![range.clone(), value_str(">1")]);
        assert_eq!(
            max_ifs(range.clone(), some_match(), false, &format).unwrap(),
            Value::F64(5.0)
        );
        assert_eq!(
            min_ifs(range.clone(), some_match(), false, &format).unwrap(),
            Value::F64(3.0)
        );
    }
}

#[cfg(test)]
mod sum_ifs_one_cell_area_tests {
    use super::*;

    /// A sum range cell that holds a one-cell area (an IF over ISERROR gives one) is summed.
    #[test]
    fn sum_ifs_reads_a_one_cell_area_in_the_sum_range() {
        let format = ValueFormat::default();
        let sum_range = Value::AreaValue(vec![vec![
            Value::F64(1.0),
            Value::AreaValue(vec![vec![Value::F64(5.0)]]),
            Value::F64(7.0),
        ]]);
        let criteria_range = Value::AreaValue(vec![vec![
            Value::F64(1.0),
            Value::F64(2.0),
            Value::F64(3.0),
        ]]);
        let condition = Value::F64(2.0);
        let total = sum_ifs_ref(&sum_range, &[&criteria_range, &condition], true, &format).unwrap();
        assert_eq!(total, Value::F64(5.0));
    }
}
