// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: LGPL-3.0-or-later

//! The POV frame shared by sketch planes, slabs, sculpting and modelling tools (ROADMAP §3.2–3.3).

use glam::{DMat3, DVec2, DVec3};

use crate::pov::{Pov, PovError};

/// Right-handed orthonormal frame `(o; U, W, N)` defined by an origin and a POV.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    /// Origin `o` in world coordinates.
    pub origin: DVec3,
    /// In-plane "right" axis `U = u`.
    pub u: DVec3,
    /// In-plane "up" axis `W = w`.
    pub w: DVec3,
    /// Plane normal `N = m`.
    pub n: DVec3,
    /// The POV the frame was built from.
    pub pov: Pov,
}

impl Frame {
    /// Builds the frame — `[MATH-2.2]`, `[MATH-3.1]`.
    ///
    /// `u = normalize(x̂ − (x̂·m) m)` (fallback `sign(m_x)·ŷ` when `m ∥ x̂`), `w = m × u`.
    pub fn new(origin: DVec3, pov: Pov) -> Result<Self, PovError> {
        let m = pov.plane_normal()?;
        let projected = DVec3::X - m * m.x;
        let u = if projected.length() < 1e-9 {
            DVec3::Y * m.x.signum()
        } else {
            projected.normalize()
        };
        let w = m.cross(u);
        Ok(Self {
            origin,
            u,
            w,
            n: m,
            pov,
        })
    }

    /// The floor plan through the world origin (zero POV, world axes).
    pub fn floor_plan() -> Self {
        Self::new(DVec3::ZERO, Pov::FLOOR_PLAN).expect("zero POV is valid")
    }

    /// Rotation matrix `F(p) = [u w m]`.
    pub fn matrix(&self) -> DMat3 {
        DMat3::from_cols(self.u, self.w, self.n)
    }

    /// Frame coordinates `(a, b, c)` → world: `o + a·u + b·w + c·m`.
    pub fn to_world(&self, local: DVec3) -> DVec3 {
        self.origin + self.matrix() * local
    }

    /// World → frame coordinates.
    pub fn to_local(&self, world: DVec3) -> DVec3 {
        self.matrix().transpose() * (world - self.origin)
    }

    /// Percent coordinates `(a, b, c)` → world: `o + (s / 100) · F(p) · (a, b, c)`, with
    /// `scale` the scale of 100 % in mm — `[MATH-1.4]`.
    pub fn percent_point(&self, abc: DVec3, scale: f64) -> Result<DVec3, PovError> {
        Ok(self.to_world(abc * crate::pov::percent_length(1.0, scale)?))
    }

    /// Plane point `(s, t)` → world: `o + s·u + t·w`.
    pub fn plane_point(&self, st: DVec2) -> DVec3 {
        self.to_world(st.extend(0.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;
    use proptest::prelude::*;

    #[test]
    fn percent_points_scale_the_frame() {
        let f = Frame::new(DVec3::new(1.0, 2.0, 3.0), Pov::FLOOR_PLAN).unwrap();
        let p = f
            .percent_point(DVec3::new(50.0, 0.0, 100.0), 2000.0)
            .unwrap();
        assert_abs_diff_eq!(p, DVec3::new(1001.0, 2.0, 2003.0));
        assert!(f.percent_point(DVec3::ONE, -1.0).is_err());
    }

    #[test]
    fn floor_plan_axes_are_world_axes() {
        let f = Frame::floor_plan();
        assert_eq!((f.u, f.w, f.n), (DVec3::X, DVec3::Y, DVec3::Z));
    }

    #[test]
    fn front_plane_w_points_up() {
        let f = Frame::new(DVec3::ZERO, Pov::FRONT).unwrap();
        assert_abs_diff_eq!(f.u, DVec3::X, epsilon = 1e-12);
        assert_abs_diff_eq!(f.w, DVec3::Z, epsilon = 1e-12);
    }

    #[test]
    fn right_plane_uses_fallback() {
        let f = Frame::new(DVec3::ZERO, Pov::RIGHT).unwrap();
        assert_abs_diff_eq!(f.u, DVec3::Y, epsilon = 1e-12);
        assert_abs_diff_eq!(f.w, DVec3::Z, epsilon = 1e-12);
    }

    proptest! {
        #[test]
        fn frame_is_right_handed_orthonormal(x in -500.0..500.0f64, y in -500.0..500.0f64, z in -500.0..500.0f64) {
            let pov = Pov::new(x, y, z);
            prop_assume!(pov.raw_vector().length() > 1e-6);
            let f = Frame::new(DVec3::ZERO, pov).unwrap();
            prop_assert!((f.u.length() - 1.0).abs() < 1e-9);
            prop_assert!((f.w.length() - 1.0).abs() < 1e-9);
            prop_assert!((f.n.length() - 1.0).abs() < 1e-9);
            prop_assert!(f.u.dot(f.w).abs() < 1e-9 && f.u.dot(f.n).abs() < 1e-9);
            prop_assert!((f.u.cross(f.w) - f.n).length() < 1e-9);
        }

        #[test]
        fn canonical_pov_round_trips_the_normal(x in -500.0..500.0f64, y in -500.0..500.0f64, z in -500.0..500.0f64) {
            let pov = Pov::new(x, y, z);
            prop_assume!(pov.raw_vector().length() > 1e-3);
            let m = pov.plane_normal().unwrap();
            let back = Pov::canonical_from_normal(m).unwrap().plane_normal().unwrap();
            prop_assert!((back - m).length() < 1e-7);
        }

        #[test]
        fn local_world_round_trip(a in -1e3..1e3f64, b in -1e3..1e3f64, c in -1e3..1e3f64, z in -300.0..300.0f64) {
            let f = Frame::new(DVec3::new(1.0, 2.0, 3.0), Pov::new(10.0, -20.0, z)).unwrap();
            let p = DVec3::new(a, b, c);
            prop_assert!((f.to_local(f.to_world(p)) - p).length() < 1e-8);
        }
    }
}
