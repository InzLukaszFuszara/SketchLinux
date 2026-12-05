// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: LGPL-3.0-or-later

//! Percent-offset vectors (ROADMAP §3.1, §3.2, §3.13).

use glam::DVec3;
use serde::{Deserialize, Serialize};

use crate::EPSILON;

/// Errors of percent-offset vectors.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum PovError {
    /// `v = x̂ + p/100` has (almost) zero length, so it defines no direction.
    #[error("The vector has zero length")]
    ZeroLength,
}

/// Errors of typed vectors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PovParseError {
    /// The text does not contain exactly three numbers.
    #[error("Enter three percentages, e.g. 0; 0; 100")]
    NotThreeNumbers,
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
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;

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
