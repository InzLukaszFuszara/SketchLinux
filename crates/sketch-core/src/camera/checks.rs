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
