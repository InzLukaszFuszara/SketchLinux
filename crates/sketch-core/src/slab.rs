// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: LGPL-3.0-or-later

//! Section slabs of the universal selection model (ROADMAP §3.4).

use glam::DVec3;
use serde::{Deserialize, Serialize};

use crate::frame::Frame;
use crate::pov::{Pov, PovError};

/// Where the slab lies relative to its mid-plane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SlabMode {
    /// `−D/2 ≤ δ ≤ D/2`.
    #[default]
    Centred,
    /// `0 ≤ δ ≤ D`.
    InFront,
}

/// A layer of space between two parallel planes oriented by a POV.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slab {
    /// Frame of the slab's reference plane.
    pub frame: Frame,
    /// Depth `D ≥ 0`.
    pub depth: f64,
    /// Centred or in front of the reference plane.
    pub mode: SlabMode,
}

impl SlabMode {
    /// Script name (`centred`, `in_front`).
    pub fn name(self) -> &'static str {
        match self {
            SlabMode::Centred => "centred",
            SlabMode::InFront => "in_front",
        }
    }

    /// Parses a script name (`centred`/`centered`, `in front`/`in_front`).
    pub fn parse(s: &str) -> Option<Self> {
        match s
            .trim()
            .to_ascii_lowercase()
            .replace([' ', '-'], "_")
            .as_str()
        {
            "centred" | "centered" | "center" | "centre" => Some(SlabMode::Centred),
            "in_front" | "front" => Some(SlabMode::InFront),
            _ => None,
        }
    }
}

impl Slab {
    /// Creates a slab.
    pub fn new(origin: DVec3, pov: Pov, depth: f64, mode: SlabMode) -> Result<Self, PovError> {
        Ok(Self {
            frame: Frame::new(origin, pov)?,
            depth: depth.max(0.0),
            mode,
        })
    }

    /// A slab whose reference plane is `frame` (the plane's own `U` and `W` are kept, so the
    /// slab can be drawn on it).
    pub fn from_frame(frame: Frame, depth: f64, mode: SlabMode) -> Self {
        Self {
            frame,
            depth: depth.max(0.0),
            mode,
        }
    }

    /// The interval of signed distances `[lo, hi]` the slab covers — `[MATH-4.1]`.
    pub fn range(&self) -> (f64, f64) {
        match self.mode {
            SlabMode::Centred => (-self.depth / 2.0, self.depth / 2.0),
            SlabMode::InFront => (0.0, self.depth),
        }
    }

    /// Signed distance `δ(x) = m · (x − o)` — `[MATH-4.1]`.
    pub fn signed_distance(&self, x: DVec3) -> f64 {
        self.frame.n.dot(x - self.frame.origin)
    }

    /// Whether a point lies inside the slab (boundaries included) — `[MATH-4.1]`.
    pub fn contains(&self, x: DVec3) -> bool {
        let d = self.signed_distance(x);
        let tol = 1e-9 * (1.0 + self.depth);
        match self.mode {
            SlabMode::Centred => d.abs() <= self.depth / 2.0 + tol,
            SlabMode::InFront => d >= -tol && d <= self.depth + tol,
        }
    }

    /// Crossing test for an element: some part of it lies in the slab — `[MATH-4.2]`. The
    /// signed distances of a connected element (an edge, a face, a body's surface) fill the
    /// interval between their least and greatest value at its vertices, so it reaches the slab
    /// exactly when that interval meets the slab's range.
    pub fn reached_by(&self, points: impl IntoIterator<Item = DVec3>) -> bool {
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for p in points {
            let d = self.signed_distance(p);
            lo = lo.min(d);
            hi = hi.max(d);
        }
        let (a, b) = self.range();
        let tol = 1e-9 * (1.0 + self.depth);
        lo <= hi && lo <= b + tol && hi >= a - tol
    }

    /// Window test for an element: all its vertices inside — `[MATH-4.2]`.
    pub fn contains_all(&self, points: &[DVec3]) -> bool {
        !points.is_empty() && points.iter().all(|p| self.contains(*p))
    }
}

#[cfg(test)]
mod checks;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn horizontal_slab_at_height_50() {
        let slab = Slab::new(
            DVec3::new(0.0, 0.0, 50.0),
            Pov::FLOOR_PLAN,
            4.0,
            SlabMode::Centred,
        )
        .unwrap();
        assert!(slab.contains(DVec3::new(3.0, -7.0, 48.0)));
        assert!(slab.contains(DVec3::new(0.0, 0.0, 52.0)));
        assert!(!slab.contains(DVec3::new(0.0, 0.0, 52.1)));
    }

    #[test]
    fn vertical_slab_is_a_band_on_the_floor_plan() {
        let slab = Slab::new(
            DVec3::new(20.0, 0.0, 0.0),
            Pov::RIGHT,
            5.0,
            SlabMode::Centred,
        )
        .unwrap();
        let selected: Vec<i32> = (0..50)
            .filter(|x| slab.contains(DVec3::new(f64::from(*x), 0.0, 0.0)))
            .collect();
        assert_eq!(selected, vec![18, 19, 20, 21, 22]);
    }

    #[test]
    fn in_front_mode() {
        let slab = Slab::new(DVec3::ZERO, Pov::FLOOR_PLAN, 10.0, SlabMode::InFront).unwrap();
        assert!(slab.contains(DVec3::new(0.0, 0.0, 10.0)));
        assert!(!slab.contains(DVec3::new(0.0, 0.0, -0.5)));
    }
}
