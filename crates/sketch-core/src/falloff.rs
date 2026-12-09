// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: LGPL-3.0-or-later

//! Soft-selection falloff: sharp in the centre, soft at the edges (ROADMAP §3.8).

use glam::DVec3;
use serde::{Deserialize, Serialize};

use crate::Frame;

/// Falloff profile `f(τ)` with `f(0) = 0` and `f(1) = 1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Falloff {
    /// `3τ² − 2τ³` (default).
    #[default]
    Smoothstep,
    /// `(1 − cos πτ) / 2`.
    Cosine,
    /// Normalised Gaussian `(1 − e^(−4.5τ²)) / (1 − e^(−4.5))`.
    Gaussian,
    /// `τ` (cone).
    Linear,
    /// Full strength up to `r_out`, nothing beyond.
    Constant,
}

impl Falloff {
    /// Profile value `f(τ)` for `τ ∈ [0, 1]`.
    pub fn profile(self, tau: f64) -> f64 {
        let t = tau.clamp(0.0, 1.0);
        match self {
            Falloff::Smoothstep => t * t * (3.0 - 2.0 * t),
            Falloff::Cosine => (1.0 - (std::f64::consts::PI * t).cos()) / 2.0,
            Falloff::Gaussian => (1.0 - (-4.5 * t * t).exp()) / (1.0 - (-4.5f64).exp()),
            Falloff::Linear => t,
            Falloff::Constant => {
                if t < 1.0 {
                    0.0
                } else {
                    1.0
                }
            }
        }
    }

    /// Weight `w = 1 − f(clamp((d − r_in)/(r_out − r_in), 0, 1))` — `[MATH-8.1]`.
    ///
    /// Exactly 1 for `d ≤ r_in` (sharp centre) and exactly 0 for `d ≥ r_out`.
    pub fn weight(self, distance: f64, r_in: f64, r_out: f64) -> f64 {
        if distance <= r_in {
            return 1.0;
        }
        if distance >= r_out || r_out <= r_in {
            return if self == Falloff::Constant && distance <= r_out {
                1.0
            } else {
                0.0
            };
        }
        1.0 - self.profile((distance - r_in) / (r_out - r_in))
    }
}

/// Soft-selection distance `d = ‖Rᵀ(x − c)‖_A` — `[MATH-8.2]`.
///
/// `frame` carries the centre `c` (its origin) and the rotation `R = F(p)`; `radii` holds the
/// ellipsoid factors `A = (a_u, a_w, a_n)` along `U`, `W` and `N`, so
/// `d = √((x_u/a_u)² + (x_w/a_w)² + (x_n/a_n)²)` for the frame coordinates `(x_u, x_w, x_n)`.
/// `A = (1, 1, 1)` is the Euclidean distance. A factor that is not positive or not finite is
/// treated as 1.
pub fn soft_distance(frame: &Frame, radii: DVec3, x: DVec3) -> f64 {
    let fix = |a: f64| if a.is_finite() && a > 0.0 { a } else { 1.0 };
    let a = DVec3::new(fix(radii.x), fix(radii.y), fix(radii.z));
    (frame.to_local(x) / a).length()
}

/// A radius ring of the soft selection: the closed ellipse `d = r` in the `U`–`W` plane of
/// `frame` (`segments + 1` points, the last equal to the first), with semi-axes `r·a_u` and
/// `r·a_w`.
pub fn soft_ring(frame: &Frame, radii: DVec3, r: f64, segments: usize) -> Vec<DVec3> {
    let n = segments.max(3);
    (0..=n)
        .map(|i| {
            let t = std::f64::consts::TAU * (i % n) as f64 / n as f64;
            frame.to_world(DVec3::new(
                r * radii.x * t.cos(),
                r * radii.y * t.sin(),
                0.0,
            ))
        })
        .collect()
}

/// The radius a ring dragged to `point` gets: the soft distance of `point` projected onto
/// the `U`–`W` plane of `frame` (`[MATH-8.2]` without the `N` component).
pub fn ring_radius_at(frame: &Frame, radii: DVec3, point: DVec3) -> f64 {
    let local = frame.to_local(point);
    soft_distance(
        frame,
        radii,
        frame.to_world(DVec3::new(local.x, local.y, 0.0)),
    )
}

/// The radius a ring dragged along the pointer ray `origin + s·dir` gets: where the ray meets
/// the `U`–`W` plane of `frame`. `None` when the ray runs along the plane or points away.
pub fn ring_radius_on_ray(frame: &Frame, radii: DVec3, origin: DVec3, dir: DVec3) -> Option<f64> {
    let denom = dir.dot(frame.n);
    if denom.abs() < 1e-12 {
        return None;
    }
    let s = (frame.origin - origin).dot(frame.n) / denom;
    (s >= 0.0).then(|| ring_radius_at(frame, radii, origin + dir * s))
}

/// A radius ring where the section plane through `plane_point` (with `frame`'s normal) cuts
/// the soft-selection ellipsoid `d = r`: with the plane `h = (p − c)·N` from the centre, the
/// ellipse `(x_u/a_u)² + (x_w/a_w)² = r² − (h/a_n)²` on the plane — `[MATH-8.3]`. `None` when
/// the plane misses the ellipsoid.
pub fn soft_ring_in_plane(
    frame: &Frame,
    radii: DVec3,
    r: f64,
    plane_point: DVec3,
    segments: usize,
) -> Option<Vec<DVec3>> {
    let a_n = if radii.z.is_finite() && radii.z > 0.0 {
        radii.z
    } else {
        1.0
    };
    let h = (plane_point - frame.origin).dot(frame.n);
    let q = r * r - (h / a_n) * (h / a_n);
    if !(q > 0.0 && q.is_finite()) {
        return None;
    }
    let on_plane = Frame {
        origin: frame.origin + frame.n * h,
        ..*frame
    };
    Some(soft_ring(&on_plane, radii, q.sqrt(), segments))
}

/// The radius whose ring on the section plane through `plane_point` passes where the pointer
/// ray `origin + s·dir` meets that plane: the soft distance of that point (`[MATH-8.2]`,
/// `[MATH-8.3]`). `None` when the ray runs along the plane or points away from it.
pub fn ring_radius_in_plane(
    frame: &Frame,
    radii: DVec3,
    plane_point: DVec3,
    origin: DVec3,
    dir: DVec3,
) -> Option<f64> {
    let denom = dir.dot(frame.n);
    if denom.abs() < 1e-12 {
        return None;
    }
    let s = (plane_point - origin).dot(frame.n) / denom;
    (s >= 0.0).then(|| soft_distance(frame, radii, origin + dir * s))
}

#[cfg(test)]
mod checks;

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const ALL: [Falloff; 5] = [
        Falloff::Smoothstep,
        Falloff::Cosine,
        Falloff::Gaussian,
        Falloff::Linear,
        Falloff::Constant,
    ];

    #[test]
    fn endpoints() {
        for f in ALL {
            assert_eq!(f.profile(0.0), 0.0, "{f:?}");
            assert!((f.profile(1.0) - 1.0).abs() < 1e-12, "{f:?}");
            assert_eq!(f.weight(1.5, 2.0, 6.0), 1.0);
            assert_eq!(f.weight(7.0, 2.0, 6.0), 0.0);
        }
    }

    #[test]
    fn exact_values_between_the_radii() {
        // r_in = 2, r_out = 6: d = 4 is the middle, d = 3 a quarter of the way.
        assert!((Falloff::Linear.weight(4.0, 2.0, 6.0) - 0.5).abs() < 1e-15);
        assert!((Falloff::Linear.weight(3.0, 2.0, 6.0) - 0.75).abs() < 1e-15);
        assert!((Falloff::Smoothstep.weight(4.0, 2.0, 6.0) - 0.5).abs() < 1e-15);
        assert!((Falloff::Smoothstep.weight(3.0, 2.0, 6.0) - 0.84375).abs() < 1e-15);
        assert!((Falloff::Cosine.weight(4.0, 2.0, 6.0) - 0.5).abs() < 1e-15);
        assert!((Falloff::Linear.weight(5.0, 1.0, 9.0) - 0.5).abs() < 1e-15);
    }

    #[test]
    fn constant_profile_and_degenerate_radii() {
        assert_eq!(Falloff::Constant.weight(5.0, 2.0, 6.0), 1.0);
        assert_eq!(Falloff::Constant.weight(6.0, 2.0, 6.0), 1.0);
        assert_eq!(Falloff::Constant.weight(6.5, 2.0, 6.0), 0.0);
        assert_eq!(Falloff::Linear.weight(6.0, 2.0, 6.0), 0.0);
        // r_out ≤ r_in: a hard edge at r_in.
        assert_eq!(Falloff::Linear.weight(2.5, 3.0, 3.0), 1.0);
        assert_eq!(Falloff::Linear.weight(3.5, 3.0, 3.0), 0.0);
    }

    proptest! {
        #[test]
        fn weight_is_in_unit_interval_and_monotone(a in 0.0..10.0f64, b in 0.0..10.0f64) {
            let (d1, d2) = if a <= b { (a, b) } else { (b, a) };
            for f in ALL {
                let (w1, w2) = (f.weight(d1, 2.0, 6.0), f.weight(d2, 2.0, 6.0));
                prop_assert!((0.0..=1.0).contains(&w1));
                prop_assert!(w1 + 1e-12 >= w2);
            }
        }
    }
}
