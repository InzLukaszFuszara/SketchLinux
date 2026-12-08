// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exact checks of the built-in samples (ROADMAP §6.2: the nightly mutation run must find
//! these functions covered).

use super::*;

#[test]
fn every_sample_opens_with_its_own_body_and_the_slab_at_half_height() {
    let mut faces = Vec::new();
    for name in NAMES {
        let doc = document(name).unwrap_or_else(|| panic!("{name}"));
        assert!(!doc.is_dirty(), "{name}");
        assert!(doc.timeline().features.is_empty(), "{name}");
        let st = doc.state();
        assert_eq!(st.objects.len(), 1, "{name}");
        assert_eq!(st.objects[&BODY].name, name);
        faces.push(st.mesh(BODY).unwrap().faces.len());
    }
    // Different meshes.
    faces.sort_unstable();
    faces.dedup();
    assert_eq!(faces.len(), NAMES.len());
    // The box is 20 mm high: the slab sits at 10 mm.
    assert_eq!(document("box").unwrap().state().section.height, 10.0);
    let torus = document("torus").unwrap();
    assert!((torus.state().section.height - 14.0).abs() < 1e-9);
    assert!(document("teapot").is_none());
}

#[test]
fn the_table_sample_holds_a_group_with_two_legs() {
    let doc = document("table").expect("the table sample");
    let st = doc.state();
    let [top, _, def, first, second, group] = TABLE;
    assert_eq!(st.objects[&top].parent, Some(group));
    assert_eq!(st.objects[&first].parent, Some(group));
    assert_eq!(st.objects[&second].parent, Some(group));
    assert_eq!(st.container_of(first), Some(def));
    assert!(!doc.is_dirty());
    assert_eq!(
        crate::editing::open(st, &[], first).expect("opens"),
        vec![group, first]
    );
}
