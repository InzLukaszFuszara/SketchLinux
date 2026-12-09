// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exact checks of the see-through items.

use std::sync::Arc;

use sketch_core::{Pov, SlabMode};

use super::*;
use crate::model::{Id, Object, ObjectKind};
use crate::pick::SlabPick;
use crate::polymesh::PolyMesh;

const BOX: Id = Id(200);

fn with_box() -> DocumentState {
    let mut st = DocumentState::default();
    st.objects.insert(
        BOX,
        Object {
            name: "Box".into(),
            kind: ObjectKind::Body(Arc::new(PolyMesh::cuboid(DVec3::ZERO, DVec3::splat(10.0)))),
            parent: None,
            transform: glam::DAffine3::IDENTITY,
            tags: BTreeSet::new(),
            mjcf: None,
        },
    );
    st
}

fn vertex_at(st: &DocumentState, p: DVec3) -> ElementRef {
    let m = st.mesh(BOX).unwrap();
    let v = m.vertices.iter().find(|v| v.pos == p).unwrap().id;
    ElementRef::Vertex { body: BOX, v }
}

fn select(st: &DocumentState, sel: &mut Selection, elements: Vec<ElementRef>) {
    sel.pick(
        st,
        PickMethod::Elements {
            elements,
            how: "test".into(),
        },
        None,
    )
    .unwrap();
}

fn floor_slab(height: f64, depth: f64) -> Slab {
    Slab::new(
        DVec3::new(0.0, 0.0, height),
        Pov::FLOOR_PLAN,
        depth,
        SlabMode::Centred,
    )
    .unwrap()
}

#[test]
fn selection_splits_at_the_slab() {
    let st = with_box();
    let mut sel = Selection::default();
    let (low, high) = (
        vertex_at(&st, DVec3::ZERO),
        vertex_at(&st, DVec3::splat(10.0)),
    );
    select(&st, &mut sel, vec![low, high, ElementRef::Object(BOX)]);
    let none = see_through(&st, &sel, None, None);
    assert_eq!(none.selected.len(), 2);
    assert!(none.selected.iter().all(|m| m.inside));
    assert!(none.elsewhere.is_empty() && none.affected.is_empty() && none.ghosts.is_empty());
    let slab = floor_slab(0.0, 4.0);
    let s = see_through(&st, &sel, Some(&slab), None);
    assert_eq!(s.selected.len(), 1);
    assert_eq!(s.selected[0].element, low);
    assert_eq!(s.selected[0].point, DVec3::ZERO);
    assert_eq!(s.elsewhere.len(), 1);
    assert_eq!(s.elsewhere[0].element, high);
    assert!(!s.elsewhere[0].inside);
}

#[test]
fn marker_points_of_elements() {
    let st = with_box();
    let (a, b) = (vertex_at(&st, DVec3::ZERO), vertex_at(&st, DVec3::X * 10.0));
    let (ElementRef::Vertex { v: va, .. }, ElementRef::Vertex { v: vb, .. }) = (a, b) else {
        unreachable!()
    };
    let edge = ElementRef::Edge {
        body: BOX,
        a: va.min(vb),
        b: va.max(vb),
    };
    assert_eq!(element_point(&st, &a), Some(DVec3::ZERO));
    assert_eq!(element_point(&st, &edge), Some(DVec3::new(5.0, 0.0, 0.0)));
    let m = st.mesh(BOX).unwrap();
    let top = m
        .faces
        .iter()
        .find(|f| f.verts.iter().all(|v| m.position(*v).unwrap().z == 10.0))
        .unwrap();
    let face = ElementRef::Face {
        body: BOX,
        f: top.id,
    };
    assert_eq!(element_point(&st, &face), Some(DVec3::new(5.0, 5.0, 10.0)));
    assert_eq!(element_point(&st, &ElementRef::Object(BOX)), None);
    assert_eq!(element_point(&st, &ElementRef::Tag(Id(1))), None);
}

#[test]
fn a_previewed_move_moves_the_selected_vertices() {
    let st = with_box();
    let mut sel = Selection::default();
    let m = st.mesh(BOX).unwrap();
    let bottom = m
        .faces
        .iter()
        .find(|f| f.verts.iter().all(|v| m.position(*v).unwrap().z == 0.0))
        .unwrap();
    let face = ElementRef::Face {
        body: BOX,
        f: bottom.id,
    };
    let corner = vertex_at(&st, DVec3::ZERO);
    select(&st, &mut sel, vec![face, corner, ElementRef::Object(BOX)]);
    assert!(see_through(&st, &sel, None, None).affected.is_empty());
    let delta = DVec3::new(0.0, 0.0, 3.0);
    let s = see_through(&st, &sel, None, Some(DAffine3::from_translation(delta)));
    // The four corners of the face, then the box's other four: each vertex only once.
    assert_eq!(s.affected.len(), 8);
    for m in &s.affected {
        assert_eq!(m.weight, 1.0);
        assert_eq!(m.moved, m.point + delta);
    }
    assert!(s.affected[..4].iter().all(|m| m.point.z == 0.0));
    assert!(s.affected[4..].iter().all(|m| m.point.z == 10.0));
    // A rotation moves each point by the transform.
    let turn = DAffine3::from_rotation_z(std::f64::consts::FRAC_PI_2);
    let s = see_through(&st, &sel, None, Some(turn));
    for m in &s.affected {
        assert!((m.moved - turn.transform_point3(m.point)).length() < 1e-12);
    }
    // An edge brings both of its ends.
    let (ElementRef::Vertex { v: a, .. }, ElementRef::Vertex { v: b, .. }) =
        (corner, vertex_at(&st, DVec3::Z * 10.0))
    else {
        unreachable!()
    };
    let mut sel = Selection::default();
    select(
        &st,
        &mut sel,
        vec![ElementRef::Edge {
            body: BOX,
            a: a.min(b),
            b: a.max(b),
        }],
    );
    let s = see_through(&st, &sel, None, Some(DAffine3::from_translation(delta)));
    assert_eq!(s.affected.len(), 2);
    // A lone vertex moves by the whole delta.
    let mut sel = Selection::default();
    select(&st, &mut sel, vec![corner]);
    let s = see_through(&st, &sel, None, Some(DAffine3::from_translation(delta)));
    assert_eq!(s.affected.len(), 1);
    assert_eq!(s.affected[0].moved, delta);
    // A face alone brings its four corners.
    let mut sel = Selection::default();
    select(&st, &mut sel, vec![face]);
    let s = see_through(&st, &sel, None, Some(DAffine3::from_translation(delta)));
    assert_eq!(s.affected.len(), 4);
    assert!(s.affected.iter().all(|m| m.point.z == 0.0));
    // A face that no longer exists brings nothing.
    let mut sel = Selection::default();
    select(&st, &mut sel, vec![ElementRef::Face { body: BOX, f: 999 }]);
    assert!(
        see_through(&st, &sel, None, Some(DAffine3::from_translation(delta)))
            .affected
            .is_empty()
    );
}

#[test]
fn ghosts_of_earlier_slab_picks() {
    let st = with_box();
    let mut sel = Selection::default();
    let pick = |h: f64| PickMethod::Slab {
        slab: SlabPick {
            origin: DVec3::new(3.0, 4.0, h),
            pov: Pov::FLOOR_PLAN,
            depth: 4.0,
            placement: SlabMode::Centred,
        },
        crossing: false,
    };
    for h in [0.0, 5.0, 5.0, 10.0] {
        sel.pick(&st, pick(h), None).unwrap();
    }
    // The same slab picked twice is one ghost; the current one is none (its origin elsewhere
    // on the same plane still counts as the same slab).
    let current = floor_slab(10.0, 4.0);
    let s = see_through(&st, &sel, Some(&current), None);
    let heights: Vec<f64> = s.ghosts.iter().map(|g| g.frame.origin.z).collect();
    assert_eq!(heights, vec![0.0, 5.0]);
    assert_eq!(see_through(&st, &sel, None, None).ghosts.len(), 3);
    // A deeper slab at the same height is another slab.
    let deeper = floor_slab(10.0, 6.0);
    assert_eq!(see_through(&st, &sel, Some(&deeper), None).ghosts.len(), 3);
    // A nanometre higher is still the same slab; just above that, another one.
    assert_eq!(
        see_through(&st, &sel, Some(&floor_slab(10.0 + 5e-10, 4.0)), None)
            .ghosts
            .len(),
        2
    );
    assert_eq!(
        see_through(&st, &sel, Some(&floor_slab(1e-9, 4.0)), None)
            .ghosts
            .len(),
        3
    );
    // A turned slab through the same point is another slab.
    let turned = Slab::new(
        DVec3::new(0.0, 0.0, 10.0),
        Pov::FRONT,
        4.0,
        SlabMode::Centred,
    )
    .unwrap();
    assert_eq!(see_through(&st, &sel, Some(&turned), None).ghosts.len(), 3);
    // A pick with an invalid slab leaves no ghost.
    let mut sel = Selection::default();
    sel.pick(
        &st,
        PickMethod::Slab {
            slab: SlabPick {
                origin: DVec3::ZERO,
                pov: Pov::new(f64::NAN, 0.0, 0.0),
                depth: 4.0,
                placement: SlabMode::Centred,
            },
            crossing: false,
        },
        None,
    )
    .ok();
    assert!(see_through(&st, &sel, None, None).ghosts.is_empty());
}

#[test]
fn the_slab_is_in_use_when_shown_or_picked_with() {
    let mut st = with_box();
    let mut sel = Selection::default();
    assert!(slab_in_use(&st, &sel).is_none());
    st.section.mode = "x-ray".into();
    assert_eq!(slab_in_use(&st, &sel), st.section_slab());
    st.section.mode = "off".into();
    sel.pick(
        &st,
        PickMethod::Slab {
            slab: SlabPick::of_section(&st).unwrap(),
            crossing: false,
        },
        None,
    )
    .unwrap();
    assert_eq!(slab_in_use(&st, &sel), st.section_slab());
    // The slab follows the active plane.
    st.planes.get_mut(&st.active_plane).unwrap().origin.z = 7.0;
    assert_eq!(slab_in_use(&st, &sel).unwrap().frame.origin.z, 7.0);
}
