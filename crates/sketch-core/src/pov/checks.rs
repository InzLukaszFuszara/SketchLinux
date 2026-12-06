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
