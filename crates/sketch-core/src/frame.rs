// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: LGPL-3.0-or-later

//! The POV frame shared by sketch planes, slabs, sculpting and modelling tools (ROADMAP §3.2–3.3).

use glam::{DMat3, DQuat, DVec2, DVec3, EulerRot};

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

    /// The frame of a sketch plane given by its origin and its angles about the world axes
    /// (degrees) — `[MATH-2.9]`: `R = R_z(γ) · R_y(β) · R_x(α)` turns the floor plan about
    /// `o`, first about X by `α`, then about Y by `β`, then about Z by `γ`;
    /// `U = R·x̂`, `W = R·ŷ`, `N = R·ẑ`. Zero angles give the floor plan's axes. `pov` is the
    /// canonical POV of `N` `[MATH-13.1]` (it keeps the normal, not the turn about it).
    pub fn from_angles(origin: DVec3, angles_deg: DVec3) -> Result<Self, PovError> {
        if !angles_deg.is_finite() {
            return Err(PovError::ZeroLength);
        }
        let r = DMat3::from_quat(angles_rotation(angles_deg));
        let n = r.z_axis;
        Ok(Self {
            origin,
            u: r.x_axis,
            w: r.y_axis,
            n,
            pov: Pov::canonical_from_normal(n)?,
        })
    }

    /// The angles about the world axes (degrees, each in `(−180°, 180°]`) that give this
    /// frame's axes — the inverse of [`Frame::from_angles`] `[MATH-2.9]`.
    pub fn angles(&self) -> DVec3 {
        let q = DQuat::from_mat3(&self.matrix()).normalize();
        let (z, y, x) = q.to_euler(EulerRot::ZYX);
        DVec3::new(x, y, z).map(|a| clean_angle(a.to_degrees()))
    }

    /// The frame turned by the shortest rotation that takes its normal to `normal` (a gizmo
    /// ring drag): `U` and `W` turn with it, so a plane keeps its turn about the normal.
    pub fn turned_to(&self, normal: DVec3) -> Result<Self, PovError> {
        let len = normal.length();
        if len < crate::EPSILON || !len.is_finite() {
            return Err(PovError::ZeroLength);
        }
        let q = DQuat::from_rotation_arc(self.n, normal / len);
        let n = (q * self.n).normalize();
        Ok(Self {
            origin: self.origin,
            u: (q * self.u).normalize(),
            w: (q * self.w).normalize(),
            n,
            pov: Pov::canonical_from_normal(n)?,
        })
    }

    /// The frame turned by `angle_deg` about `axis` through its origin: `U`, `W` and `N` turn
    /// together (a gizmo ring, `[MATH-3.3]`).
    pub fn rotated(&self, axis: DVec3, angle_deg: f64) -> Result<Self, PovError> {
        let a = axis.try_normalize().ok_or(PovError::ZeroLength)?;
        if !angle_deg.is_finite() {
            return Err(PovError::ZeroLength);
        }
        let q = DQuat::from_axis_angle(a, angle_deg.to_radians());
        let n = (q * self.n).normalize();
        Ok(Self {
            origin: self.origin,
            u: (q * self.u).normalize(),
            w: (q * self.w).normalize(),
            n,
            pov: Pov::canonical_from_normal(n)?,
        })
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

/// The rotation of `[MATH-2.9]`: `R = R_z(γ) · R_y(β) · R_x(α)` for angles `(α, β, γ)` in
/// degrees about the world X, Y and Z axes (applied in that order).
pub fn angles_rotation(angles_deg: DVec3) -> DQuat {
    let a = angles_deg * (std::f64::consts::PI / 180.0);
    DQuat::from_euler(EulerRot::ZYX, a.z, a.y, a.x)
}

/// An angle in degrees in `(−180°, 180°]`, with values within 1e-9 of a whole thousandth of a
/// degree rounded to it (so 90° reads 90, not 89.99999999999999).
fn clean_angle(a: f64) -> f64 {
    let mut a = a % 360.0;
    if a <= -180.0 {
        a += 360.0;
    } else if a > 180.0 {
        a -= 360.0;
    }
    let r = (a * 1000.0).round() / 1000.0;
    let r = if (a - r).abs() < 1e-9 { r } else { a };
    if r == 0.0 { 0.0 } else { r }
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

    #[test]
    fn angles_turn_the_floor_plan_about_the_world_axes() {
        let f = Frame::from_angles(DVec3::new(0.0, 0.0, 100.0), DVec3::ZERO).unwrap();
        assert_abs_diff_eq!(f.u, DVec3::X, epsilon = 1e-12);
        assert_abs_diff_eq!(f.w, DVec3::Y, epsilon = 1e-12);
        assert_abs_diff_eq!(f.n, DVec3::Z, epsilon = 1e-12);
        assert_eq!(f.pov, Pov::FLOOR_PLAN);
        assert_eq!(f.origin, DVec3::new(0.0, 0.0, 100.0));
        // 90° about X stands the plane up facing −Y: the front wall.
        let f = Frame::from_angles(DVec3::ZERO, DVec3::new(90.0, 0.0, 0.0)).unwrap();
        assert_abs_diff_eq!(f.u, DVec3::X, epsilon = 1e-12);
        assert_abs_diff_eq!(f.w, DVec3::Z, epsilon = 1e-12);
        assert_abs_diff_eq!(f.n, -DVec3::Y, epsilon = 1e-12);
        assert_eq!(f.angles(), DVec3::new(90.0, 0.0, 0.0));
        // X first, then Z: the wall turned to face +X.
        let f = Frame::from_angles(DVec3::ZERO, DVec3::new(90.0, 0.0, 90.0)).unwrap();
        assert_abs_diff_eq!(f.n, DVec3::X, epsilon = 1e-12);
        assert_abs_diff_eq!(f.u, DVec3::Y, epsilon = 1e-12);
        // A turn about Z alone keeps the normal and turns U.
        let f = Frame::from_angles(DVec3::ZERO, DVec3::new(0.0, 0.0, 30.0)).unwrap();
        assert_abs_diff_eq!(f.n, DVec3::Z, epsilon = 1e-12);
        assert_eq!(f.angles(), DVec3::new(0.0, 0.0, 30.0));
        assert!(Frame::from_angles(DVec3::ZERO, DVec3::new(f64::NAN, 0.0, 0.0)).is_err());
    }

    #[test]
    fn turning_a_frame_to_a_normal_keeps_its_turn() {
        let f = Frame::from_angles(DVec3::X, DVec3::new(0.0, 0.0, 30.0)).unwrap();
        let t = f.turned_to(-DVec3::Y * 2.0).unwrap();
        assert_abs_diff_eq!(t.n, -DVec3::Y, epsilon = 1e-12);
        assert_eq!(t.origin, DVec3::X);
        assert!((t.u.cross(t.w) - t.n).length() < 1e-12);
        // Turned about X by 90°: U (30° in the floor) rises towards +Z and keeps its X.
        let (sin, cos) = 30f64.to_radians().sin_cos();
        assert_abs_diff_eq!(t.u, DVec3::new(cos, 0.0, sin), epsilon = 1e-12);
        assert!(f.turned_to(DVec3::ZERO).is_err());
    }

    #[test]
    fn angles_read_back_in_the_half_open_range() {
        assert_eq!(clean_angle(-180.0), 180.0);
        assert_eq!(clean_angle(540.0), 180.0);
        assert_eq!(clean_angle(270.0), -90.0);
        assert_eq!(clean_angle(-0.0), 0.0);
        assert_eq!(clean_angle(89.999_999_999_999_99), 90.0);
        assert_eq!(clean_angle(12.345_6), 12.345_6);
    }

    proptest! {
        #[test]
        fn angles_round_trip_through_the_frame(x in -179.0..179.0f64, y in -89.0..89.0f64, z in -179.0..179.0f64) {
            let f = Frame::from_angles(DVec3::ZERO, DVec3::new(x, y, z)).unwrap();
            prop_assert!((f.u.cross(f.w) - f.n).length() < 1e-9);
            prop_assert!((f.pov.plane_normal().unwrap() - f.n).length() < 1e-7);
            let back = Frame::from_angles(DVec3::ZERO, f.angles()).unwrap();
            prop_assert!((back.matrix() - f.matrix()).abs_diff_eq(DMat3::ZERO, 1e-9));
        }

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
