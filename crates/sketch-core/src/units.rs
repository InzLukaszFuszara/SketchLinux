// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: LGPL-3.0-or-later

//! Metric and US customary length units (ROADMAP §3.16). Model space is always millimetres;
//! units only affect input and display.

use serde::{Deserialize, Serialize};

/// A length unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Unit {
    /// Millimetre (default, metric).
    #[default]
    Millimetre,
    /// Centimetre (metric).
    Centimetre,
    /// Metre (metric).
    Metre,
    /// Inch (US), exactly 25.4 mm.
    Inch,
    /// Foot (US), exactly 304.8 mm; displayed as feet and inches.
    Foot,
}

/// Errors of length input.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UnitError {
    /// The text is not a length.
    #[error("Not a length")]
    NotALength,
}

impl Unit {
    /// All units in UI order.
    pub const ALL: [Unit; 5] = [
        Unit::Millimetre,
        Unit::Centimetre,
        Unit::Metre,
        Unit::Inch,
        Unit::Foot,
    ];

    /// Millimetres per unit — `[MATH-16.1]` (exact by definition: 1 in = 25.4 mm).
    pub fn mm_per_unit(self) -> f64 {
        match self {
            Unit::Millimetre => 1.0,
            Unit::Centimetre => 10.0,
            Unit::Metre => 1000.0,
            Unit::Inch => 25.4,
            Unit::Foot => 304.8,
        }
    }

    /// Symbol shown after values.
    pub fn symbol(self) -> &'static str {
        match self {
            Unit::Millimetre => "mm",
            Unit::Centimetre => "cm",
            Unit::Metre => "m",
            Unit::Inch => "in",
            Unit::Foot => "ft",
        }
    }

    /// Whether the unit belongs to the US customary system.
    pub fn is_us(self) -> bool {
        matches!(self, Unit::Inch | Unit::Foot)
    }

    /// Recognises a unit symbol or word (English and Polish).
    pub fn from_symbol(s: &str) -> Option<Unit> {
        Some(match s.trim().to_lowercase().as_str() {
            "mm" | "millimetre" | "millimeter" | "millimetres" | "millimeters" | "milimetr"
            | "milimetry" => Unit::Millimetre,
            "cm" | "centimetre" | "centimeter" | "centymetr" | "centymetry" => Unit::Centimetre,
            "m" | "metre" | "meter" | "metres" | "meters" | "metr" | "metry" => Unit::Metre,
            "in" | "\"" | "″" | "inch" | "inches" | "cal" | "cale" | "cali" => Unit::Inch,
            "ft" | "'" | "′" | "foot" | "feet" | "stopa" | "stopy" => Unit::Foot,
            _ => return None,
        })
    }

    /// Grid spacing that suits the unit system: 10 mm metric, 1 in US.
    pub fn grid_spacing_mm(self) -> f64 {
        if self.is_us() { 25.4 } else { 10.0 }
    }
}

/// Parses a length such as `25.4 mm`, `2,5 cm`, `1 1/2"`, `3' 6"`, `3 ft 6 in` or a bare
/// number in `default` units. Returns millimetres. Both `.` and `,` are decimal separators.
pub fn parse_length(text: &str, default: Unit) -> Result<f64, UnitError> {
    let text = text.trim();
    if text.is_empty() {
        return Err(UnitError::NotALength);
    }
    let (sign, body) = match text.strip_prefix('-') {
        Some(rest) => (-1.0, rest),
        None => (1.0, text),
    };
    let tokens = tokenize(body).ok_or(UnitError::NotALength)?;
    let mut total = 0.0;
    let mut pending: Option<f64> = None; // number waiting for its unit
    let mut any = false;
    let mut last_unit: Option<Unit> = None;
    for token in tokens {
        match token {
            Token::Number(n) => {
                // "1 1/2": a whole number followed by a fraction adds up.
                pending = Some(pending.map_or(n, |p| p + n));
            }
            Token::Unit(u) => {
                let value = pending.take().ok_or(UnitError::NotALength)?;
                total += value * u.mm_per_unit();
                last_unit = Some(u);
                any = true;
            }
        }
    }
    if let Some(value) = pending {
        // Trailing bare number: after feet it means inches (3' 6), otherwise the default unit.
        let unit = if last_unit == Some(Unit::Foot) {
            Unit::Inch
        } else {
            default
        };
        total += value * unit.mm_per_unit();
        any = true;
    }
    if !any || !total.is_finite() {
        return Err(UnitError::NotALength);
    }
    Ok(sign * total)
}

/// Like [`parse_length`], but `50 %` is a percent length of the scale of 100 % `scale` (mm)
/// — `[MATH-1.4]`.
pub fn parse_length_or_percent(text: &str, default: Unit, scale: f64) -> Result<f64, UnitError> {
    let Some(number) = text.trim().strip_suffix('%') else {
        return parse_length(text, default);
    };
    // A plain number or a fraction (`12,5`, `1/3`, `33 1/3`, `½`), without a unit.
    if number.chars().any(char::is_alphabetic) {
        return Err(UnitError::NotALength);
    }
    let q = parse_length(number, Unit::Millimetre)?;
    if !q.is_finite() {
        return Err(UnitError::NotALength);
    }
    crate::pov::percent_length(q, scale).map_err(|_| UnitError::NotALength)
}

enum Token {
    Number(f64),
    Unit(Unit),
}

/// The value of a single-character fraction such as `½` or `⅜`.
fn vulgar_fraction(c: char) -> Option<f64> {
    let (n, d) = match c {
        '½' => (1.0, 2.0),
        '⅓' => (1.0, 3.0),
        '⅔' => (2.0, 3.0),
        '¼' => (1.0, 4.0),
        '¾' => (3.0, 4.0),
        '⅕' => (1.0, 5.0),
        '⅖' => (2.0, 5.0),
        '⅗' => (3.0, 5.0),
        '⅘' => (4.0, 5.0),
        '⅙' => (1.0, 6.0),
        '⅚' => (5.0, 6.0),
        '⅛' => (1.0, 8.0),
        '⅜' => (3.0, 8.0),
        '⅝' => (5.0, 8.0),
        '⅞' => (7.0, 8.0),
        _ => return None,
    };
    Some(n / d)
}

fn tokenize(s: &str) -> Option<Vec<Token>> {
    let chars: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
        } else if let Some(value) = vulgar_fraction(c) {
            out.push(Token::Number(value));
            i += 1;
        } else if c.is_ascii_digit() || c == '.' || c == ',' {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_digit() || chars[i] == '.' || chars[i] == ',')
            {
                i += 1;
            }
            let num: String = chars[start..i]
                .iter()
                .map(|c| if *c == ',' { '.' } else { *c })
                .collect();
            let mut value: f64 = num.parse().ok()?;
            if i < chars.len() && chars[i] == '/' {
                i += 1;
                let s2 = i;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
                let den: f64 = chars[s2..i].iter().collect::<String>().parse().ok()?;
                if den == 0.0 {
                    return None;
                }
                value /= den;
            }
            out.push(Token::Number(value));
        } else if matches!(c, '"' | '\'' | '″' | '′') {
            out.push(Token::Unit(Unit::from_symbol(&c.to_string())?));
            i += 1;
        } else if c.is_alphabetic() {
            let start = i;
            while i < chars.len() && chars[i].is_alphabetic() {
                i += 1;
            }
            out.push(Token::Unit(Unit::from_symbol(
                &chars[start..i].iter().collect::<String>(),
            )?));
        } else {
            return None;
        }
    }
    Some(out)
}

/// Formats a number with up to `decimals` places, trailing zeros removed, `,` as decimal
/// separator when `decimal_comma` is set (Polish).
pub fn format_number(value: f64, decimals: usize, decimal_comma: bool) -> String {
    let mut s = format!("{value:.decimals$}");
    if s.contains('.') {
        s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    if s == "-0" {
        s = "0".into();
    }
    if decimal_comma {
        s.replace('.', ",")
    } else {
        s
    }
}

/// Formats a length given in millimetres in `unit`; feet are shown as feet and inches.
pub fn format_length(mm: f64, unit: Unit, decimals: usize, decimal_comma: bool) -> String {
    if unit == Unit::Foot {
        let sign = if mm < 0.0 { "-" } else { "" };
        let total_in = mm.abs() / Unit::Inch.mm_per_unit();
        let mut feet = (total_in / 12.0).floor();
        let mut inches = total_in - feet * 12.0;
        let scale = 10f64.powi(decimals as i32);
        inches = (inches * scale).round() / scale;
        if inches >= 12.0 {
            feet += 1.0;
            inches -= 12.0;
        }
        return format!(
            "{sign}{}' {}\"",
            feet,
            format_number(inches, decimals, decimal_comma)
        );
    }
    format!(
        "{} {}",
        format_number(mm / unit.mm_per_unit(), decimals, decimal_comma),
        unit.symbol()
    )
}

/// The unit angles are typed and shown in: degrees or radians. Angles are stored in degrees.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AngleUnit {
    /// Degrees (`°`), a full turn is 360.
    #[default]
    Degree,
    /// Radians (`rad`), a full turn is 2π.
    Radian,
}

impl AngleUnit {
    /// Both units, in the order the drop-downs offer them.
    pub const ALL: [AngleUnit; 2] = [AngleUnit::Degree, AngleUnit::Radian];

    /// The symbol shown after a value: `°` or `rad`.
    pub fn symbol(self) -> &'static str {
        match self {
            AngleUnit::Degree => "°",
            AngleUnit::Radian => "rad",
        }
    }

    /// The unit for a stored key or a typed symbol (`deg`, `°`, `rad`).
    pub fn from_symbol(s: &str) -> Option<Self> {
        match s.trim().to_lowercase().as_str() {
            "°" | "º" | "deg" | "degree" | "degrees" => Some(AngleUnit::Degree),
            "rad" | "radian" | "radians" => Some(AngleUnit::Radian),
            _ => None,
        }
    }

    /// Degrees in one of this unit.
    pub fn degrees_per_unit(self) -> f64 {
        match self {
            AngleUnit::Degree => 1.0,
            AngleUnit::Radian => 180.0 / std::f64::consts::PI,
        }
    }
}

/// An angle as typed, in degrees: a number in `unit`, or with its own unit (`45°`, `45 deg`,
/// `1,5 rad`); fractions such as `1/2 rad` are read too.
pub fn parse_angle_in(text: &str, unit: AngleUnit) -> Option<f64> {
    let t = text.trim();
    let (number, unit) = [
        "°", "º", "degrees", "degree", "deg", "radians", "radian", "rad",
    ]
    .iter()
    .find_map(|suffix| {
        t.strip_suffix(suffix)
            .map(|rest| (rest, AngleUnit::from_symbol(suffix).unwrap_or(unit)))
    })
    .unwrap_or((t, unit));
    if number.trim().is_empty() || number.chars().any(char::is_alphabetic) {
        return None;
    }
    let value = parse_length(number, Unit::Millimetre).ok()?;
    let degrees = value * unit.degrees_per_unit();
    degrees.is_finite().then_some(degrees)
}

/// An angle stored in degrees, shown in `unit` with its symbol: `45°`, `0,785 rad`.
pub fn format_angle(degrees: f64, unit: AngleUnit, decimals: usize, decimal_comma: bool) -> String {
    let value = degrees / unit.degrees_per_unit();
    match unit {
        AngleUnit::Degree => format!("{}°", format_number(value, decimals, decimal_comma)),
        AngleUnit::Radian => format!(
            "{} rad",
            format_number(value, decimals.max(4), decimal_comma)
        ),
    }
}

/// Three angles as typed, in degrees: `0; 45; 0`, `0°; 1 rad; 0` (each in `unit` unless it
/// carries its own).
pub fn parse_angles_in(text: &str, unit: AngleUnit) -> Option<[f64; 3]> {
    let sep = if text.contains(';') { ';' } else { ',' };
    let v: Vec<f64> = text
        .split(sep)
        .map(|p| parse_angle_in(p, unit))
        .collect::<Option<_>>()?;
    match v.as_slice() {
        [x, y, z] => Some([*x, *y, *z]),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angles_in_degrees_or_radians() {
        use std::f64::consts::PI;
        assert_eq!(parse_angle_in("45", AngleUnit::Degree), Some(45.0));
        assert_eq!(parse_angle_in("45°", AngleUnit::Radian), Some(45.0));
        let half_pi = parse_angle_in("1/2", AngleUnit::Radian).unwrap() * PI / 180.0;
        assert!((half_pi - 0.5).abs() < 1e-12);
        assert!(
            (parse_angle_in("3,14159265 rad", AngleUnit::Degree).unwrap() - 180.0).abs() < 1e-6
        );
        assert_eq!(parse_angle_in("-30 deg", AngleUnit::Radian), Some(-30.0));
        assert_eq!(parse_angle_in("rad", AngleUnit::Radian), None);
        assert_eq!(parse_angle_in("x°", AngleUnit::Degree), None);
        assert_eq!(format_angle(90.0, AngleUnit::Degree, 2, true), "90°");
        assert_eq!(format_angle(90.0, AngleUnit::Radian, 2, true), "1,5708 rad");
        assert_eq!(
            parse_angles_in("0; 90°; 0,5", AngleUnit::Radian).map(|a| a[1]),
            Some(90.0)
        );
        assert!(parse_angles_in("0; 90", AngleUnit::Degree).is_none());
        assert_eq!(AngleUnit::from_symbol("rad"), Some(AngleUnit::Radian));
    }

    #[test]
    fn percent_lengths_use_the_scale() {
        assert_eq!(
            parse_length_or_percent("50 %", Unit::Metre, 2000.0),
            Ok(1000.0)
        );
        assert_eq!(
            parse_length_or_percent("12,5%", Unit::Metre, 2000.0),
            Ok(250.0)
        );
        assert_eq!(
            parse_length_or_percent("2 m", Unit::Millimetre, 1.0),
            Ok(2000.0)
        );
        assert_eq!(
            parse_length_or_percent("1/4 %", Unit::Metre, 2000.0),
            Ok(5.0)
        );
        assert_eq!(
            parse_length_or_percent("½ m", Unit::Millimetre, 1.0),
            Ok(500.0)
        );
        assert!((parse_length("1 ¾\"", Unit::Millimetre).unwrap() - 44.45).abs() < 1e-9);
        assert!(parse_length_or_percent("1 m %", Unit::Metre, 2000.0).is_err());
        assert!(parse_length_or_percent("x %", Unit::Metre, 2000.0).is_err());
        assert!(parse_length_or_percent("50 %", Unit::Metre, 0.0).is_err());
    }

    #[test]
    fn parses_metric_and_us() {
        let cases = [
            ("25.4 mm", Unit::Millimetre, 25.4),
            ("1 in", Unit::Millimetre, 25.4),
            ("2,5 cm", Unit::Millimetre, 25.0),
            ("0.5 m", Unit::Millimetre, 500.0),
            ("3' 6\"", Unit::Foot, 1066.8),
            ("3 ft 6 in", Unit::Millimetre, 1066.8),
            ("3' 6", Unit::Millimetre, 1066.8),
            ("1 1/2\"", Unit::Inch, 38.1),
            ("12", Unit::Inch, 304.8),
            ("-4 mm", Unit::Inch, -4.0),
            ("5 cali", Unit::Millimetre, 127.0),
        ];
        for (text, unit, mm) in cases {
            match parse_length(text, unit) {
                Ok(v) => assert!((v - mm).abs() < 1e-9, "{text} → {v}"),
                Err(_) => assert!(mm.is_nan(), "{text} rejected"),
            }
        }
        assert_eq!(
            parse_length("abc", Unit::Millimetre),
            Err(UnitError::NotALength)
        );
        assert_eq!(
            parse_length("mm", Unit::Millimetre),
            Err(UnitError::NotALength)
        );
    }

    #[test]
    fn unit_systems_and_grid() {
        for u in Unit::ALL {
            assert_eq!(u.is_us(), matches!(u, Unit::Inch | Unit::Foot), "{u:?}");
            assert_eq!(u.grid_spacing_mm(), if u.is_us() { 25.4 } else { 10.0 });
        }
    }

    #[test]
    fn numbers_and_fractions_at_any_position() {
        assert!((parse_length("123.25 mm", Unit::Inch).unwrap() - 123.25).abs() < 1e-12);
        assert!((parse_length("3/4", Unit::Inch).unwrap() - 19.05).abs() < 1e-12);
        assert!((parse_length("10,5", Unit::Centimetre).unwrap() - 105.0).abs() < 1e-12);
        assert!((parse_length(".5 in", Unit::Millimetre).unwrap() - 12.7).abs() < 1e-12);
        assert!((parse_length(",5 cm", Unit::Millimetre).unwrap() - 5.0).abs() < 1e-12);
        assert_eq!(
            parse_length("1/0 in", Unit::Inch),
            Err(UnitError::NotALength)
        );
        assert_eq!(
            parse_length(&"9".repeat(400), Unit::Metre),
            Err(UnitError::NotALength)
        );
        assert_eq!(
            parse_length("2 + 3", Unit::Millimetre),
            Err(UnitError::NotALength)
        );
    }

    #[test]
    fn formats_metric_and_us() {
        assert_eq!(format_length(-1066.8, Unit::Foot, 2, false), "-3' 6\"");
        assert_eq!(format_length(0.0, Unit::Foot, 2, false), "0' 0\"");
        assert_eq!(format_length(-4.0, Unit::Millimetre, 2, true), "-4 mm");
        assert_eq!(format_length(1066.8, Unit::Foot, 2, false), "3' 6\"");
        assert_eq!(format_length(25.0, Unit::Centimetre, 2, true), "2,5 cm");
        assert_eq!(format_length(25.4, Unit::Inch, 3, false), "1 in");
        assert_eq!(format_length(1500.0, Unit::Metre, 3, false), "1.5 m");
        assert_eq!(format_length(304.79, Unit::Foot, 1, false), "1' 0\"");
    }
}
