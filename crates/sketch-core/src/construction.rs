// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: LGPL-3.0-or-later

//! Construction planes (ROADMAP §3.2 *Construction planes*) and the plane gizmo (§3.3).
//!
//! Every construction gives an origin and a unit normal; [`ConstructedPlane::pov`] converts the
//! normal to the canonical POV `[MATH-13.1]`, so a construction plane is edited like any other.

use glam::{DQuat, DVec3};

use crate::pov::{Pov, PovError};

/// Why a construction gives no plane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ConstructionError {
    /// Three points on one line (or two coinciding) span no plane.
    #[error("The three points lie on one line")]
    Collinear,
    /// The two points of a mid-plane coincide.
    #[error("The two points coincide")]
    Coincident,
    /// The faces of a mid-plane are not parallel.
    #[error("The faces are not parallel")]
    NotParallel,
    /// A face or edge has no direction (zero area or zero length).
    #[error("The element has no direction")]
    Degenerate,
    /// A coordinate, angle or distance is not finite.
    #[error("The coordinates must be finite numbers")]
    NotFinite,
}

impl ConstructionError {
    /// The English message id (translated by the UI).
    pub fn message_id(self) -> &'static str {
        match self {
            ConstructionError::Collinear => "The three points lie on one line",
            ConstructionError::Coincident => "The two points coincide",
            ConstructionError::NotParallel => "The faces are not parallel",
            ConstructionError::Degenerate => "The element has no direction",
            ConstructionError::NotFinite => "The coordinates must be finite numbers",
        }
    }
}

/// Below this length a cross product or direction counts as zero (relative to the inputs).
const TINY: f64 = 1e-9;

/// Origin and unit normal of a constructed plane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConstructedPlane {
    /// Origin `o`.
    pub origin: DVec3,
    /// Unit normal `m`.
    pub normal: DVec3,
}

impl ConstructedPlane {
    /// The canonical POV of the normal — `[MATH-13.1]`.
    pub fn pov(&self) -> Result<Pov, PovError> {
        Pov::canonical_from_normal(self.normal)
    }
}

fn finite(v: &[DVec3]) -> Result<(), ConstructionError> {
    if v.iter().all(|p| p.is_finite()) {
        Ok(())
    } else {
        Err(ConstructionError::NotFinite)
    }
}

fn unit(v: DVec3, scale: f64) -> Result<DVec3, ConstructionError> {
    let len = v.length();
    if len <= TINY * scale.max(1.0) || !len.is_finite() {
        Err(ConstructionError::Degenerate)
    } else {
        Ok(v / len)
    }
}

/// Plane through three points: `o = a`, `m = normalize((b − a) × (c − a))`
/// (counter-clockwise seen from the normal) — `[MATH-2.4]`.
pub fn three_points(a: DVec3, b: DVec3, c: DVec3) -> Result<ConstructedPlane, ConstructionError> {
    finite(&[a, b, c])?;
    let (ab, ac) = (b - a, c - a);
    let n = ab.cross(ac);
    if n.length() <= TINY * (ab.length() * ac.length()).max(TINY) {
        return Err(ConstructionError::Collinear);
    }
    Ok(ConstructedPlane {
        origin: a,
        normal: n.normalize(),
    })
}

/// Plane tangent to a face at a point: `o = p`, `m` = the face's unit (Newell) normal
/// — `[MATH-2.5]`.
pub fn tangent(face_normal: DVec3, point: DVec3) -> Result<ConstructedPlane, ConstructionError> {
    finite(&[face_normal, point])?;
    Ok(ConstructedPlane {
        origin: point,
        normal: unit(face_normal, 1.0)?,
    })
}

/// Plane at an angle to an edge `a → b`: the reference normal `m₀` (of a face along the edge)
/// turned about `e = normalize(b − a)` by `θ` (right hand, Rodrigues), through `a`:
/// `m = m₀ cos θ + (e × m₀) sin θ + e (e·m₀)(1 − cos θ)` — `[MATH-2.6]`.
pub fn angle_to_edge(
    a: DVec3,
    b: DVec3,
    reference_normal: DVec3,
    angle_deg: f64,
) -> Result<ConstructedPlane, ConstructionError> {
    finite(&[a, b, reference_normal])?;
    if !angle_deg.is_finite() {
        return Err(ConstructionError::NotFinite);
    }
    let e = unit(b - a, a.length().max(b.length()))?;
    let m0 = unit(reference_normal, 1.0)?;
    let (s, c) = angle_deg.to_radians().sin_cos();
    let m = m0 * c + e.cross(m0) * s + e * e.dot(m0) * (1.0 - c);
    Ok(ConstructedPlane {
        origin: a,
        normal: unit(m, 1.0)?,
    })
}

/// Mid-plane between two points: `o = (a + b) / 2`, `m = normalize(b − a)` — `[MATH-2.7]`.
pub fn mid_points(a: DVec3, b: DVec3) -> Result<ConstructedPlane, ConstructionError> {
    finite(&[a, b])?;
    let d = b - a;
    if d.length() <= TINY * a.length().max(b.length()).max(1.0) {
        return Err(ConstructionError::Coincident);
    }
    Ok(ConstructedPlane {
        origin: (a + b) / 2.0,
        normal: d.normalize(),
    })
}

/// Mid-plane between two parallel faces (points `p₁`, `p₂` on them, normals `n₁`, `n₂`):
/// `m = n₁`, `o = p₁ + ((p₂ − p₁)·m / 2) m`; refused unless `|n₁·n₂| ≥ 1 − 10⁻⁹`
/// — `[MATH-2.7]`.
pub fn mid_faces(
    p1: DVec3,
    n1: DVec3,
    p2: DVec3,
    n2: DVec3,
) -> Result<ConstructedPlane, ConstructionError> {
    finite(&[p1, n1, p2, n2])?;
    let (m, m2) = (unit(n1, 1.0)?, unit(n2, 1.0)?);
    if m.dot(m2).abs() < 1.0 - 1e-9 {
        return Err(ConstructionError::NotParallel);
    }
    Ok(ConstructedPlane {
        origin: p1 + m * ((p2 - p1).dot(m) / 2.0),
        normal: m,
    })
}

/// Plane offset by a signed distance `d` along the normal: `o' = o + d m` — `[MATH-2.8]`.
pub fn offset(
    origin: DVec3,
    normal: DVec3,
    distance: f64,
) -> Result<ConstructedPlane, ConstructionError> {
    finite(&[origin, normal])?;
    if !distance.is_finite() {
        return Err(ConstructionError::NotFinite);
    }
    let m = unit(normal, 1.0)?;
    Ok(ConstructedPlane {
        origin: origin + m * distance,
        normal: m,
    })
}

/// A pointer ray: origin and (not necessarily unit) direction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ray {
    /// Start of the ray (the eye, or the near plane for a parallel view).
    pub origin: DVec3,
    /// Direction.
    pub dir: DVec3,
}

/// Whether the ray runs along the axis (`1 − (a·d)²/(d·d) < 10⁻⁹`). `.cargo/mutants.toml`
/// skips `<` → `<=` here: `1 − y` with `y` near 1 is a multiple of 2⁻⁵³, never 10⁻⁹ itself.
fn runs_along_axis(denom: f64) -> bool {
    denom < 1e-9
}

/// Gizmo axis drag: the parameter `t` of the point on the axis line `o + t·a` (unit `a`)
/// closest to the pointer ray `r(s) = p + s·d`:
/// `t = ((p − o)·a − ((p − o)·d)(a·d)/(d·d)) / (1 − (a·d)²/(d·d))`; `None` when the ray runs
/// along the axis. Dragging moves the origin by `t(now) − t(press)` along the axis
/// — `[MATH-3.2]`.
pub fn axis_parameter(origin: DVec3, axis: DVec3, ray: Ray) -> Option<f64> {
    let a = axis.try_normalize()?;
    let dd = ray.dir.length_squared();
    if dd < 1e-24 {
        return None;
    }
    let w = ray.origin - origin;
    let ad = a.dot(ray.dir);
    let denom = 1.0 - ad * ad / dd;
    if runs_along_axis(denom) {
        return None;
    }
    let t = (w.dot(a) - w.dot(ray.dir) * ad / dd) / denom;
    t.is_finite().then_some(t)
}

/// Gizmo ring drag: the signed angle (degrees) by which the ring about the unit `axis` through
/// `o` turns from the press ray to the current ray. Both rays meet the ring's plane
/// (`(x − o)·axis = 0`) at `x₀`, `x₁`; the angle is `atan2(axis·(v₀ × v₁), v₀·v₁)` with
/// `vᵢ = xᵢ − o` — `[MATH-3.3]`. `None` when a ray is parallel to the ring's plane or hits
/// its centre.
pub fn ring_angle(origin: DVec3, axis: DVec3, press: Ray, now: Ray) -> Option<f64> {
    let a = axis.try_normalize()?;
    let hit = |r: Ray| {
        let den = r.dir.dot(a);
        if den.abs() < 1e-12 {
            return None;
        }
        let s = (origin - r.origin).dot(a) / den;
        let v = r.origin + r.dir * s - origin;
        (v.length() > 1e-12).then_some(v)
    };
    let (v0, v1) = (hit(press)?, hit(now)?);
    Some(a.dot(v0.cross(v1)).atan2(v0.dot(v1)).to_degrees())
}

/// The normal after turning the plane by `angle_deg` about one of its in-plane axes.
pub fn tilt_normal(normal: DVec3, axis: DVec3, angle_deg: f64) -> DVec3 {
    DQuat::from_axis_angle(axis.normalize(), angle_deg.to_radians()) * normal
}

/// A handle of the plane gizmo (ROADMAP §7 M3.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GizmoHandle {
    /// The U arrow: moves the origin along `u`.
    U,
    /// The W arrow: moves the origin along `w`.
    W,
    /// The N arrow: moves the origin along the normal.
    N,
    /// The ring about `u`: tilts the plane about its U axis.
    TiltU,
    /// The ring about `w`: tilts the plane about its W axis.
    TiltW,
    /// The ring about `n` of the transform gizmo (Modify tab): turns the selection about N.
    TurnN,
}

impl GizmoHandle {
    /// Parses a script name (`u`, `w`, `n`, `tilt_u`, `tilt_w`, `turn_n`).
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s.trim().to_ascii_lowercase().as_str() {
            "u" => Self::U,
            "w" => Self::W,
            "n" => Self::N,
            "tilt_u" | "ring_u" => Self::TiltU,
            "tilt_w" | "ring_w" => Self::TiltW,
            "turn_n" | "ring_n" => Self::TurnN,
            _ => return None,
        })
    }
}

impl GizmoHandle {
    /// Every handle, arrows first.
    pub const ALL: [GizmoHandle; 5] = [Self::U, Self::W, Self::N, Self::TiltU, Self::TiltW];

    /// English accessible name (message id).
    pub fn label(self) -> &'static str {
        match self {
            Self::U => "Move origin along U",
            Self::W => "Move origin along W",
            Self::N => "Move origin along the normal",
            Self::TiltU => "Tilt about U",
            Self::TiltW => "Tilt about W",
            Self::TurnN => "Turn about the normal",
        }
    }

    /// The frame axis of the handle (its arrow, or the axis its ring turns about).
    pub fn axis(self, frame: &crate::Frame) -> DVec3 {
        match self {
            Self::U | Self::TiltU => frame.u,
            Self::W | Self::TiltW => frame.w,
            Self::N | Self::TurnN => frame.n,
        }
    }

    /// Whether the handle is a ring (it turns) rather than an arrow (it moves).
    pub fn is_ring(self) -> bool {
        matches!(self, Self::TiltU | Self::TiltW | Self::TurnN)
    }
}

/// The size of the gizmo for a camera distance: about a sixth of the view's height.
pub fn gizmo_size(camera_distance: f64) -> f64 {
    camera_distance * 0.15
}

/// The gizmo's drawn shapes as polylines in world coordinates: arrows `o → o + size·axis` for
/// U, W and N, and rings of radius `0.7·size` about U and W.
pub fn gizmo_shapes(frame: &crate::Frame, size: f64) -> Vec<(GizmoHandle, Vec<DVec3>)> {
    let o = frame.origin;
    let ring = |a: DVec3, b: DVec3| {
        (0..=48)
            .map(|k| {
                let t = std::f64::consts::TAU * f64::from(k) / 48.0;
                o + (a * t.cos() + b * t.sin()) * size * 0.7
            })
            .collect::<Vec<_>>()
    };
    vec![
        (GizmoHandle::U, vec![o, o + frame.u * size]),
        (GizmoHandle::W, vec![o, o + frame.w * size]),
        (GizmoHandle::N, vec![o, o + frame.n * size]),
        (GizmoHandle::TiltU, ring(frame.w, frame.n)),
        (GizmoHandle::TiltW, ring(frame.n, frame.u)),
    ]
}

/// The transform gizmo of the Modify tab: the plane gizmo's arrows and rings, and a ring about
/// `N` of the same radius.
pub fn transform_gizmo_shapes(frame: &crate::Frame, size: f64) -> Vec<(GizmoHandle, Vec<DVec3>)> {
    let mut shapes = gizmo_shapes(frame, size);
    let o = frame.origin;
    shapes.push((
        GizmoHandle::TurnN,
        (0..=48)
            .map(|k| {
                let t = std::f64::consts::TAU * f64::from(k) / 48.0;
                o + (frame.u * t.cos() + frame.w * t.sin()) * size * 0.7
            })
            .collect(),
    ));
    shapes
}

/// How far an arrow drag from the `press` ray to the `now` ray goes along the handle's axis:
/// `t(now) − t(press)` (`[MATH-3.2]`).
pub fn arrow_distance(
    frame: &crate::Frame,
    handle: GizmoHandle,
    press: Ray,
    now: Ray,
) -> Option<f64> {
    let axis = handle.axis(frame);
    let t0 = axis_parameter(frame.origin, axis, press)?;
    let t1 = axis_parameter(frame.origin, axis, now)?;
    Some(t1 - t0)
}

/// The factor an arrow of the transform gizmo scales by when dragged `distance` along its axis:
/// the arrow's tip follows the pointer, `k = max((g + Δt) / g, 0.01)` for an arrow of length
/// `g` — `[MATH-3.4]`. `None` for a length that is not positive and finite.
pub fn arrow_scale_factor(size: f64, distance: f64) -> Option<f64> {
    if !(size.is_finite() && size > 0.0 && distance.is_finite()) {
        return None;
    }
    Some(((size + distance) / size).max(0.01))
}

/// The gizmo handle within `tolerance` pixels of `(px, py)`, nearest first, using `project`
/// (world → pixels).
pub fn gizmo_handle_at(
    shapes: &[(GizmoHandle, Vec<DVec3>)],
    project: impl Fn(DVec3) -> (f64, f64),
    px: f64,
    py: f64,
    tolerance: f64,
) -> Option<GizmoHandle> {
    let mut best: Option<(f64, GizmoHandle)> = None;
    for (handle, line) in shapes {
        for w in line.windows(2) {
            let (a, b) = (project(w[0]), project(w[1]));
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let len2 = dx * dx + dy * dy;
            let t = if len2 > 0.0 {
                (((px - a.0) * dx + (py - a.1) * dy) / len2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let (cx, cy) = (a.0 + t * dx - px, a.1 + t * dy - py);
            let d = (cx * cx + cy * cy).sqrt();
            if d <= tolerance && best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, *handle));
            }
        }
    }
    best.map(|(_, h)| h)
}

/// What a gizmo drag changes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GizmoChange {
    /// The new origin.
    Origin(DVec3),
    /// The new unit normal.
    Normal(DVec3),
}

/// The change a gizmo drag from the `press` ray to the `now` ray makes to the plane `frame`:
/// arrows move the origin by `t(now) − t(press)` (`[MATH-3.2]`), rings turn the normal by the
/// ring angle (`[MATH-3.3]`). `None` when the rays give no answer (e.g. along the axis).
pub fn gizmo_drag(
    frame: &crate::Frame,
    handle: GizmoHandle,
    press: Ray,
    now: Ray,
) -> Option<GizmoChange> {
    let axis = handle.axis(frame);
    if handle.is_ring() {
        let angle = ring_angle(frame.origin, axis, press, now)?;
        Some(GizmoChange::Normal(tilt_normal(frame.n, axis, angle)))
    } else {
        Some(GizmoChange::Origin(
            frame.origin + axis * arrow_distance(frame, handle, press, now)?,
        ))
    }
}

#[cfg(test)]
mod checks;

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;
    use proptest::prelude::*;

    #[test]
    fn three_points_on_the_floor_give_the_floor_plan() {
        let p = three_points(DVec3::ZERO, DVec3::X, DVec3::Y).unwrap();
        assert_eq!(p.normal, DVec3::Z);
        assert_eq!(p.pov().unwrap(), Pov::FLOOR_PLAN);
        assert_eq!(
            three_points(DVec3::ZERO, DVec3::X, DVec3::X * 2.0),
            Err(ConstructionError::Collinear)
        );
        assert_eq!(
            three_points(DVec3::ZERO, DVec3::X, DVec3::NAN),
            Err(ConstructionError::NotFinite)
        );
    }

    #[test]
    fn angle_to_edge_turns_about_the_edge() {
        // The floor turned by 90° about +X stands up as the Front plane (normal −Y).
        let p = angle_to_edge(DVec3::ZERO, DVec3::X * 10.0, DVec3::Z, 90.0).unwrap();
        assert_abs_diff_eq!(p.normal, DVec3::NEG_Y, epsilon = 1e-12);
        let p = angle_to_edge(DVec3::ZERO, DVec3::NEG_Y, DVec3::Z, 45.0).unwrap();
        assert_abs_diff_eq!(p.pov().unwrap().x, 0.0, epsilon = 1e-9);
        assert_abs_diff_eq!(p.pov().unwrap().z, 100.0, epsilon = 1e-9);
        assert_eq!(
            angle_to_edge(DVec3::ONE, DVec3::ONE, DVec3::Z, 10.0),
            Err(ConstructionError::Degenerate)
        );
    }

    #[test]
    fn mid_planes_and_offsets() {
        let p = mid_points(DVec3::ZERO, DVec3::new(0.0, 0.0, 10.0)).unwrap();
        assert_eq!((p.origin, p.normal), (DVec3::new(0.0, 0.0, 5.0), DVec3::Z));
        assert_eq!(
            mid_points(DVec3::ONE, DVec3::ONE),
            Err(ConstructionError::Coincident)
        );
        let p = mid_faces(
            DVec3::ZERO,
            DVec3::NEG_Z,
            DVec3::new(3.0, 4.0, 10.0),
            DVec3::Z,
        )
        .unwrap();
        assert_eq!(p.origin, DVec3::new(0.0, 0.0, 5.0));
        assert_eq!(
            mid_faces(DVec3::ZERO, DVec3::Z, DVec3::ONE, DVec3::X),
            Err(ConstructionError::NotParallel)
        );
        let p = offset(DVec3::ZERO, DVec3::Z * 3.0, -2.0).unwrap();
        assert_eq!(p.origin, DVec3::new(0.0, 0.0, -2.0));
        assert_eq!(
            tangent(DVec3::ZERO, DVec3::ONE),
            Err(ConstructionError::Degenerate)
        );
    }

    #[test]
    fn gizmo_axis_follows_the_pointer() {
        // A ray straight down onto the X axis at x = 7.
        let ray = Ray {
            origin: DVec3::new(7.0, 0.0, 50.0),
            dir: DVec3::NEG_Z,
        };
        assert_abs_diff_eq!(axis_parameter(DVec3::ZERO, DVec3::X, ray).unwrap(), 7.0);
        let along = Ray {
            origin: DVec3::ZERO,
            dir: DVec3::X,
        };
        assert_eq!(axis_parameter(DVec3::ZERO, DVec3::X, along), None);
    }

    #[test]
    fn gizmo_ring_measures_the_turn() {
        let down = |x: f64, y: f64| Ray {
            origin: DVec3::new(x, y, 10.0),
            dir: DVec3::NEG_Z,
        };
        let a = ring_angle(DVec3::ZERO, DVec3::Z, down(1.0, 0.0), down(0.0, 1.0)).unwrap();
        assert_abs_diff_eq!(a, 90.0, epsilon = 1e-12);
        let n = tilt_normal(DVec3::Z, DVec3::Y, 90.0);
        assert_abs_diff_eq!(n, DVec3::X, epsilon = 1e-12);
    }

    proptest! {
        #[test]
        fn constructed_povs_round_trip(
            a in prop::array::uniform3(-500.0f64..500.0),
            b in prop::array::uniform3(-500.0f64..500.0),
            c in prop::array::uniform3(-500.0f64..500.0),
        ) {
            let (a, b, c) = (DVec3::from(a), DVec3::from(b), DVec3::from(c));
            if let Ok(p) = three_points(a, b, c) {
                let m = p.pov().unwrap().plane_normal().unwrap();
                prop_assert!((m - p.normal).length() < 1e-9);
                prop_assert!((b - a).dot(p.normal).abs() < 1e-6 * (b - a).length().max(1.0));
                prop_assert!((c - a).dot(p.normal).abs() < 1e-6 * (c - a).length().max(1.0));
            }
        }
    }
}
