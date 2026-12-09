// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: LGPL-3.0-or-later

//! Camera with a unit-quaternion orientation and an arcball trackball (ROADMAP §3.14).
//!
//! Camera convention: it looks along its local `−Z`, local `+Y` is up and local `+X` is right;
//! `orientation` rotates camera-local vectors into world space.

use glam::{DMat3, DMat4, DQuat, DVec3};
use serde::{Deserialize, Serialize};

/// Default trackball radius as a fraction of half the smaller viewport side.
pub const TRACKBALL_RADIUS: f64 = 0.9;

/// How dragging orbits the camera.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum OrbitMode {
    /// Free arcball rotation (default).
    #[default]
    Trackball,
    /// Keeps world `Z` up: yaw about `Z`, pitch about the view's right axis.
    Turntable,
}

/// Named standard views (a subset of the navigation cube's 26 views).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StandardView {
    /// Looking along `+Y` from the front, `Z` up.
    Front,
    /// Looking along `−Y` from the back.
    Back,
    /// Looking along `−X` from the right.
    Right,
    /// Looking along `+X` from the left.
    Left,
    /// Looking down onto the floor plan, `Y` up on screen.
    Top,
    /// Looking up from below.
    Bottom,
    /// Isometric view from front-right-top.
    Iso,
}

impl StandardView {
    /// All views, e.g. for menus.
    pub const ALL: [StandardView; 7] = [
        StandardView::Front,
        StandardView::Back,
        StandardView::Right,
        StandardView::Left,
        StandardView::Top,
        StandardView::Bottom,
        StandardView::Iso,
    ];

    /// Camera orientation of this view.
    pub fn orientation(self) -> DQuat {
        // (direction from the target to the eye, screen-up hint)
        let (back, up) = match self {
            StandardView::Front => (DVec3::NEG_Y, DVec3::Z),
            StandardView::Back => (DVec3::Y, DVec3::Z),
            StandardView::Right => (DVec3::X, DVec3::Z),
            StandardView::Left => (DVec3::NEG_X, DVec3::Z),
            StandardView::Top => (DVec3::Z, DVec3::Y),
            StandardView::Bottom => (DVec3::NEG_Z, DVec3::NEG_Y),
            StandardView::Iso => (DVec3::new(1.0, -1.0, 1.0).normalize(), DVec3::Z),
        };
        look_orientation(back, up)
    }

    /// English name, also the message id.
    pub fn name(self) -> &'static str {
        match self {
            StandardView::Front => "Front",
            StandardView::Back => "Back",
            StandardView::Right => "Right",
            StandardView::Left => "Left",
            StandardView::Top => "Top",
            StandardView::Bottom => "Bottom",
            StandardView::Iso => "Iso",
        }
    }
}

/// One of the navigation cube's 26 views: the eye lies in direction `(x, y, z)` from the pivot,
/// each component −1, 0 or 1 (6 faces, 12 edges, 8 corners) — `[MATH-14.6]`.
///
/// The orientation is `look_orientation(normalize(x, y, z), up)` with screen-up `up = Z`, except
/// for the views straight from above (`up = Y`) and below (`up = −Y`), as for [`StandardView`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CubeView {
    /// `−1` left, `0` centre, `1` right (towards `+X`).
    pub x: i8,
    /// `−1` front, `0` centre, `1` back (towards `+Y`).
    pub y: i8,
    /// `−1` bottom, `0` middle, `1` top (towards `+Z`).
    pub z: i8,
}

impl CubeView {
    /// All 26 views: faces first, then edges, then corners.
    pub fn all() -> Vec<CubeView> {
        let mut v: Vec<CubeView> = Vec::with_capacity(26);
        for x in -1..=1i8 {
            for y in -1..=1i8 {
                for z in -1..=1i8 {
                    if (x, y, z) != (0, 0, 0) {
                        v.push(CubeView { x, y, z });
                    }
                }
            }
        }
        v.sort_by_key(|c| (c.x.abs() + c.y.abs() + c.z.abs(), -c.z, c.y, -c.x));
        v
    }

    /// Creates a view; `None` for `(0, 0, 0)` or components outside `−1..=1`.
    pub fn new(x: i8, y: i8, z: i8) -> Option<Self> {
        let ok = |c: i8| (-1..=1).contains(&c);
        (ok(x) && ok(y) && ok(z) && (x, y, z) != (0, 0, 0)).then_some(Self { x, y, z })
    }

    /// Direction from the pivot to the eye (unit length).
    pub fn back(self) -> DVec3 {
        DVec3::new(f64::from(self.x), f64::from(self.y), f64::from(self.z)).normalize()
    }

    /// Screen-up hint of the view.
    pub fn up(self) -> DVec3 {
        match (self.x, self.y, self.z) {
            (0, 0, 1) => DVec3::Y,
            (0, 0, -1) => DVec3::NEG_Y,
            _ => DVec3::Z,
        }
    }

    /// Camera orientation of the view — `[MATH-14.6]`.
    pub fn orientation(self) -> DQuat {
        look_orientation(self.back(), self.up())
    }

    /// English words of the view, e.g. `["Top", "Front", "Right"]` (each a message id).
    pub fn parts(self) -> Vec<&'static str> {
        let mut parts = Vec::new();
        match self.z {
            1 => parts.push("Top"),
            -1 => parts.push("Bottom"),
            _ => {}
        }
        match self.y {
            -1 => parts.push("Front"),
            1 => parts.push("Back"),
            _ => {}
        }
        match self.x {
            1 => parts.push("Right"),
            -1 => parts.push("Left"),
            _ => {}
        }
        parts
    }

    /// English name, e.g. `"Top Front Right"`.
    pub fn name(self) -> String {
        self.parts().join(" ")
    }

    /// Parses a name such as `"top front right"`, `"Front-Top"` or a standard view name
    /// (`"Iso"` = top front right). Words may come in any order.
    pub fn parse(name: &str) -> Option<Self> {
        if name.trim().eq_ignore_ascii_case("iso") {
            return Some(Self { x: 1, y: -1, z: 1 });
        }
        let (mut x, mut y, mut z) = (0i8, 0i8, 0i8);
        let mut any = false;
        for word in name
            .split(|c: char| c.is_whitespace() || c == '-' || c == '–' || c == '_')
            .filter(|w| !w.is_empty())
        {
            let slot = match word.to_ascii_lowercase().as_str() {
                "top" => (&mut z, 1),
                "bottom" => (&mut z, -1),
                "front" => (&mut y, -1),
                "back" => (&mut y, 1),
                "right" => (&mut x, 1),
                "left" => (&mut x, -1),
                _ => return None,
            };
            if *slot.0 != 0 {
                return None;
            }
            *slot.0 = slot.1;
            any = true;
        }
        if any { Self::new(x, y, z) } else { None }
    }
}

impl From<StandardView> for CubeView {
    fn from(v: StandardView) -> Self {
        let (x, y, z) = match v {
            StandardView::Front => (0, -1, 0),
            StandardView::Back => (0, 1, 0),
            StandardView::Right => (1, 0, 0),
            StandardView::Left => (-1, 0, 0),
            StandardView::Top => (0, 0, 1),
            StandardView::Bottom => (0, 0, -1),
            StandardView::Iso => (1, -1, 1),
        };
        Self { x, y, z }
    }
}

/// Orientation whose local `+Z` points along `back` (eye side) with screen-up near `up`.
pub fn look_orientation(back: DVec3, up: DVec3) -> DQuat {
    let z = back.normalize();
    let x = up.cross(z).normalize();
    let y = z.cross(x);
    DQuat::from_mat3(&DMat3::from_cols(x, y, z)).normalize()
}

/// *Look at plane* from its front side: `back = m`, `right = u`, `up = w` — `[MATH-14.9]`.
pub fn look_at_plane(frame: &crate::Frame) -> DQuat {
    DQuat::from_mat3(&DMat3::from_cols(frame.u, frame.w, frame.n)).normalize()
}

/// *Look at plane* from the side the camera is on — `[MATH-14.9]`. `back_now` is the camera's
/// current back axis. In front of the plane (`back_now·m ≥ 0`, edge-on included) this is
/// [`look_at_plane`]. Behind it, the camera stays behind: `back = −m`, `up = w`, `right = −u`,
/// so the view never jumps to the other side of the plane and vertical planes stay upright.
pub fn look_at_plane_from(frame: &crate::Frame, back_now: DVec3) -> DQuat {
    if back_now.dot(frame.n) < -1e-9 {
        DQuat::from_mat3(&DMat3::from_cols(-frame.u, frame.w, -frame.n)).normalize()
    } else {
        look_at_plane(frame)
    }
}

/// Maps a pointer position to the trackball (Shoemake arcball with Bell's hyperbolic sheet)
/// — `[MATH-14.1]`.
pub fn sphere_point(px: f64, py: f64, width: f64, height: f64, radius: f64) -> DVec3 {
    let s = width.min(height).max(1.0);
    let x = (2.0 * px - width) / s;
    let y = (height - 2.0 * py) / s;
    let d2 = x * x + y * y;
    let r2 = radius * radius;
    let z = if d2 <= r2 / 2.0 {
        (r2 - d2).sqrt()
    } else {
        (r2 / 2.0) / d2.sqrt()
    };
    DVec3::new(x, y, z).normalize()
}

/// Rotation taking `p0` to `p1` by exactly their angle (half-angle form) — `[MATH-14.2]`.
pub fn drag_quaternion(p0: DVec3, p1: DVec3) -> DQuat {
    let c = p0.cross(p1);
    let q = DQuat::from_xyzw(c.x, c.y, c.z, 1.0 + p0.dot(p1));
    if q.length() < 1e-12 {
        DQuat::IDENTITY
    } else {
        q.normalize()
    }
}

/// Orientation after a drag, computed from the press state — `[MATH-14.3]`:
/// `q = normalize(q_press ⊗ q_drag(p₀, p₁)⁻¹)`.
pub fn orientation_after_drag(q_press: DQuat, p0: DVec3, p1: DVec3) -> DQuat {
    (q_press * drag_quaternion(p0, p1).inverse()).normalize()
}

/// Duration of an animated change of view in milliseconds: views slerp over 250 ms, or jump at
/// once when the desktop asks for reduced motion (ROADMAP §5.5).
#[must_use]
pub fn view_transition_ms(reduced_motion: bool) -> u32 {
    if reduced_motion { 0 } else { 250 }
}

/// Whether two orientations are so close (`ω < 10⁻⁶`) that `slerp` interpolates them
/// linearly. `.cargo/mutants.toml` skips `<` → `<=` here: both ways agree to the last bit
/// at such angles.
fn nearly_equal_angle(omega: f64) -> bool {
    omega < 1e-6
}

/// Spherical linear interpolation along the shortest arc — `[MATH-14.4]`.
pub fn slerp(q0: DQuat, q1: DQuat, t: f64) -> DQuat {
    let mut q1 = q1;
    let mut dot = q0.dot(q1);
    if dot < 0.0 {
        q1 = -q1;
        dot = -dot;
    }
    let omega = dot.clamp(-1.0, 1.0).acos();
    if nearly_equal_angle(omega) {
        return (q0 * (1.0 - t) + q1 * t).normalize();
    }
    let s = omega.sin();
    (q0 * (((1.0 - t) * omega).sin() / s) + q1 * ((t * omega).sin() / s)).normalize()
}

/// State captured when a drag starts; orientation is always computed from it (`[MATH-14.3]`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DragStart {
    /// Orientation at press time.
    pub orientation: DQuat,
    /// Sphere point at press time.
    pub sphere: DVec3,
    /// Pointer position at press time (pixels).
    pub pointer: (f64, f64),
    /// Pivot at press time.
    pub pivot: DVec3,
    /// Point the view orbits about (the surface point under the cursor), if any — `[MATH-14.7]`.
    pub centre: Option<DVec3>,
}

/// Pivot after orbiting about `centre` — `[MATH-14.7]`: with the world-space rotation
/// `R = q ⊗ q_press⁻¹`, `c' = P + R (c_press − P)`. The eye then moves to `P + R (eye_press − P)`
/// and `P` keeps its place on screen.
pub fn pivot_after_orbit(q_press: DQuat, q: DQuat, pivot_press: DVec3, centre: DVec3) -> DVec3 {
    let r = (q * q_press.inverse()).normalize();
    centre + r * (pivot_press - centre)
}

/// The 3D view's camera.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Camera {
    /// Point the camera orbits around.
    pub pivot: DVec3,
    /// Unit quaternion, camera-local → world.
    pub orientation: DQuat,
    /// Distance from the pivot to the eye.
    pub distance: f64,
    /// Vertical field of view in degrees (perspective).
    pub fov_y_deg: f64,
    /// Orthographic instead of perspective projection.
    pub orthographic: bool,
    /// Trackball or turntable.
    pub mode: OrbitMode,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            pivot: DVec3::ZERO,
            orientation: StandardView::Iso.orientation(),
            distance: 200.0,
            fov_y_deg: 35.0,
            orthographic: false,
            mode: OrbitMode::Trackball,
        }
    }
}

impl Camera {
    /// Eye position: `c + q ⊗ (0, 0, d) ⊗ q*`.
    pub fn eye(&self) -> DVec3 {
        self.pivot + self.orientation * DVec3::new(0.0, 0.0, self.distance)
    }

    /// Camera axes in world space: (right, up, back).
    pub fn axes(&self) -> (DVec3, DVec3, DVec3) {
        let q = self.orientation;
        (q * DVec3::X, q * DVec3::Y, q * DVec3::Z)
    }

    /// World → view matrix.
    pub fn view_matrix(&self) -> DMat4 {
        DMat4::from_quat(self.orientation.conjugate()) * DMat4::from_translation(-self.eye())
    }

    /// View → Vulkan clip space (depth 0..1, `y` down).
    pub fn projection_matrix(&self, aspect: f64) -> DMat4 {
        let near = (self.distance * 0.01).max(1e-3);
        let far = self.distance * 100.0 + 1000.0;
        let mut m = if self.orthographic {
            let h = self.distance * (self.fov_y_deg.to_radians() / 2.0).tan();
            DMat4::orthographic_rh(-h * aspect, h * aspect, -h, h, near, far)
        } else {
            DMat4::perspective_rh(self.fov_y_deg.to_radians(), aspect, near, far)
        };
        m.y_axis.y = -m.y_axis.y;
        m
    }

    /// Starts a drag at a pointer position.
    pub fn begin_drag(&self, px: f64, py: f64, width: f64, height: f64) -> DragStart {
        DragStart {
            orientation: self.orientation,
            sphere: sphere_point(px, py, width, height, TRACKBALL_RADIUS),
            pointer: (px, py),
            pivot: self.pivot,
            centre: None,
        }
    }

    /// Starts a drag that orbits about `centre` (e.g. the surface point under the cursor),
    /// keeping it fixed on screen — `[MATH-14.7]`.
    pub fn begin_drag_about(
        &self,
        px: f64,
        py: f64,
        width: f64,
        height: f64,
        centre: DVec3,
    ) -> DragStart {
        DragStart {
            centre: Some(centre),
            ..self.begin_drag(px, py, width, height)
        }
    }

    /// Updates the orientation for the current pointer position — `[MATH-14.3]`:
    /// `q = normalize(q_press ⊗ q_drag⁻¹)`.
    pub fn update_drag(&mut self, start: &DragStart, px: f64, py: f64, width: f64, height: f64) {
        self.orientation = match self.mode {
            OrbitMode::Trackball => {
                let p1 = sphere_point(px, py, width, height, TRACKBALL_RADIUS);
                orientation_after_drag(start.orientation, start.sphere, p1)
            }
            OrbitMode::Turntable => {
                let s = width.min(height).max(1.0);
                let yaw = -(px - start.pointer.0) / s * std::f64::consts::PI;
                let pitch = -(py - start.pointer.1) / s * std::f64::consts::PI;
                (DQuat::from_rotation_z(yaw) * start.orientation * DQuat::from_rotation_x(pitch))
                    .normalize()
            }
        };
        if let Some(centre) = start.centre {
            self.pivot =
                pivot_after_orbit(start.orientation, self.orientation, start.pivot, centre);
        }
    }

    /// Orbits by `degrees` about the view's up axis (`horizontal`) or right axis.
    pub fn orbit_step(&mut self, horizontal: bool, degrees: f64) {
        let axis = if horizontal { DVec3::Y } else { DVec3::X };
        let step = DQuat::from_axis_angle(axis, degrees.to_radians());
        self.orientation = (self.orientation * step).normalize();
    }

    /// Removes roll: keeps the view direction, makes screen-up as close to world `Z` as possible.
    pub fn level_horizon(&mut self) {
        let (_, _, back) = self.axes();
        if back.cross(DVec3::Z).length() > 1e-9 {
            self.orientation = look_orientation(back, DVec3::Z);
        }
    }

    /// Pans in the view plane by pixel deltas.
    pub fn pan(&mut self, dx: f64, dy: f64, viewport_height: f64) {
        let (right, up, _) = self.axes();
        let world_per_pixel = 2.0 * self.distance * (self.fov_y_deg.to_radians() / 2.0).tan()
            / viewport_height.max(1.0);
        self.pivot += (-right * dx + up * dy) * world_per_pixel;
    }

    /// Zooms by a factor (> 1 moves closer).
    pub fn zoom(&mut self, factor: f64) {
        self.distance = (self.distance / factor).clamp(1e-3, 1e7);
    }

    /// Zooms by `factor` (> 1 closer) keeping the point under the pointer fixed on screen —
    /// `[MATH-14.5]`: with `x_n = 2px/W − 1`, `y_n = 1 − 2py/H`, `h = d·tan(fov/2)`,
    /// `P = c + right·x_n·h·W/H + up·y_n·h`, then `c' = P + (c − P)/f`, `d' = d/f`.
    pub fn zoom_at(&mut self, factor: f64, px: f64, py: f64, width: f64, height: f64) {
        let factor = factor.clamp(1e-3, 1e3);
        let (right, up, _) = self.axes();
        let h = self.distance * (self.fov_y_deg.to_radians() / 2.0).tan();
        let aspect = width / height.max(1.0);
        let xn = 2.0 * px / width.max(1.0) - 1.0;
        let yn = 1.0 - 2.0 * py / height.max(1.0);
        let p = self.pivot + right * (xn * h * aspect) + up * (yn * h);
        let new_distance = (self.distance / factor).clamp(1e-3, 1e7);
        let applied = self.distance / new_distance;
        self.pivot = p + (self.pivot - p) / applied;
        self.distance = new_distance;
    }

    /// Projects a world point to pixel coordinates (for tests and picking).
    pub fn project(&self, point: DVec3, width: f64, height: f64) -> (f64, f64) {
        let clip = self.projection_matrix(width / height.max(1.0))
            * self.view_matrix()
            * point.extend(1.0);
        let ndc = clip.truncate() / clip.w;
        ((ndc.x + 1.0) * width / 2.0, (ndc.y + 1.0) * height / 2.0)
    }

    /// World point at pixel `(px, py)` and depth-buffer value `depth` (Vulkan `0..1`), the
    /// inverse of the projection used by the renderer.
    pub fn unproject(&self, px: f64, py: f64, depth: f64, width: f64, height: f64) -> DVec3 {
        let inv = (self.projection_matrix(width / height.max(1.0)) * self.view_matrix()).inverse();
        let ndc = glam::DVec4::new(
            2.0 * px / width.max(1.0) - 1.0,
            2.0 * py / height.max(1.0) - 1.0,
            depth,
            1.0,
        );
        let p = inv * ndc;
        p.truncate() / p.w
    }

    /// The pointer ray through pixel `(px, py)`, from the near plane into the scene (used by
    /// the plane gizmo, `[MATH-3.2]`, `[MATH-3.3]`).
    pub fn ray(&self, px: f64, py: f64, width: f64, height: f64) -> crate::construction::Ray {
        let near = self.unproject(px, py, 0.0, width, height);
        let far = self.unproject(px, py, 1.0, width, height);
        crate::construction::Ray {
            origin: near,
            dir: far - near,
        }
    }

    /// Frames a bounding sphere.
    pub fn zoom_extents(&mut self, centre: DVec3, radius: f64) {
        self.pivot = centre;
        self.distance = radius.max(1e-3) / (self.fov_y_deg.to_radians() / 2.0).sin() * 1.1;
    }
}

#[cfg(test)]
mod checks;

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn standard_views_look_where_expected() {
        let back = |v: StandardView| v.orientation() * DVec3::Z;
        assert!((back(StandardView::Front) - DVec3::NEG_Y).length() < 1e-12);
        assert!((back(StandardView::Top) - DVec3::Z).length() < 1e-12);
        assert!((StandardView::Front.orientation() * DVec3::Y - DVec3::Z).length() < 1e-12);
    }

    #[test]
    fn drag_by_boundary_of_sphere_rotates_45_degrees() {
        let (w, h) = (1000.0_f64, 800.0_f64);
        let r = TRACKBALL_RADIUS / 2f64.sqrt();
        let px = w / 2.0 + r * h.min(w) / 2.0;
        let mut cam = Camera {
            orientation: StandardView::Front.orientation(),
            ..Camera::default()
        };
        let start = cam.begin_drag(w / 2.0, h / 2.0, w, h);
        cam.update_drag(&start, px, h / 2.0, w, h);
        let angle = start
            .orientation
            .angle_between(cam.orientation)
            .to_degrees();
        assert!((angle - 45.0).abs() < 1e-9, "{angle}");
        // about the view's vertical axis
        let rel = start.orientation.inverse() * cam.orientation;
        let (axis, _) = rel.to_axis_angle();
        assert!(axis.cross(DVec3::Y).length() < 1e-9);
    }

    #[test]
    fn thirty_six_steps_of_ten_degrees_return_to_start() {
        let mut cam = Camera::default();
        let start = cam.orientation;
        for _ in 0..36 {
            cam.orbit_step(false, 10.0);
        }
        assert!(cam.orientation.dot(start).abs() > 1.0 - 1e-12);
    }

    #[test]
    fn zoom_at_keeps_the_point_under_the_cursor() {
        for orthographic in [false, true] {
            let mut cam = Camera {
                orthographic,
                ..Camera::default()
            };
            let (w, h) = (800.0, 600.0);
            let (right, up, _) = cam.axes();
            let hh = cam.distance * (cam.fov_y_deg.to_radians() / 2.0).tan();
            let (px, py) = (620.0, 150.0);
            let p = cam.pivot
                + right * ((2.0 * px / w - 1.0) * hh * w / h)
                + up * ((1.0 - 2.0 * py / h) * hh);
            let before = cam.project(p, w, h);
            cam.zoom_at(1.8, px, py, w, h);
            let after = cam.project(p, w, h);
            assert!(
                (before.0 - px).abs() < 1e-6 && (before.1 - py).abs() < 1e-6,
                "{before:?}"
            );
            assert!(
                (after.0 - px).abs() < 1e-6 && (after.1 - py).abs() < 1e-6,
                "{after:?}"
            );
            cam.zoom_at(1.0 / 1.8, px, py, w, h);
            assert!((cam.distance - Camera::default().distance).abs() < 1e-9);
        }
    }

    #[test]
    fn slerp_endpoints_and_midpoint() {
        let a = StandardView::Front.orientation();
        let b = StandardView::Top.orientation();
        assert!(slerp(a, b, 0.0).dot(a).abs() > 1.0 - 1e-12);
        assert!(slerp(a, b, 1.0).dot(b).abs() > 1.0 - 1e-12);
        let m = slerp(a, b, 0.5);
        assert!((a.angle_between(m) - m.angle_between(b)).abs() < 1e-9);
    }

    #[test]
    fn cube_has_26_views_matching_the_standard_ones() {
        let all = CubeView::all();
        assert_eq!(all.len(), 26);
        for v in StandardView::ALL {
            let c = CubeView::from(v);
            assert!(
                c.orientation().dot(v.orientation()).abs() > 1.0 - 1e-15,
                "{v:?}"
            );
            assert_eq!(CubeView::parse(&c.name()), Some(c));
        }
        for c in &all {
            assert_eq!(CubeView::parse(&c.name()), Some(*c));
            assert!((c.orientation() * DVec3::Z - c.back()).length() < 1e-12);
        }
        assert_eq!(CubeView::parse("front-top"), CubeView::new(0, -1, 1));
        assert_eq!(CubeView::parse("top top"), None);
    }

    #[test]
    fn cube_views_come_faces_first_then_edges_then_corners() {
        let all = CubeView::all();
        let rank: Vec<i8> = all
            .iter()
            .map(|c| c.x.abs() + c.y.abs() + c.z.abs())
            .collect();
        assert_eq!(rank, [[1; 6].as_slice(), &[2; 12], &[3; 8]].concat());
        let faces: Vec<String> = all[..6].iter().map(|c| c.name()).collect();
        assert_eq!(faces, ["Top", "Front", "Right", "Left", "Back", "Bottom"]);
        assert_eq!(all[6].name(), "Top Front");
        assert_eq!(all[18].name(), "Top Front Right");
        assert_eq!(all[25].name(), "Bottom Back Left");
    }

    #[test]
    fn cube_view_names_accept_iso_and_any_separator() {
        assert_eq!(CubeView::parse(" ISO "), CubeView::new(1, -1, 1));
        for name in [
            "top front right",
            "Top-Front-Right",
            "top–front–right",
            "top_front_right",
        ] {
            assert_eq!(CubeView::parse(name), CubeView::new(1, -1, 1), "{name}");
        }
        assert_eq!(CubeView::parse(""), None);
        assert_eq!(CubeView::parse("top sideways"), None);
    }

    #[test]
    fn view_changes_animate_unless_reduced_motion() {
        assert_eq!(view_transition_ms(false), 250);
        assert_eq!(view_transition_ms(true), 0);
    }

    #[test]
    fn unproject_inverts_project() {
        let cam = Camera::default();
        let p = DVec3::new(12.0, -7.0, 30.0);
        let (x, y) = cam.project(p, 800.0, 600.0);
        let clip = cam.projection_matrix(800.0 / 600.0) * cam.view_matrix() * p.extend(1.0);
        let back = cam.unproject(x, y, clip.z / clip.w, 800.0, 600.0);
        assert!((back - p).length() < 1e-9, "{back}");
    }

    #[test]
    fn orbiting_about_a_point_keeps_it_on_screen() {
        for mode in [OrbitMode::Trackball, OrbitMode::Turntable] {
            let mut cam = Camera {
                mode,
                ..Camera::default()
            };
            let p = DVec3::new(20.0, 5.0, 14.0);
            let before = cam.project(p, 800.0, 600.0);
            let start = cam.begin_drag_about(300.0, 200.0, 800.0, 600.0, p);
            cam.update_drag(&start, 520.0, 410.0, 800.0, 600.0);
            let after = cam.project(p, 800.0, 600.0);
            assert!((before.0 - after.0).abs() < 1e-9 && (before.1 - after.1).abs() < 1e-9);
            assert!((cam.eye() - p).length() - (Camera::default().eye() - p).length() < 1e-9);
        }
    }

    proptest! {
        #[test]
        fn returning_to_press_point_restores_orientation(x in 0.0..800.0f64, y in 0.0..600.0f64, a in 0.0..800.0f64, b in 0.0..600.0f64) {
            let mut cam = Camera::default();
            let before = cam.orientation;
            let start = cam.begin_drag(a, b, 800.0, 600.0);
            cam.update_drag(&start, x, y, 800.0, 600.0);
            cam.update_drag(&start, a, b, 800.0, 600.0);
            prop_assert!(cam.orientation.dot(before).abs() > 1.0 - 1e-12);
        }

        #[test]
        fn orientation_stays_unit(moves in proptest::collection::vec((0.0..800.0f64, 0.0..600.0f64, 0.0..800.0f64, 0.0..600.0f64), 1..200)) {
            let mut cam = Camera::default();
            for (a, b, x, y) in moves {
                let s = cam.begin_drag(a, b, 800.0, 600.0);
                cam.update_drag(&s, x, y, 800.0, 600.0);
            }
            prop_assert!((cam.orientation.length() - 1.0).abs() < 1e-12);
        }

        #[test]
        fn turntable_keeps_z_up(moves in proptest::collection::vec((0.0..800.0f64, 0.0..600.0f64), 1..50)) {
            let mut cam = Camera { mode: OrbitMode::Turntable, ..Camera::default() };
            for (x, y) in moves {
                let s = cam.begin_drag(400.0, 300.0, 800.0, 600.0);
                cam.update_drag(&s, x, y, 800.0, 600.0);
            }
            let (right, _, _) = cam.axes();
            prop_assert!(right.z.abs() < 1e-9);
        }
    }
}
