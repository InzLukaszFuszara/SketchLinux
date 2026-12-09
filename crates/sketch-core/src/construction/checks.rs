// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: LGPL-3.0-or-later

//! Exact checks of the construction planes and the plane gizmo
//! (ROADMAP §6.2: the nightly mutation run must find these functions covered).

use approx::assert_abs_diff_eq;

use super::*;
use crate::Frame;

/// The floor plan moved to `(1, 2, 3)`: `u = x̂`, `w = ŷ`, `n = ẑ`.
fn frame() -> Frame {
    Frame::new(DVec3::new(1.0, 2.0, 3.0), Pov::FLOOR_PLAN).unwrap()
}

fn ray(origin: DVec3, dir: DVec3) -> Ray {
    Ray { origin, dir }
}

fn down(x: f64, y: f64) -> Ray {
    ray(DVec3::new(x, y, 10.0), DVec3::NEG_Z)
}

#[test]
fn error_messages_match_their_display() {
    use ConstructionError::*;
    let all = [Collinear, Coincident, NotParallel, Degenerate, NotFinite];
    for e in all {
        assert_eq!(e.message_id(), e.to_string());
    }
    assert_eq!(
        NotFinite.message_id(),
        "The coordinates must be finite numbers"
    );
}

#[test]
fn tolerances_grow_with_the_size_of_the_inputs() {
    // 10 µm far from the origin is no direction, and no distance between two points.
    let far = DVec3::new(1e6, 0.0, 0.0);
    let near = far + DVec3::new(1e-5, 0.0, 0.0);
    assert_eq!(
        angle_to_edge(far, near, DVec3::Z, 10.0),
        Err(ConstructionError::Degenerate)
    );
    assert_eq!(mid_points(far, near), Err(ConstructionError::Coincident));
    // Three points a metre apart, 0.1 µm off one line, are collinear.
    let line = (DVec3::ZERO, DVec3::new(1000.0, 0.0, 0.0));
    assert_eq!(
        three_points(line.0, line.1, DVec3::new(1000.0, 0.0, 1e-7)),
        Err(ConstructionError::Collinear)
    );
    assert!(three_points(line.0, line.1, DVec3::new(1000.0, 0.0, 1e-3)).is_ok());
}

#[test]
fn angle_to_an_edge_keeps_the_part_of_the_normal_along_the_edge() {
    // m₀ at 45° to the edge: the part along x̂ stays, the rest turns by 60° about x̂.
    let m0 = DVec3::new(1.0, 0.0, 1.0);
    let p = angle_to_edge(DVec3::ZERO, DVec3::X * 4.0, m0, 60.0).unwrap();
    let h = std::f64::consts::FRAC_1_SQRT_2;
    let (s, c) = 60f64.to_radians().sin_cos();
    assert_abs_diff_eq!(p.normal, DVec3::new(h, -s * h, c * h), epsilon = 1e-12);
    assert_eq!(p.origin, DVec3::ZERO);
}

#[test]
fn mid_plane_of_faces_lies_halfway_between_them() {
    let p = mid_faces(
        DVec3::new(0.0, 0.0, 2.0),
        DVec3::Z,
        DVec3::new(3.0, 4.0, 10.0),
        DVec3::NEG_Z,
    )
    .unwrap();
    assert_eq!((p.origin, p.normal), (DVec3::new(0.0, 0.0, 6.0), DVec3::Z));
    // Normals exactly 1 − 10⁻⁹ apart (in cosine) still count as parallel.
    let c = 1.0 - 1e-9;
    let n2 = DVec3::new(4.472_135_891_757_902e-5, 0.0, c);
    assert_eq!(n2.length(), 1.0);
    assert!(mid_faces(DVec3::ZERO, DVec3::Z, DVec3::ONE, n2).is_ok());
}

#[test]
fn axis_parameter_of_an_oblique_ray() {
    // The ray (3, 4, 12)·s meets the x axis at x = 7, which is t = 5 from the origin (2, 0, 0).
    let d = DVec3::new(3.0, 4.0, 12.0);
    let r = ray(DVec3::new(7.0, 0.0, 0.0) - d * 2.0, d);
    let t = axis_parameter(DVec3::new(2.0, 0.0, 0.0), DVec3::X, r).unwrap();
    assert_abs_diff_eq!(t, 5.0, epsilon = 1e-12);
    // A ray straight down onto the axis from a moved origin.
    let t = axis_parameter(DVec3::new(2.0, 0.0, 0.0), DVec3::X, down(7.0, 0.0)).unwrap();
    assert_abs_diff_eq!(t, 5.0, epsilon = 1e-12);
}

#[test]
fn axis_parameter_refuses_null_and_grazing_rays() {
    let o = DVec3::ZERO;
    // |d|² below 10⁻²⁴ is no direction; exactly 10⁻²⁴ still is one.
    assert_eq!(
        axis_parameter(
            o,
            DVec3::X,
            ray(DVec3::new(7.0, 0.0, 5.0), DVec3::Z * -1e-13)
        ),
        None
    );
    let t = axis_parameter(
        o,
        DVec3::Y,
        ray(DVec3::new(0.0, 7.0, 5.0), DVec3::X * 1e-12),
    );
    assert_eq!(t, Some(7.0));
    // Almost along the axis: the denominator is about 10⁻¹², too small to trust.
    let grazing = ray(DVec3::new(0.0, 0.0, 1.0), DVec3::new(1.0, 1e-6, 0.0));
    assert_eq!(axis_parameter(o, DVec3::X, grazing), None);
    assert_eq!(axis_parameter(o, DVec3::ZERO, down(1.0, 0.0)), None);
}

#[test]
fn ring_angle_about_a_moved_centre_with_long_rays() {
    let o = DVec3::new(5.0, 5.0, 0.0);
    let slow = |x: f64, y: f64| ray(DVec3::new(x, y, 10.0), DVec3::new(0.0, 0.0, -2.0));
    let a = ring_angle(o, DVec3::Z, slow(6.0, 5.0), slow(5.0, 6.0)).unwrap();
    assert_abs_diff_eq!(a, 90.0, epsilon = 1e-12);
    let a = ring_angle(o, DVec3::Z, slow(6.0, 5.0), slow(4.0, 5.0)).unwrap();
    assert_abs_diff_eq!(a.abs(), 180.0, epsilon = 1e-12);
    let a = ring_angle(o, DVec3::Z * 3.0, slow(5.0, 6.0), slow(6.0, 5.0)).unwrap();
    assert_abs_diff_eq!(a, -90.0, epsilon = 1e-12);
}

#[test]
fn ring_angle_limits() {
    let o = DVec3::ZERO;
    // A ray 10⁻¹³ off the ring's plane gives no point; 10⁻¹² does.
    let flat = ray(DVec3::new(1.0, 0.0, 10.0), DVec3::new(1.0, 0.0, -1e-13));
    assert_eq!(ring_angle(o, DVec3::Z, flat, down(0.0, 1.0)), None);
    let shallow = ray(DVec3::new(1.0, 0.0, -1e-12), DVec3::new(1.0, 0.0, 1e-12));
    let a = ring_angle(o, DVec3::Z, shallow, down(0.0, 1.0)).unwrap();
    assert_abs_diff_eq!(a, 90.0, epsilon = 1e-9);
    // A hit within 10⁻¹² of the centre has no direction.
    assert_eq!(
        ring_angle(o, DVec3::Z, down(1e-12, 0.0), down(0.0, 1.0)),
        None
    );
    assert!(ring_angle(o, DVec3::Z, down(2e-12, 0.0), down(0.0, 1.0)).is_some());
    assert_eq!(
        ring_angle(o, DVec3::ZERO, down(1.0, 0.0), down(0.0, 1.0)),
        None
    );
}

#[test]
fn handle_names_and_labels() {
    for (name, h) in [
        ("u", GizmoHandle::U),
        (" W ", GizmoHandle::W),
        ("N", GizmoHandle::N),
        ("tilt_u", GizmoHandle::TiltU),
        ("ring_u", GizmoHandle::TiltU),
        ("Tilt_W", GizmoHandle::TiltW),
        ("ring_w", GizmoHandle::TiltW),
    ] {
        assert_eq!(GizmoHandle::parse(name), Some(h), "{name}");
    }
    assert_eq!(GizmoHandle::parse("v"), None);
    let labels: Vec<&str> = GizmoHandle::ALL.iter().map(|h| h.label()).collect();
    assert_eq!(
        labels,
        [
            "Move origin along U",
            "Move origin along W",
            "Move origin along the normal",
            "Tilt about U",
            "Tilt about W",
            "Turn about the normal"
        ]
    );
}

#[test]
fn gizmo_shapes_are_arrows_and_rings() {
    assert_eq!(gizmo_size(200.0), 30.0);
    let f = frame();
    let o = f.origin;
    let shapes = gizmo_shapes(&f, 10.0);
    let handles: Vec<GizmoHandle> = shapes.iter().map(|s| s.0).collect();
    assert_eq!(handles, GizmoHandle::ALL);
    assert_eq!(shapes[0].1, vec![o, DVec3::new(11.0, 2.0, 3.0)]);
    assert_eq!(shapes[1].1, vec![o, DVec3::new(1.0, 12.0, 3.0)]);
    assert_eq!(shapes[2].1, vec![o, DVec3::new(1.0, 2.0, 13.0)]);
    // Rings of radius 7 with 48 segments: about U from w towards n, about W from n towards u.
    let (tilt_u, tilt_w) = (&shapes[3].1, &shapes[4].1);
    assert_eq!(tilt_u.len(), 49);
    let h = 7.0 * std::f64::consts::FRAC_1_SQRT_2;
    assert_abs_diff_eq!(tilt_u[0], o + DVec3::Y * 7.0, epsilon = 1e-12);
    assert_abs_diff_eq!(tilt_u[6], o + DVec3::new(0.0, h, h), epsilon = 1e-12);
    assert_abs_diff_eq!(tilt_u[12], o + DVec3::Z * 7.0, epsilon = 1e-12);
    assert_abs_diff_eq!(tilt_u[48], tilt_u[0], epsilon = 1e-12);
    assert_abs_diff_eq!(tilt_w[6], o + DVec3::new(h, 0.0, h), epsilon = 1e-12);
    assert_abs_diff_eq!(tilt_w[12], o + DVec3::X * 7.0, epsilon = 1e-12);
    // The ring about N, of the same radius, from u towards w.
    let turn_n = &shapes[5].1;
    assert_abs_diff_eq!(turn_n[0], o + DVec3::X * 7.0, epsilon = 1e-12);
    assert_abs_diff_eq!(turn_n[12], o + DVec3::Y * 7.0, epsilon = 1e-12);
}

fn flat(p: DVec3) -> (f64, f64) {
    (p.x, p.y)
}

fn line(h: GizmoHandle, a: (f64, f64), b: (f64, f64)) -> (GizmoHandle, Vec<DVec3>) {
    (
        h,
        vec![DVec3::new(a.0, a.1, 0.0), DVec3::new(b.0, b.1, 0.0)],
    )
}

#[test]
fn handle_under_the_pointer_by_distance_to_its_segments() {
    let shapes = [line(GizmoHandle::U, (10.0, 10.0), (30.0, 10.0))];
    let at = |x: f64, y: f64, tol: f64| gizmo_handle_at(&shapes, flat, x, y, tol);
    assert_eq!(at(20.0, 13.0, 5.0), Some(GizmoHandle::U));
    assert_eq!(at(20.0, 16.0, 5.0), None);
    // Past the end the distance is to the end point; the tolerance itself still hits.
    assert_eq!(at(35.0, 10.0, 5.0), Some(GizmoHandle::U));
    assert_eq!(at(5.0, 10.0, 5.0), Some(GizmoHandle::U));
    assert_eq!(at(36.0, 10.0, 5.0), None);
    assert_eq!(at(20.0, 10.0, 0.0), Some(GizmoHandle::U));
    // An oblique segment (5, 3)–(15, 23): the nearest point to (15, 3) is (7, 7), √80 away.
    let oblique = [line(GizmoHandle::W, (5.0, 3.0), (15.0, 23.0))];
    let d = 80f64.sqrt();
    assert_eq!(
        gizmo_handle_at(&oblique, flat, 15.0, 3.0, d + 1e-9),
        Some(GizmoHandle::W)
    );
    assert_eq!(gizmo_handle_at(&oblique, flat, 15.0, 3.0, d - 1e-9), None);
    // The same from the other side, (5, 23): nearest (13, 19).
    assert_eq!(
        gizmo_handle_at(&oblique, flat, 5.0, 23.0, d + 1e-9),
        Some(GizmoHandle::W)
    );
    assert_eq!(gizmo_handle_at(&oblique, flat, 5.0, 23.0, d - 1e-9), None);
    // A segment of zero length is a point.
    let dot = [line(GizmoHandle::N, (4.0, 4.0), (4.0, 4.0))];
    assert_eq!(
        gizmo_handle_at(&dot, flat, 4.0, 7.0, 3.0),
        Some(GizmoHandle::N)
    );
    assert_eq!(gizmo_handle_at(&dot, flat, 4.0, 7.5, 3.0), None);
    assert_eq!(gizmo_handle_at(&[], flat, 4.0, 7.0, 3.0), None);
}

#[test]
fn the_nearest_handle_wins_and_ties_keep_the_first() {
    let shapes = [
        line(GizmoHandle::U, (0.0, 0.0), (20.0, 0.0)),
        line(GizmoHandle::W, (0.0, 4.0), (20.0, 4.0)),
    ];
    let at = |y: f64| gizmo_handle_at(&shapes, flat, 10.0, y, 5.0);
    assert_eq!(at(1.0), Some(GizmoHandle::U));
    assert_eq!(at(3.0), Some(GizmoHandle::W));
    assert_eq!(at(2.0), Some(GizmoHandle::U));
    assert_eq!(at(-1.0), Some(GizmoHandle::U));
    assert_eq!(at(8.0), Some(GizmoHandle::W));
    // Projected through a camera-like map, the same holds in pixels.
    let shifted = |p: DVec3| (p.x * 2.0 + 100.0, 50.0 - p.y * 2.0);
    assert_eq!(
        gizmo_handle_at(&shapes, shifted, 120.0, 44.0, 3.0),
        Some(GizmoHandle::W)
    );
    assert_eq!(
        gizmo_handle_at(&shapes, shifted, 120.0, 49.0, 3.0),
        Some(GizmoHandle::U)
    );
}

#[test]
fn dragging_arrows_moves_the_origin_and_rings_tilt_the_normal() {
    let f = frame();
    // U: from x = 4 to x = 9 moves the origin by 5 along x̂.
    assert_eq!(
        gizmo_drag(&f, GizmoHandle::U, down(4.0, 2.0), down(9.0, 2.0)),
        Some(GizmoChange::Origin(DVec3::new(6.0, 2.0, 3.0)))
    );
    assert_eq!(
        gizmo_drag(&f, GizmoHandle::W, down(1.0, 5.0), down(1.0, 3.0)),
        Some(GizmoChange::Origin(DVec3::new(1.0, 0.0, 3.0)))
    );
    // N: rays along ŷ at heights 7 and 9.
    let across = |z: f64| ray(DVec3::new(1.0, -50.0, z), DVec3::Y);
    assert_eq!(
        gizmo_drag(&f, GizmoHandle::N, across(7.0), across(9.0)),
        Some(GizmoChange::Origin(DVec3::new(1.0, 2.0, 5.0)))
    );
    assert_eq!(
        gizmo_drag(&f, GizmoHandle::N, down(1.0, 2.0), down(1.0, 3.0)),
        None
    );
    // Tilt about U by 90°: the normal ẑ turns to −ŷ and W to ẑ; U stays.
    let along = |y: f64, z: f64| ray(DVec3::new(-10.0, y, z), DVec3::X);
    let Some(GizmoChange::Turn(t)) =
        gizmo_drag(&f, GizmoHandle::TiltU, along(3.0, 3.0), along(2.0, 4.0))
    else {
        panic!("a tilt turns the frame");
    };
    assert_abs_diff_eq!(t.n, DVec3::NEG_Y, epsilon = 1e-12);
    assert_abs_diff_eq!(t.w, DVec3::Z, epsilon = 1e-12);
    assert_abs_diff_eq!(t.u, DVec3::X, epsilon = 1e-12);
    assert_eq!(t.origin, f.origin);
    // Turn about N by 90° (rays down from x̂ to ŷ about the origin): U turns to ŷ, the normal
    // stays.
    let Some(GizmoChange::Turn(t)) =
        gizmo_drag(&f, GizmoHandle::TurnN, down(2.0, 2.0), down(1.0, 3.0))
    else {
        panic!("a turn about the normal turns the frame");
    };
    assert_abs_diff_eq!(t.u, DVec3::Y, epsilon = 1e-12);
    assert_abs_diff_eq!(t.w, DVec3::NEG_X, epsilon = 1e-12);
    assert_abs_diff_eq!(t.n, DVec3::Z, epsilon = 1e-12);
    assert_abs_diff_eq!(t.angles(), DVec3::new(0.0, 0.0, 90.0), epsilon = 1e-9);
    // A ray down runs in the plane of the upright ring about W.
    assert_eq!(
        gizmo_drag(&f, GizmoHandle::TiltW, down(1.0, 2.0), down(1.0, 3.0)),
        None
    );
}
