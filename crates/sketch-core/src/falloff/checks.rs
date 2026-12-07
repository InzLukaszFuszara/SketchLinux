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

#[test]
fn rings_are_closed_ellipses_at_the_radius() {
    let f = floor(DVec3::new(1.0, 2.0, 3.0));
    let a = DVec3::new(2.0, 0.5, 5.0);
    let ring = soft_ring(&f, a, 3.0, 8);
    assert_eq!(ring.len(), 9);
    assert_eq!(ring[0], ring[8]);
    assert_eq!(ring[0], DVec3::new(7.0, 2.0, 3.0));
    assert!((ring[2] - DVec3::new(1.0, 3.5, 3.0)).length() < 1e-12);
    assert!((ring[4] - DVec3::new(-5.0, 2.0, 3.0)).length() < 1e-12);
    for p in &ring {
        assert!((soft_distance(&f, a, *p) - 3.0).abs() < 1e-12);
        assert_eq!(p.z, 3.0);
    }
    // At least a triangle.
    assert_eq!(soft_ring(&f, a, 1.0, 0).len(), 4);
    assert_eq!(soft_ring(&f, a, 1.0, 3).len(), 4);
}

#[test]
fn dragging_a_ring_ignores_the_normal() {
    let f = floor(DVec3::new(1.0, 2.0, 3.0));
    let a = DVec3::new(2.0, 1.0, 5.0);
    assert_eq!(ring_radius_at(&f, a, DVec3::new(7.0, 2.0, 40.0)), 3.0);
    assert_eq!(ring_radius_at(&f, a, DVec3::new(1.0, 6.0, -9.0)), 4.0);
    assert_eq!(ring_radius_at(&f, a, DVec3::new(1.0, 2.0, 3.0)), 0.0);
}

#[test]
fn dragging_a_ring_along_a_ray() {
    let f = floor(DVec3::new(1.0, 2.0, 3.0));
    let a = DVec3::new(2.0, 1.0, 1.0);
    // Straight down onto (7, 2, 3): 6 mm along U with a_u = 2 gives radius 3.
    let down = DVec3::new(0.0, 0.0, -1.0);
    assert_eq!(
        ring_radius_on_ray(&f, a, DVec3::new(7.0, 2.0, 13.0), down),
        Some(3.0)
    );
    // From below, looking up.
    assert_eq!(
        ring_radius_on_ray(&f, a, DVec3::new(1.0, 6.0, -7.0), -down),
        Some(4.0)
    );
    // A slanted ray: from (0, 2, 5) along (1, 0, -1) it meets the plane at (2, 2, 3).
    let r = ring_radius_on_ray(&f, a, DVec3::new(0.0, 2.0, 5.0), DVec3::new(1.0, 0.0, -1.0));
    assert!((r.unwrap() - 0.5).abs() < 1e-12);
    // The parameter along the ray is divided by the ray's slope: (0, 2, 5) + 1·(2, 0, −2).
    let r = ring_radius_on_ray(&f, a, DVec3::new(0.0, 2.0, 5.0), DVec3::new(2.0, 0.0, -2.0));
    assert!((r.unwrap() - 0.5).abs() < 1e-12);
    // Nearly along the plane still meets it, far away.
    let far = ring_radius_on_ray(
        &f,
        a,
        DVec3::new(1.0, 2.0, 1.0),
        DVec3::new(1.0, 0.0, 1e-12),
    );
    assert!(far.unwrap() > 1e11);
    // Exactly along the plane, from either side.
    assert_eq!(
        ring_radius_on_ray(&f, a, DVec3::new(0.0, 0.0, 1.0), DVec3::X),
        None
    );
    // Along the plane, or pointing away from it.
    assert_eq!(
        ring_radius_on_ray(&f, a, DVec3::new(0.0, 0.0, 5.0), DVec3::X),
        None
    );
    assert_eq!(
        ring_radius_on_ray(&f, a, DVec3::new(0.0, 0.0, 5.0), -down),
        None
    );
    // A ray starting on the plane.
    assert_eq!(
        ring_radius_on_ray(&f, a, DVec3::new(5.0, 2.0, 3.0), down),
        Some(2.0)
    );
}
