// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: LGPL-3.0-or-later

//! Exact checks of POV vectors and nudges (ROADMAP §6.2: the nightly mutation run must find
//! these functions covered).

use super::*;

#[test]
fn a_nudge_is_a_tenth_of_the_scale() {
    assert_eq!(nudge_step(1000.0), 100.0);
    assert_eq!(nudge_step(25.0), 2.5);
}

#[test]
fn every_coordinate_of_the_pov_vector() {
    // V = s · (−p_z/100, p_y/100, 1 + pₓ/100).
    let v = Pov::new(10.0, 20.0, 30.0).vector(100.0).unwrap();
    assert!((v - DVec3::new(-30.0, 20.0, 110.0)).length() < 1e-12, "{v}");
    let v = Pov::new(-50.0, -40.0, 70.0).vector(1000.0).unwrap();
    assert!(
        (v - DVec3::new(-700.0, -400.0, 500.0)).length() < 1e-9,
        "{v}"
    );
}

#[test]
fn zero_length_ends_just_below_epsilon() {
    // |v| = 10⁻¹² exactly (x = −100 cancels the 1): long enough.
    let pov = Pov::new(-100.0, 0.0, 9.999999999999999e-11);
    assert_eq!(pov.direction().unwrap(), DVec3::Z);
    assert!(Pov::new(-100.0, 0.0, 9e-11).direction().is_err());
    assert!(Pov::canonical_from_normal(DVec3::new(1e-12, 0.0, 0.0)).is_ok());
    assert!(Pov::canonical_from_normal(DVec3::new(9e-13, 0.0, 0.0)).is_err());
}

#[test]
fn a_tilt_of_exactly_the_tolerance_has_a_rising_direction() {
    // |(m_x, m_y)| = 10⁻⁹ exactly: still tilted.
    let barely = Pov::new(0.0, 0.0, 1.0000000000000001e-7).tilt().unwrap();
    assert!(barely.rising_towards.is_some());
    // |m_z| = 10⁻⁹ exactly: still rising.
    let steep = Pov::new(-99.99999990000285, 0.0, 99.9971550008638)
        .tilt()
        .unwrap();
    assert!(steep.rising_towards.is_some());
    let flat = Pov::new(0.0, 0.0, 1e-8).tilt().unwrap();
    assert!(flat.rising_towards.is_none());
}
