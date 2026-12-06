// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: LGPL-3.0-or-later

//! Exact checks of the watertight test (ROADMAP §6.2: the nightly mutation run must find these
//! functions covered).

use super::*;

#[test]
fn welding_is_to_a_nanometre_not_to_a_millimetre() {
    // A small open triangle stays open: its corners 0.3 mm apart are not welded together.
    let tri = TriMesh {
        positions: vec![
            DVec3::ZERO,
            DVec3::new(0.3, 0.0, 0.0),
            DVec3::new(0.0, 0.3, 0.0),
        ],
        triangles: vec![[0, 1, 2]],
        edges: Vec::new(),
    };
    assert!(!tri.is_watertight());
}
