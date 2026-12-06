// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: LGPL-3.0-or-later

//! Exact checks of section slabs (ROADMAP §6.2: the nightly mutation run must find these
//! functions covered).

use super::*;

#[test]
fn mode_names_and_spellings() {
    assert_eq!(SlabMode::Centred.name(), "centred");
    assert_eq!(SlabMode::InFront.name(), "in_front");
    for m in [SlabMode::Centred, SlabMode::InFront] {
        assert_eq!(SlabMode::parse(m.name()), Some(m));
    }
    for s in ["Centered", "center", " centre "] {
        assert_eq!(SlabMode::parse(s), Some(SlabMode::Centred), "{s}");
    }
    for s in ["In front", "in-front", "FRONT"] {
        assert_eq!(SlabMode::parse(s), Some(SlabMode::InFront), "{s}");
    }
    assert_eq!(SlabMode::parse("behind"), None);
}

#[test]
fn ranges_along_the_normal() {
    let at = |depth, mode| Slab::new(DVec3::ZERO, Pov::FLOOR_PLAN, depth, mode).unwrap();
    assert_eq!(at(4.0, SlabMode::Centred).range(), (-2.0, 2.0));
    assert_eq!(at(4.0, SlabMode::InFront).range(), (0.0, 4.0));
    assert_eq!(at(-3.0, SlabMode::Centred).range(), (-0.0, 0.0));
}

#[test]
fn the_tolerance_grows_with_the_depth() {
    // A 1 m slab: tol = 10⁻⁹ · 1001 mm, so 1.0005 µm past the face is inside, 1.002 µm is not.
    let slab = Slab::new(DVec3::ZERO, Pov::FLOOR_PLAN, 1000.0, SlabMode::Centred).unwrap();
    assert!(slab.contains(DVec3::new(0.0, 0.0, 500.0 + 1.0005e-6)));
    assert!(!slab.contains(DVec3::new(0.0, 0.0, 500.0 + 1.002e-6)));
    let front = Slab::new(DVec3::ZERO, Pov::FLOOR_PLAN, 1000.0, SlabMode::InFront).unwrap();
    assert!(front.contains(DVec3::new(0.0, 0.0, -1.0005e-6)));
    assert!(!front.contains(DVec3::new(0.0, 0.0, -1.002e-6)));
    assert!(front.contains(DVec3::new(0.0, 0.0, 1000.0 + 1.0005e-6)));
    assert!(!front.contains_all(&[]));
    assert!(front.contains_all(&[DVec3::Z, DVec3::Z * 2.0]));
    assert!(!front.contains_all(&[DVec3::Z, DVec3::NEG_Z]));
}
