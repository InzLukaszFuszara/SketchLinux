// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: LGPL-3.0-or-later

//! Exact checks of the soft-selection metric `[MATH-8.2]`.

use super::*;
use crate::Pov;

fn floor(at: DVec3) -> Frame {
    Frame::new(at, Pov::FLOOR_PLAN).unwrap()
}

#[test]
fn euclidean_with_unit_radii() {
    let f = floor(DVec3::new(1.0, 2.0, 3.0));
    assert_eq!(
        soft_distance(&f, DVec3::ONE, DVec3::new(4.0, 6.0, 3.0)),
        5.0
    );
    assert_eq!(
        soft_distance(&f, DVec3::ONE, DVec3::new(1.0, 2.0, 3.0)),
        0.0
    );
}

#[test]
fn each_radius_scales_its_own_axis() {
    let f = floor(DVec3::ZERO);
    let a = DVec3::new(2.0, 4.0, 8.0);
    assert_eq!(soft_distance(&f, a, DVec3::new(6.0, 0.0, 0.0)), 3.0);
    assert_eq!(soft_distance(&f, a, DVec3::new(0.0, 12.0, 0.0)), 3.0);
    assert_eq!(soft_distance(&f, a, DVec3::new(0.0, 0.0, 24.0)), 3.0);
    assert_eq!(soft_distance(&f, a, DVec3::new(6.0, 16.0, 0.0)), 5.0);
}

#[test]
fn bad_radii_fall_back_to_one() {
    let f = floor(DVec3::ZERO);
    let x = DVec3::new(3.0, 4.0, 0.0);
    for bad in [0.0, -2.0, f64::NAN, f64::INFINITY] {
        assert_eq!(soft_distance(&f, DVec3::new(bad, 1.0, 1.0), x), 5.0);
        assert_eq!(soft_distance(&f, DVec3::new(1.0, bad, 1.0), x), 5.0);
        assert_eq!(
            soft_distance(&f, DVec3::new(1.0, 1.0, bad), DVec3::new(0.0, 0.0, 5.0)),
            5.0
        );
    }
    // A small positive factor is kept, not replaced.
    assert_eq!(
        soft_distance(&f, DVec3::new(0.5, 1.0, 1.0), DVec3::new(1.0, 0.0, 0.0)),
        2.0
    );
}

#[test]
fn radii_follow_the_tilted_frame() {
    // Front plane: U = X, W = Z, N = −Y (or +Y); the W radius stretches world Z.
    let f = Frame::new(DVec3::ZERO, Pov::FRONT).unwrap();
    let a = DVec3::new(1.0, 2.0, 1.0);
    assert!((soft_distance(&f, a, DVec3::new(0.0, 0.0, 4.0)) - 2.0).abs() < 1e-12);
    assert!((soft_distance(&f, a, DVec3::new(0.0, 4.0, 0.0)) - 4.0).abs() < 1e-12);
}
