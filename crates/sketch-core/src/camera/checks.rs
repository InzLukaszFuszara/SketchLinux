// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: LGPL-3.0-or-later

//! Exact checks of the plane view and pointer rays (ROADMAP §6.2: the nightly mutation run must
//! find these functions covered).

use approx::assert_abs_diff_eq;

use super::*;
use crate::{Frame, Pov};

#[test]
fn looking_at_a_plane_puts_its_axes_on_the_screen() {
    let f = Frame::new(DVec3::new(5.0, 6.0, 7.0), Pov::FRONT).unwrap();
    let q = look_at_plane(&f);
    assert_abs_diff_eq!(q * DVec3::X, f.u, epsilon = 1e-12);
    assert_abs_diff_eq!(q * DVec3::Y, f.w, epsilon = 1e-12);
    assert_abs_diff_eq!(q * DVec3::Z, f.n, epsilon = 1e-12);
    assert_abs_diff_eq!(q.length(), 1.0, epsilon = 1e-12);
}

#[test]
fn the_ray_through_the_centre_runs_from_the_eye_side_to_the_pivot() {
    for orthographic in [false, true] {
        let cam = Camera {
            pivot: DVec3::new(100.0, 50.0, -20.0),
            orthographic,
            ..Camera::default()
        };
        let r = cam.ray(400.0, 300.0, 800.0, 600.0);
        let to_pivot = cam.pivot - r.origin;
        assert!(r.dir.length() > 1.0);
        assert!(to_pivot.dot(r.dir) > 0.0);
        assert!(
            to_pivot.normalize().cross(r.dir.normalize()).length() < 1e-6,
            "{orthographic}: {r:?}"
        );
        let (_, _, back) = cam.axes();
        assert_abs_diff_eq!(r.dir.normalize(), -back, epsilon = 1e-6);
    }
}

#[test]
fn a_drag_between_opposite_points_turns_only_above_the_tolerance() {
    // |q| = 10⁻¹³ < 10⁻¹²: no rotation.
    assert_eq!(
        drag_quaternion(DVec3::X, DVec3::new(-1.0, 1e-13, 0.0)),
        DQuat::IDENTITY
    );
    // |q| = 10⁻¹² exactly: half a turn about Z.
    let q = drag_quaternion(DVec3::X, DVec3::new(-1.0, 1e-12, 0.0));
    assert_eq!(q, DQuat::from_xyzw(0.0, 0.0, 1.0, 0.0));
}

#[test]
fn slerp_keeps_a_right_angle_on_its_own_side() {
    // dot = 0: the second orientation is not flipped, so halfway is +90° about X.
    let half = slerp(DQuat::IDENTITY, DQuat::from_xyzw(1.0, 0.0, 0.0, 0.0), 0.5);
    let r = std::f64::consts::FRAC_1_SQRT_2;
    assert_abs_diff_eq!(half.x, r, epsilon = 1e-15);
    assert_abs_diff_eq!(half.w, r, epsilon = 1e-15);
}

#[test]
fn slerp_of_nearly_equal_orientations_interpolates_linearly() {
    // 10⁻⁷ rad apart: below the slerp threshold; 30 % of the way is 3·10⁻⁸ rad.
    let q = slerp(DQuat::IDENTITY, DQuat::from_rotation_z(1e-7), 0.3);
    assert_abs_diff_eq!(q.z, (1.5e-8f64).sin(), epsilon = 1e-20);
    assert_abs_diff_eq!(q.w, 1.0, epsilon = 1e-15);
    assert_abs_diff_eq!(q.length(), 1.0, epsilon = 1e-15);
}

#[test]
fn levelling_leaves_a_view_straight_down_alone_up_to_the_tolerance() {
    // Tilted just enough that |back × Z| = 10⁻⁹ exactly, and rolled by 0.3 rad.
    let tilt = f64::from_bits(4_472_406_533_629_990_550);
    let rolled = DQuat::from_rotation_x(tilt) * DQuat::from_rotation_z(0.3);
    assert_eq!((rolled * DVec3::Z).cross(DVec3::Z).length(), 1e-9);
    let mut cam = Camera {
        orientation: rolled,
        ..Camera::default()
    };
    cam.level_horizon();
    assert_eq!(cam.orientation, rolled);
    // Tilted twice as much, the roll is removed.
    let more = DQuat::from_rotation_x(2.0 * tilt) * DQuat::from_rotation_z(0.3);
    let mut cam = Camera {
        orientation: more,
        ..Camera::default()
    };
    cam.level_horizon();
    assert_ne!(cam.orientation, more);
}

#[test]
fn looking_at_a_plane_keeps_the_side_the_camera_is_on() {
    let f = Frame::new(DVec3::new(5.0, 6.0, 7.0), Pov::new(0.0, 0.0, 100.0)).unwrap();
    // In front (and edge-on): the front view.
    for back in [f.n, f.n + f.u * 3.0, f.u] {
        let q = look_at_plane_from(&f, back);
        assert_abs_diff_eq!(q * DVec3::Z, f.n, epsilon = 1e-12);
        assert_abs_diff_eq!(q * DVec3::X, f.u, epsilon = 1e-12);
    }
    // Behind: the camera stays behind, W up and U to the left, still a rotation.
    for back in [-f.n, -f.n + f.w * 3.0] {
        let q = look_at_plane_from(&f, back);
        assert_abs_diff_eq!(q * DVec3::Z, -f.n, epsilon = 1e-12);
        assert_abs_diff_eq!(q * DVec3::Y, f.w, epsilon = 1e-12);
        assert_abs_diff_eq!(q * DVec3::X, -f.u, epsilon = 1e-12);
        assert_abs_diff_eq!(q.length(), 1.0, epsilon = 1e-12);
    }
    // Just past edge-on on either side.
    assert_abs_diff_eq!(
        look_at_plane_from(&f, f.u - f.n * 1e-6) * DVec3::Z,
        -f.n,
        epsilon = 1e-12
    );
    assert_abs_diff_eq!(
        look_at_plane_from(&f, f.u - f.n * 1e-12) * DVec3::Z,
        f.n,
        epsilon = 1e-12
    );
}
