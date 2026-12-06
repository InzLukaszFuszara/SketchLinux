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
    let q: f64 = number
        .trim()
        .replace(',', ".")
        .parse()
        .map_err(|_| UnitError::NotALength)?;
    if !q.is_finite() {
        return Err(UnitError::NotALength);
    }
    crate::pov::percent_length(q, scale).map_err(|_| UnitError::NotALength)
}

enum Token {
    Number(f64),
    Unit(Unit),
}

fn tokenize(s: &str) -> Option<Vec<Token>> {
    let chars: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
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

#[cfg(test)]
mod tests {
    use super::*;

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
