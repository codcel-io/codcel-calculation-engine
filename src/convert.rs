// SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// This file is part of Codcel (https://codcel.io).
// See LICENSE-MIT and LICENSE-APACHE in the project root.

//! The units of `CONVERT`. The names, the sizes and which units take a prefix are Excel's. A few more
//! names (`tonne`, `us_gal`, `acre`, `knot`, `kph`) that Excel does not know are read as well.

use std::error::Error;

#[derive(Debug, PartialEq, Clone, Copy)]
enum Category {
    Mass,
    Distance,
    Time,
    Pressure,
    Force,
    Energy,
    Power,
    Magnetism,
    Temperature,
    Volume,
    Area,
    Speed,
    Information,
}

/// The prefixes that a unit takes.
#[derive(Debug, PartialEq, Clone, Copy)]
enum Prefixes {
    None,
    /// `km`, and for a square or cubic unit the power of its factor: a `km2` is 1,000,000 `m2`.
    Metric(i32),
    /// `kbyte` and `kibyte`.
    MetricAndBinary,
}

use Category::*;
use Prefixes::*;

/// Names of a unit, its category, its size in the category's base unit (gram, metre, second, pascal,
/// newton, joule, watt, tesla, litre, square metre, metre per second, bit) and its prefixes. The size
/// of a temperature is not used.
type Unit = (&'static [&'static str], Category, f64, Prefixes);

const UNITS: &[Unit] = &[
    (&["g"], Mass, 1.0, Metric(1)),
    (&["sg"], Mass, 14593.902937206363, None),
    (&["lbm"], Mass, 453.59237, None),
    (&["u"], Mass, 1.660538782e-24, Metric(1)),
    (&["ozm"], Mass, 28.349523125, None),
    (&["grain"], Mass, 0.06479891, None),
    (&["cwt", "shweight"], Mass, 45359.237, None),
    (&["uk_cwt", "lcwt", "hweight"], Mass, 50802.34544, None),
    (&["stone"], Mass, 6350.29318, None),
    (&["ton", "us_ton", "s_ton"], Mass, 907184.74, None),
    (&["uk_ton", "LTON", "brton"], Mass, 1016046.9088, None),
    (&["tonne", "m_ton"], Mass, 1e6, None),
    (&["m"], Distance, 1.0, Metric(1)),
    (&["mi"], Distance, 1609.344, None),
    (&["Nmi", "nmi"], Distance, 1852.0, None),
    (&["in"], Distance, 0.0254, None),
    (&["ft"], Distance, 0.3048, None),
    (&["yd"], Distance, 0.9144, None),
    (&["ang"], Distance, 1e-10, Metric(1)),
    (&["ell"], Distance, 1.143, None),
    (&["ly"], Distance, 9.4607304725808e15, Metric(1)),
    (&["parsec", "pc"], Distance, 30856775812815532.0, Metric(1)),
    (&["Picapt", "Pica"], Distance, 0.0254 / 72.0, None),
    (&["pica"], Distance, 0.0254 / 6.0, None),
    (&["survey_mi"], Distance, 1609.3472186944373, None),
    (&["yr"], Time, 31557600.0, None),
    (&["day", "d"], Time, 86400.0, None),
    (&["hr"], Time, 3600.0, None),
    (&["mn", "min"], Time, 60.0, None),
    (&["sec", "s"], Time, 1.0, Metric(1)),
    (&["Pa", "p", "pa"], Pressure, 1.0, Metric(1)),
    (&["atm", "at"], Pressure, 101325.0, Metric(1)),
    (&["mmHg"], Pressure, 133.322, Metric(1)),
    (&["psi"], Pressure, 6894.757293168362, None),
    (&["Torr"], Pressure, 101325.0 / 760.0, None),
    (&["N"], Force, 1.0, Metric(1)),
    (&["dyn", "dy", "dyne"], Force, 1e-5, Metric(1)),
    (&["lbf"], Force, 4.4482216152605, None),
    (&["pond"], Force, 0.00980665, Metric(1)),
    (&["J", "j"], Energy, 1.0, Metric(1)),
    (&["e", "erg"], Energy, 1e-7, Metric(1)),
    (&["c"], Energy, 4.184, Metric(1)),
    (&["cal"], Energy, 4.1868, Metric(1)),
    (&["eV", "ev"], Energy, 1.602176487e-19, Metric(1)),
    (&["HPh", "hh"], Energy, 2684519.537696173, None),
    (&["Wh", "wh"], Energy, 3600.0, Metric(1)),
    (&["flb"], Energy, 1.3558179483314, None),
    (&["BTU", "btu"], Energy, 1055.05585262, None),
    (&["HP", "h", "hp"], Power, 745.6998715822702, None),
    (&["PS"], Power, 735.49875, None),
    (&["W", "w"], Power, 1.0, Metric(1)),
    (&["T"], Magnetism, 1.0, Metric(1)),
    (&["ga"], Magnetism, 1e-4, Metric(1)),
    (&["C", "cel"], Temperature, 1.0, None),
    (&["F", "fah"], Temperature, 1.0, None),
    (&["K", "kel"], Temperature, 1.0, Metric(1)),
    (&["Rank", "rank"], Temperature, 1.0, None),
    (&["Reau"], Temperature, 1.0, None),
    (&["tsp"], Volume, 0.00492892159375, None),
    (&["tspm"], Volume, 0.005, None),
    (&["tbs"], Volume, 0.01478676478125, None),
    (&["oz"], Volume, 0.0295735295625, None),
    (&["cup"], Volume, 0.2365882365, None),
    (&["pt", "us_pt"], Volume, 0.473176473, None),
    (&["uk_pt"], Volume, 0.56826125, Metric(1)),
    (&["qt", "us_qt"], Volume, 0.946352946, None),
    (&["uk_qt"], Volume, 1.1365225, None),
    (&["gal", "us_gal"], Volume, 3.785411784, None),
    (&["uk_gal"], Volume, 4.54609, None),
    (&["l", "L", "lt"], Volume, 1.0, Metric(1)),
    (&["ang3"], Volume, 1e-27, Metric(3)),
    (&["barrel"], Volume, 158.987294928, None),
    (&["bushel"], Volume, 35.23907016688, None),
    (&["ft3"], Volume, 28.316846592, None),
    (&["in3"], Volume, 0.016387064, None),
    (&["ly3"], Volume, 8.467866646237152e50, None),
    (&["m3"], Volume, 1000.0, Metric(3)),
    (&["mi3"], Volume, 4168181825440.5796, None),
    (&["yd3"], Volume, 764.554857984, None),
    (&["Nmi3"], Volume, 6352182208000.0, None),
    (&["Picapt3", "Pica3"], Volume, 4.39039566186557e-8, None),
    (&["GRT", "regton"], Volume, 2831.6846592, None),
    (&["MTON"], Volume, 1132.67386368, None),
    (&["uk_acre", "acre"], Area, 4046.8564224, None),
    (&["us_acre"], Area, 4046.872609874252, None),
    (&["ang2"], Area, 1e-20, Metric(2)),
    (&["ar"], Area, 100.0, Metric(1)),
    (&["ft2"], Area, 0.09290304, None),
    (&["ha"], Area, 10000.0, None),
    (&["in2"], Area, 0.00064516, None),
    (&["ly2"], Area, 8.95054210748189e31, None),
    (&["m2"], Area, 1.0, Metric(2)),
    (&["Morgen"], Area, 2500.0, None),
    (&["mi2"], Area, 2589988.110336, None),
    (&["Nmi2"], Area, 3429904.0, None),
    (&["Picapt2", "Pica2"], Area, 1.2445216049382715e-7, None),
    (&["yd2"], Area, 0.83612736, None),
    (&["m/s", "m/sec"], Speed, 1.0, Metric(1)),
    (&["m/h", "m/hr"], Speed, 1.0 / 3600.0, Metric(1)),
    (&["mph"], Speed, 0.44704, Metric(1)),
    (&["kn", "knot"], Speed, 1852.0 / 3600.0, None),
    (&["admkn"], Speed, 0.5147733333333333, None),
    (&["kph"], Speed, 1000.0 / 3600.0, None),
    (&["bit"], Information, 1.0, MetricAndBinary),
    (&["byte"], Information, 8.0, MetricAndBinary),
];

const METRIC_PREFIXES: &[(&str, f64)] = &[
    ("da", 1e1),
    ("Y", 1e24),
    ("Z", 1e21),
    ("E", 1e18),
    ("P", 1e15),
    ("T", 1e12),
    ("G", 1e9),
    ("M", 1e6),
    ("k", 1e3),
    ("h", 1e2),
    ("e", 1e1),
    ("d", 1e-1),
    ("c", 1e-2),
    ("m", 1e-3),
    ("u", 1e-6),
    ("µ", 1e-6),
    ("n", 1e-9),
    ("p", 1e-12),
    ("f", 1e-15),
    ("a", 1e-18),
    ("z", 1e-21),
    ("y", 1e-24),
];

/// Each is 1,024 times the one before.
const BINARY_PREFIXES: &[(&str, i32)] = &[
    ("ki", 1),
    ("Ki", 1),
    ("Mi", 2),
    ("Gi", 3),
    ("Ti", 4),
    ("Pi", 5),
    ("Ei", 6),
    ("Zi", 7),
    ("Yi", 8),
];

fn unit_named(name: &str) -> Option<&'static Unit> {
    UNITS.iter().find(|(names, ..)| names.contains(&name))
}

/// The unit that `text` names, and the factor of its prefix. A whole name comes before one with a
/// prefix: `pt` is a pint, and `min` a minute.
fn parse(text: &str) -> Result<(&'static Unit, f64), Box<dyn Error + Send + Sync>> {
    // `m^2` is `m2`.
    let name = text.replace("^2", "2").replace("^3", "3");
    if let Some(unit) = unit_named(&name) {
        return Ok((unit, 1.0));
    }
    let prefixed = |prefix: &str| name.strip_prefix(prefix).and_then(unit_named);
    let binary = BINARY_PREFIXES.iter().find_map(|(prefix, power)| {
        let unit = prefixed(prefix).filter(|unit| unit.3 == MetricAndBinary)?;
        Some((unit, 1024_f64.powi(*power)))
    });
    let metric = || {
        METRIC_PREFIXES.iter().find_map(|(prefix, factor)| {
            let unit = prefixed(prefix)?;
            let factor = match unit.3 {
                Metric(1) | MetricAndBinary => *factor,
                // As text, so that the cube of 0.1 is 0.001.
                Metric(power) => format!("1e{}", factor.log10().round() as i32 * power)
                    .parse()
                    .ok()?,
                None => return Option::None,
            };
            Some((unit, factor))
        })
    };
    binary
        .or_else(metric)
        .ok_or_else(|| format!("#N/A CONVERT: Unit {text} is not supported").into())
}

pub(crate) fn convert_values(
    value: f64,
    from_unit: &str,
    to_unit: &str,
) -> Result<f64, Box<dyn Error + Send + Sync>> {
    let (from, from_prefix) = parse(from_unit)?;
    let (to, to_prefix) = parse(to_unit)?;
    if from.1 != to.1 {
        return Err(format!(
            "#N/A CONVERT: Cannot convert between different unit categories ({from_unit} and {to_unit})"
        )
        .into());
    }
    if from == to && from_prefix == to_prefix {
        return Ok(value);
    }
    if from.1 == Temperature {
        let converted = convert_temperature(value * from_prefix, from.0[0], to.0[0]);
        return Ok(converted / to_prefix);
    }
    Ok(value * from_prefix * from.2 / (to_prefix * to.2))
}

/// `value` in another unit of temperature, each by its first name.
fn convert_temperature(value: f64, from: &str, to: &str) -> f64 {
    match (from, to) {
        ("C", "F") => (value * 9.0 / 5.0) + 32.0,
        ("C", "K") => value + 273.15,
        ("C", "Rank") => (value + 273.15) * 9.0 / 5.0,
        ("C", "Reau") => value * 4.0 / 5.0,

        ("F", "C") => (value - 32.0) * 5.0 / 9.0,
        ("F", "K") => ((value - 32.0) * 5.0 / 9.0) + 273.15,
        ("F", "Rank") => value + 459.67,
        ("F", "Reau") => (value - 32.0) * 4.0 / 9.0,

        ("K", "C") => value - 273.15,
        ("K", "F") => ((value - 273.15) * 9.0 / 5.0) + 32.0,
        ("K", "Rank") => value * 9.0 / 5.0,
        ("K", "Reau") => (value - 273.15) * 4.0 / 5.0,

        ("Rank", "C") => (value * 5.0 / 9.0) - 273.15,
        ("Rank", "F") => value - 459.67,
        ("Rank", "K") => value * 5.0 / 9.0,
        ("Rank", "Reau") => (value * 5.0 / 9.0 - 273.15) * 4.0 / 5.0,

        ("Reau", "C") => value * 5.0 / 4.0,
        ("Reau", "F") => (value * 9.0 / 4.0) + 32.0,
        ("Reau", "K") => (value * 5.0 / 4.0) + 273.15,
        ("Reau", "Rank") => (value * 5.0 / 4.0 + 273.15) * 9.0 / 5.0,

        _ => value,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_name_is_one_unit() {
        let mut names: Vec<&str> = UNITS
            .iter()
            .flat_map(|(names, ..)| *names)
            .copied()
            .collect();
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), count);
    }

    #[test]
    fn units_have_the_sizes_of_excel() {
        // Excel's result of =CONVERT(1,from,to), to 15 digits.
        for (from, to, expected) in [
            ("yr", "day", 365.25),
            ("ton", "lbm", 2000.0),
            ("cwt", "lbm", 100.0),
            ("uk_cwt", "lbm", 112.0),
            ("pt", "l", 0.473176473),
            ("tspm", "l", 0.005),
            ("Pica", "m", 0.000352777777777778),
            ("pica", "m", 0.00423333333333333),
            ("Nmi2", "m2", 3429904.0),
            ("kK", "K", 1000.0),
            ("mK", "C", -273.149),
            ("Mm2", "m2", 1e12),
            ("dm3", "l", 1.0),
            ("eg", "g", 10.0),
            ("kg", "lbm", 2.20462262184878),
            ("kmph", "m/s", 447.04),
            ("kibyte", "byte", 1024.0),
            ("m^2", "ft^2", 10.7639104167097),
            ("BTU", "kWh", 0.000293071070172222),
        ] {
            let result = convert_values(1.0, from, to).unwrap();
            let difference = (result - expected).abs() / expected.abs();
            assert!(difference < 1e-14, "{from} to {to}: {result}");
        }
        for (from, to) in [
            ("kft", "m"),
            ("kC", "K"),
            ("kim", "m"),
            ("m", "sec"),
            ("m", "M"),
            ("", "m"),
        ] {
            assert!(convert_values(1.0, from, to).is_err(), "{from} to {to}");
        }
    }
}
