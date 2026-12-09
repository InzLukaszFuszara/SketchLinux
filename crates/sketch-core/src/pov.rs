// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: LGPL-3.0-or-later

//! Percent-offset vectors (ROADMAP §3.1, §3.2, §3.13).

use glam::DVec3;
use serde::{Deserialize, Serialize};

use crate::EPSILON;
use crate::units::{Unit, parse_length};

/// Errors of percent-offset vectors.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum PovError {
    /// `v = x̂ + p/100` has (almost) zero length, so it defines no direction.
    #[error("The vector has zero length")]
    ZeroLength,
    /// The scale of 100 % is not a positive, finite length.
    #[error("The scale of 100 % must be a positive length, e.g. 100 mm")]
    Scale,
}

/// Errors of typed vectors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PovParseError {
    /// The text does not contain exactly three numbers.
    #[error("Enter three percentages, e.g. 0; 0; 100")]
    NotThreeNumbers,
    /// The scale part (`…; 2 m`, `100 % = 2 m`, `scale 2 m`) is not a positive length.
    #[error("The scale of 100 % must be a positive length, e.g. 100 mm")]
    Scale,
    /// The origin (`origin 0; 0; 3 m`) is not three lengths.
    #[error("Enter the origin as three lengths, e.g. origin 0; 0; 3 m")]
    Origin,
    /// The angles (`angles 0; 45; 0`) are not three numbers.
    #[error("Enter three angles in degrees, e.g. 0; 45; 0")]
    Angles,
    /// Frame coordinates (`u; w; n`) are not three lengths or percentages.
    #[error("Enter frame coordinates as u; w; n, e.g. 50 %; 0; 25 mm")]
    Coords,
}

/// Metre presets of the scale of 100 % in mm: 0.1 m, 1 m, 10 m and 100 m (ROADMAP §3.1).
pub const METRE_PRESETS: [f64; 4] = [100.0, 1_000.0, 10_000.0, 100_000.0];

/// The default scale of 100 %: 100 of the document's unit, in millimetres (ROADMAP §3.1).
pub fn default_scale(unit: Unit) -> f64 {
    100.0 * unit.mm_per_unit()
}

/// Accepts a scale of 100 % (mm) if it is positive and finite.
pub fn check_scale(scale: f64) -> Result<f64, PovError> {
    if scale.is_finite() && scale > 0.0 {
        Ok(scale)
    } else {
        Err(PovError::Scale)
    }
}

/// The step of a keyboard nudge of the plane origin or gizmo: 10 % of the scale of 100 %.
pub fn nudge_step(scale: f64) -> f64 {
    scale / 10.0
}

/// Percent length `ℓ(q, s) = s · q / 100` — `[MATH-1.4]`.
pub fn percent_length(q: f64, scale: f64) -> Result<f64, PovError> {
    Ok(check_scale(scale)? * q / 100.0)
}

/// What the user typed in the vector field or the Measurements box: a POV, a scale of 100 %
/// (mm), or both.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PovEntry {
    /// The three percentages, if given.
    pub pov: Option<Pov>,
    /// The scale of 100 % in mm, if given.
    pub scale: Option<f64>,
    /// A new origin in mm (`origin 0; 0; 3 m`), if given.
    pub origin: Option<DVec3>,
    /// Angles about the world axes in degrees (`angles 0; 45; 0`), if given `[MATH-2.9]`.
    pub angles: Option<DVec3>,
}

impl PovEntry {
    /// Parses `0; 0; 100`, `0; 0; 100; 2 m` (fourth value: the scale), `100 % = 2 m` or
    /// `scale 2 m`. Lengths without a unit are in `unit`.
    ///
    /// `origin 0; 0; 3 m` (also `o …`, `początek …`) sets only the plane's origin.
    pub fn parse(text: &str, unit: Unit) -> Result<Self, PovParseError> {
        let lowered = text.trim().to_lowercase();
        let none = Self {
            pov: None,
            scale: None,
            origin: None,
            angles: None,
        };
        if let Some(rest) = origin_only(&lowered) {
            return Ok(Self {
                origin: Some(parse_point(rest, unit).ok_or(PovParseError::Origin)?),
                ..none
            });
        }
        if let Some(rest) = angles_only(&lowered) {
            return Ok(Self {
                angles: Some(parse_angles(rest).ok_or(PovParseError::Angles)?),
                ..none
            });
        }
        if let Some(rest) = scale_only(&lowered) {
            return Ok(Self {
                scale: Some(parse_scale(rest, unit)?),
                ..none
            });
        }
        let parts: Vec<&str> = text.split(';').collect();
        if parts.len() == 4 {
            return Ok(Self {
                pov: Some(Pov::parse(&parts[..3].join(";"))?),
                scale: Some(parse_scale(parts[3], unit)?),
                ..none
            });
        }
        Ok(Self {
            pov: Some(Pov::parse(text)?),
            ..none
        })
    }
}

/// The text after `angles`, `kąty` or `a`, if the text sets only the angles.
fn angles_only(lowered: &str) -> Option<&str> {
    for word in ["angles", "angle", "kąty", "kąt", "a "] {
        if let Some(rest) = lowered.strip_prefix(word) {
            return Some(rest.trim_start_matches([' ', '=', ':']));
        }
    }
    None
}

/// Three angles in degrees as typed: `0; 45; 0`, `0°; 45°; 0°`, `x=0 y=45 z=0` or
/// `12,5; 0; 0` (separators as for [`Pov::parse`]) — the angles of `[MATH-2.9]`.
pub fn parse_angles(text: &str) -> Option<DVec3> {
    let p = Pov::parse(&text.replace(['°', 'º'], "")).ok()?;
    let a = DVec3::new(p.x, p.y, p.z);
    a.is_finite().then_some(a)
}

/// The text after `origin`, `początek` or `o`, if the text sets only the origin.
fn origin_only(lowered: &str) -> Option<&str> {
    for word in ["origin", "początek", "o "] {
        if let Some(rest) = lowered.strip_prefix(word) {
            return Some(rest.trim_start_matches([' ', '=', ':']));
        }
    }
    None
}

/// Three lengths separated by `;` (or `,` when there is no `;`), in `unit` unless they carry
/// their own: `0; 0; 3 m`, `1,5 m; 0; 0`.
pub fn parse_point(text: &str, unit: Unit) -> Option<DVec3> {
    let sep = if text.contains(';') { ';' } else { ',' };
    let v: Vec<f64> = text
        .split(sep)
        .map(|p| parse_length(p, unit).ok())
        .collect::<Option<_>>()?;
    match v.as_slice() {
        [x, y, z] => Some(DVec3::new(*x, *y, *z)),
        _ => None,
    }
}

/// The length after `scale`, `skala` or `100 % =`, if the text is a scale on its own.
fn scale_only(lowered: &str) -> Option<&str> {
    for word in ["scale", "skala"] {
        if let Some(rest) = lowered.strip_prefix(word) {
            return Some(rest.trim_start_matches([' ', '=', ':']));
        }
    }
    let rest = lowered.strip_prefix("100")?.trim_start();
    let rest = rest.strip_prefix('%')?.trim_start();
    Some(rest.strip_prefix('=')?.trim_start())
}

fn parse_scale(text: &str, unit: Unit) -> Result<f64, PovParseError> {
    let mm = parse_length(text, unit).map_err(|_| PovParseError::Scale)?;
    check_scale(mm).map_err(|_| PovParseError::Scale)
}

/// A percent-offset vector: percentages by which a direction is shifted away from the
/// default X axis. The zero POV is the floor plan.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub struct Pov {
    /// Offset of the X coordinate in percent.
    pub x: f64,
    /// Offset of the Y coordinate in percent.
    pub y: f64,
    /// Offset of the Z coordinate in percent.
    pub z: f64,
}

/// How a plane is tilted away from the floor plan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tilt {
    /// Angle between the plane and the floor plan in degrees (0–180).
    pub angle_deg: f64,
    /// Horizontal unit direction in which the plane rises, or `None` for horizontal or
    /// vertical planes where it is undefined.
    pub rising_towards: Option<glam::DVec2>,
}

impl Pov {
    /// The floor plan, the program's default plane.
    pub const FLOOR_PLAN: Pov = Pov::new(0.0, 0.0, 0.0);
    /// The vertical XZ plane facing −Y.
    pub const FRONT: Pov = Pov::new(-100.0, -100.0, 0.0);
    /// The vertical YZ plane facing +X.
    pub const RIGHT: Pov = Pov::new(-100.0, 0.0, -100.0);

    /// Creates a POV from percentages.
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    /// Parses a vector typed on the keyboard, e.g. `0; 0; 100`, `0 % 0 % 100 %`, `x=0 y=0 z=100`,
    /// `pov 0 0 100` or `12,5; 0; 0`. With `;` as separator `,` is a decimal separator (Polish);
    /// otherwise `,` and whitespace separate the three numbers.
    pub fn parse(text: &str) -> Result<Self, PovParseError> {
        let lowered = text.trim().to_lowercase();
        let body = lowered.strip_prefix("pov").unwrap_or(&lowered);
        let cleaned: String = body
            .chars()
            .map(|c| {
                if matches!(c, '%' | 'x' | 'y' | 'z' | '=' | ':' | '(' | ')' | '[' | ']') {
                    ' '
                } else {
                    c
                }
            })
            .collect();
        let parts: Vec<String> = if cleaned.contains(';') {
            cleaned
                .split(';')
                .map(|p| p.trim().replace(',', "."))
                .collect()
        } else {
            cleaned
                .split([',', ' ', '\t'])
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .map(String::from)
                .collect()
        };
        let numbers: Vec<f64> = parts
            .iter()
            .filter(|p| !p.is_empty())
            .map(|p| p.replace(' ', "").parse::<f64>())
            .collect::<Result<_, _>>()
            .map_err(|_| PovParseError::NotThreeNumbers)?;
        match numbers.as_slice() {
            [x, y, z] if numbers.iter().all(|n| n.is_finite()) => Ok(Self::new(*x, *y, *z)),
            _ => Err(PovParseError::NotThreeNumbers),
        }
    }

    /// `v = x̂ + p / 100` — `[MATH-1.1]`.
    pub fn raw_vector(&self) -> DVec3 {
        DVec3::new(1.0 + self.x / 100.0, self.y / 100.0, self.z / 100.0)
    }

    /// POV vector in the world `V(p, s) = s · (−p_z/100, p_y/100, 1 + pₓ/100)` — `[MATH-1.3]`.
    ///
    /// Its direction is the plane normal for every scale; its length gives percentages a
    /// length (`s` is the scale of 100 % in mm).
    pub fn vector(&self, scale: f64) -> Result<DVec3, PovError> {
        let s = check_scale(scale)?;
        Ok(s * DVec3::new(-self.z / 100.0, self.y / 100.0, 1.0 + self.x / 100.0))
    }

    /// Unit direction `n = v / |v|` — `[MATH-1.2]`.
    pub fn direction(&self) -> Result<DVec3, PovError> {
        let v = self.raw_vector();
        let len = v.length();
        if len < EPSILON || !len.is_finite() {
            return Err(PovError::ZeroLength);
        }
        Ok(v / len)
    }

    /// Plane normal `m = Q·n = (−n_z, n_y, n_x)` — `[MATH-2.1]`.
    pub fn plane_normal(&self) -> Result<DVec3, PovError> {
        let n = self.direction()?;
        Ok(DVec3::new(-n.z, n.y, n.x))
    }

    /// Canonical POV of a plane normal `m` — `[MATH-13.1]`.
    ///
    /// Returns offsets from the floor plan only (`pₓ = 0`) when the plane faces upwards enough
    /// (`n_x ≥ 1/2`), so picked geometry reads like the presets.
    pub fn canonical_from_normal(m: DVec3) -> Result<Self, PovError> {
        let len = m.length();
        if len < EPSILON || !len.is_finite() {
            return Err(PovError::ZeroLength);
        }
        let m = m / len;
        let n = DVec3::new(m.z, m.y, -m.x);
        let p = if n.x >= 0.5 {
            DVec3::new(0.0, n.y / n.x, n.z / n.x) * 100.0
        } else {
            DVec3::new(n.x - 1.0, n.y, n.z) * 100.0
        };
        Ok(Self::new(clean(p.x), clean(p.y), clean(p.z)))
    }

    /// Tilt of the plane defined by this POV relative to the floor plan.
    pub fn tilt(&self) -> Result<Tilt, PovError> {
        let m = self.plane_normal()?;
        let angle_deg = m.z.clamp(-1.0, 1.0).acos().to_degrees();
        let horizontal = glam::DVec2::new(-m.x, -m.y);
        let rising_towards = if m.z.abs() < 1e-9 || horizontal.length() < 1e-9 {
            None
        } else {
            Some(horizontal.normalize() * m.z.signum())
        };
        Ok(Tilt {
            angle_deg,
            rising_towards,
        })
    }
}

/// Removes `-0.0` and tiny rounding noise from displayed percentages.
fn clean(v: f64) -> f64 {
    let r = (v * 1e9).round() / 1e9;
    if r == 0.0 { 0.0 } else { r }
}

#[cfg(test)]
mod checks;

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;

    #[test]
    fn vector_has_the_length_of_the_scale_and_the_plane_direction() {
        let v = Pov::FLOOR_PLAN.vector(2000.0).unwrap();
        assert_abs_diff_eq!(v, DVec3::new(0.0, 0.0, 2000.0));
        let p = Pov::new(0.0, 0.0, 100.0);
        let v = p.vector(100.0).unwrap();
        assert_abs_diff_eq!(v, DVec3::new(-100.0, 0.0, 100.0));
        assert_abs_diff_eq!(v.normalize(), p.plane_normal().unwrap(), epsilon = 1e-12);
        for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(p.vector(bad), Err(PovError::Scale));
            assert_eq!(percent_length(50.0, bad), Err(PovError::Scale));
        }
        assert_eq!(percent_length(50.0, 2000.0), Ok(1000.0));
        assert_eq!(default_scale(Unit::Metre), 100_000.0);
    }

    #[test]
    fn parses_the_scale_in_the_measurements_box() {
        let e = PovEntry::parse("0; 0; 100; 2 m", Unit::Millimetre).unwrap();
        assert_eq!(e.pov, Some(Pov::new(0.0, 0.0, 100.0)));
        assert_eq!(e.scale, Some(2000.0));
        let e = PovEntry::parse("12,5; 0; 0; 2,5", Unit::Metre).unwrap();
        assert_eq!(e.pov, Some(Pov::new(12.5, 0.0, 0.0)));
        assert_eq!(e.scale, Some(2500.0));
        for text in [
            "100 % = 2 m",
            "100% =2m",
            "scale 2 m",
            "Scale: 2 m",
            "skala 2 m",
        ] {
            let e = PovEntry::parse(text, Unit::Millimetre).unwrap();
            assert_eq!((e.pov, e.scale), (None, Some(2000.0)), "{text}");
        }
        let e = PovEntry::parse("0 0 100", Unit::Millimetre).unwrap();
        assert_eq!(e.scale, None);
        let e = PovEntry::parse("origin 0; 0,5; 3 m", Unit::Metre).unwrap();
        assert_eq!(
            (e.pov, e.origin),
            (None, Some(DVec3::new(0.0, 500.0, 3000.0)))
        );
        assert_eq!(
            PovEntry::parse("początek 1, 2, 3", Unit::Millimetre)
                .unwrap()
                .origin,
            Some(DVec3::new(1.0, 2.0, 3.0))
        );
        assert_eq!(
            PovEntry::parse("origin 1; 2", Unit::Millimetre),
            Err(PovParseError::Origin)
        );
        for text in ["0; 0; 100; 0 m", "0; 0; 100; -2 m", "scale abc", "100 % ="] {
            assert_eq!(
                PovEntry::parse(text, Unit::Millimetre),
                Err(PovParseError::Scale),
                "{text}"
            );
        }
        assert_eq!(
            PovEntry::parse("0; 100", Unit::Millimetre),
            Err(PovParseError::NotThreeNumbers)
        );
    }

    #[test]
    fn parses_typed_vectors() {
        for text in [
            "0; 0; 100",
            "0 0 100",
            "0 %, 0 %, 100 %",
            "x=0 y=0 z=100",
            "pov 0 0 100",
            "(0, 0, 100)",
        ] {
            assert_eq!(Pov::parse(text), Ok(Pov::new(0.0, 0.0, 100.0)), "{text}");
        }
        assert_eq!(Pov::parse("12,5; -3; 0,25"), Ok(Pov::new(12.5, -3.0, 0.25)));
        assert_eq!(Pov::parse("-100; -100; 0"), Ok(Pov::FRONT));
        assert_eq!(Pov::parse("0; 100"), Err(PovParseError::NotThreeNumbers));
        assert_eq!(Pov::parse("a b c"), Err(PovParseError::NotThreeNumbers));
    }

    #[test]
    fn floor_plan_normal_is_z() {
        assert_abs_diff_eq!(Pov::FLOOR_PLAN.plane_normal().unwrap(), DVec3::Z);
    }

    #[test]
    fn roadmap_table_values() {
        let s = std::f64::consts::FRAC_1_SQRT_2;
        let cases = [
            (Pov::new(0.0, 0.0, 100.0), DVec3::new(-s, 0.0, s)),
            (Pov::new(0.0, 100.0, 0.0), DVec3::new(0.0, s, s)),
            (Pov::FRONT, DVec3::new(0.0, -1.0, 0.0)),
            (Pov::RIGHT, DVec3::new(1.0, 0.0, 0.0)),
        ];
        for (pov, expected) in cases {
            assert_abs_diff_eq!(pov.plane_normal().unwrap(), expected, epsilon = 1e-12);
        }
    }

    #[test]
    fn degenerate_pov_is_rejected() {
        assert_eq!(
            Pov::new(-100.0, 0.0, 0.0).direction(),
            Err(PovError::ZeroLength)
        );
    }

    #[test]
    fn canonical_matches_presets() {
        let s = std::f64::consts::FRAC_1_SQRT_2;
        assert_eq!(
            Pov::canonical_from_normal(DVec3::new(-s, 0.0, s)).unwrap(),
            Pov::new(0.0, 0.0, 100.0)
        );
        assert_eq!(
            Pov::canonical_from_normal(DVec3::new(0.0, -1.0, 0.0)).unwrap(),
            Pov::FRONT
        );
        assert_eq!(Pov::canonical_from_normal(DVec3::X).unwrap(), Pov::RIGHT);
        assert_eq!(
            Pov::canonical_from_normal(DVec3::Z).unwrap(),
            Pov::FLOOR_PLAN
        );
    }

    #[test]
    fn tilt_of_45_degree_slope_rises_towards_plus_x() {
        let tilt = Pov::new(0.0, 0.0, 100.0).tilt().unwrap();
        assert_abs_diff_eq!(tilt.angle_deg, 45.0, epsilon = 1e-9);
        assert_abs_diff_eq!(
            tilt.rising_towards.unwrap(),
            glam::DVec2::X,
            epsilon = 1e-12
        );
    }
}
