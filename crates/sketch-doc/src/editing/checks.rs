// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checks of editing groups and components in place (ROADMAP §7 M3.12): editing paths,
//! placements through open instances, the scene's open context and the document's picks.

use std::f64::consts::FRAC_PI_2;
use std::sync::Arc;

use glam::{DAffine3, DVec3};

use super::*;
use crate::document::Document;
use crate::model::Kind;
use crate::ops::Operation;
use crate::polymesh::PolyMesh;
use crate::scene::{PickedKind, Scene};
use crate::selection::{Filter, Operator, PickMethod};

const LEG: Id = Id(200);
const DEF: Id = Id(201);
const FIRST: Id = Id(202);
const TURNED: Id = Id(203);

/// A leg body (10 mm cube) made into a component; a second instance at x = 50, turned by 90°
/// about X, so that its local Y points along world Z.
fn table() -> Document {
    let mut doc = Document::new();
    for op in [
        Operation::AddBody {
            id: LEG,
            name: "Leg".into(),
            mesh: Arc::new(PolyMesh::cuboid(DVec3::ZERO, DVec3::splat(10.0))),
            parent: None,
        },
        Operation::MakeComponent {
            definition: DEF,
            instance: FIRST,
            name: "Leg".into(),
            members: vec![LEG],
        },
        Operation::PlaceInstance {
            id: TURNED,
            definition: DEF,
            transform: DAffine3::from_translation(DVec3::X * 50.0)
                * DAffine3::from_rotation_x(FRAC_PI_2),
        },
    ] {
        doc.apply(op).unwrap();
    }
    doc
}

fn close(a: DVec3, b: DVec3) -> bool {
    (a - b).length() < 1e-9
}

#[test]
fn placements_continue_through_the_open_instance() {
    let doc = table();
    let st = doc.state();
    // Without an open instance the leg stays in its definition's frame.
    assert_eq!(st.world_transform_via(LEG, &[]), DAffine3::IDENTITY);
    let through = st.world_transform_via(LEG, &[TURNED]);
    assert!(close(
        through.transform_point3(DVec3::Y),
        DVec3::new(50.0, 0.0, 1.0)
    ));
    assert_eq!(
        st.parent_transform_via(LEG, &[TURNED]),
        st.world_transform(TURNED)
    );
    assert_eq!(st.parent_transform_via(LEG, &[]), DAffine3::IDENTITY);
    assert_eq!(st.parent_transform_via(TURNED, &[]), DAffine3::IDENTITY);
    // An instance of another definition does not place the leg.
    assert_eq!(st.world_transform_via(LEG, &[Id(999)]), DAffine3::IDENTITY);
    assert_eq!(st.container_of(TURNED), Some(DEF));
    assert_eq!(st.container_of(LEG), None);
}

#[test]
fn paths_open_through_instances_and_groups() {
    let mut doc = table();
    let group = doc.fresh_id();
    doc.apply(Operation::Group {
        id: group,
        name: "Table".into(),
        members: vec![FIRST, TURNED],
    })
    .unwrap();
    let st = doc.state().clone();
    // From the outliner: the group that holds the instance opens with it.
    assert_eq!(open(&st, &[], TURNED), Ok(vec![group, TURNED]));
    assert_eq!(open(&st, &[group], TURNED), Ok(vec![group, TURNED]));
    assert_eq!(open(&st, &[], LEG), Err(DocError::WrongKind));
    assert_eq!(open(&st, &[], Id(999)), Err(DocError::NoSuchElement));
    assert!(is_valid(&st, &[group, TURNED]));
    assert!(!is_valid(&st, &[TURNED]));
    assert!(!is_valid(&st, &[group, LEG]));
    assert_eq!(valid_prefix(&st, &[group, Id(999)]), vec![group]);
    assert_eq!(container(&st, &[group, TURNED]), Some(DEF));
    assert_eq!(container(&st, &[]), None);
    assert_eq!(names(&st, &[group, TURNED]), vec!["Table", "Leg"]);
}

#[test]
fn objects_inside_a_definition_need_its_instance_open() {
    let mut doc = table();
    let inner = doc.fresh_id();
    doc.apply(Operation::Group {
        id: inner,
        name: "Inner".into(),
        members: vec![LEG],
    })
    .unwrap();
    let st = doc.state().clone();
    assert_eq!(open(&st, &[], inner), Err(DocError::NotInContext));
    assert_eq!(open(&st, &[FIRST], inner), Ok(vec![FIRST, inner]));
    // Re-opening from deeper keeps the part of the path that holds it.
    assert_eq!(open(&st, &[FIRST, inner], inner), Ok(vec![FIRST, inner]));
    assert!(object_in_context(&st, &[FIRST], inner));
    assert!(object_in_context(&st, &[FIRST], LEG));
    assert!(!object_in_context(&st, &[], LEG));
    assert!(!object_in_context(&st, &[FIRST, inner], inner));
    assert!(object_in_context(&st, &[], FIRST));
    assert!(!object_in_context(&st, &[FIRST], TURNED));
}

#[test]
fn context_elements_and_kinds() {
    let doc = table();
    let st = doc.state();
    let face = ElementRef::Face { body: LEG, f: 1 };
    assert!(in_context(st, &[FIRST], &face));
    assert!(!in_context(st, &[], &face));
    assert!(in_context(
        st,
        &[FIRST],
        &ElementRef::Plane(crate::model::FLOOR_PLAN)
    ));
    let all = elements_in_context(st, &[FIRST], |_| true);
    assert!(all.contains(&ElementRef::Object(LEG)));
    assert_eq!(
        all.iter()
            .filter(|e| matches!(e, ElementRef::Face { .. }))
            .count(),
        6
    );
    assert_eq!(
        all.iter()
            .filter(|e| matches!(e, ElementRef::Edge { .. }))
            .count(),
        12
    );
    assert_eq!(
        all.iter()
            .filter(|e| matches!(e, ElementRef::Vertex { .. }))
            .count(),
        8
    );
    let faces = elements_in_context(st, &[FIRST], |k| k == Kind::Face);
    assert_eq!(faces.len(), 6);
    // At the top level, only top-level objects stand for themselves.
    let top = elements_in_context(st, &[], |k| k == Kind::Instance);
    assert_eq!(
        top,
        vec![ElementRef::Object(FIRST), ElementRef::Object(TURNED)]
    );
}

#[test]
fn editing_through_a_turned_instance_moves_along_its_world_axes() {
    let mut doc = table();
    let before = doc.state_hash();
    doc.open(TURNED).unwrap();
    assert_eq!(doc.editing(), &[TURNED]);
    // Vertex 0 sits at the local origin; world +Z through the turned instance is local +Y.
    let v = ElementRef::Vertex { body: LEG, v: 0 };
    doc.apply(Operation::Move {
        elements: vec![v],
        delta: DVec3::Z * 5.0,
        via: Vec::new(),
    })
    .unwrap();
    let local = doc.state().mesh(LEG).unwrap().position(0).unwrap();
    assert!(close(local, DVec3::new(0.0, 5.0, 0.0)));
    // The move is recorded with the path, so the timeline replays it the same way.
    let Operation::Move { via, .. } = &doc.timeline().features.last().unwrap().op else {
        panic!("a move");
    };
    assert_eq!(via, &vec![TURNED]);
    // Every instance shares the change.
    let world = doc
        .state()
        .world_transform_via(LEG, &[TURNED])
        .transform_point3(local);
    assert!(close(world, DVec3::new(50.0, 0.0, 5.0)));
    doc.undo().unwrap();
    assert_eq!(doc.state_hash(), before);
    // Undo does not close what is open.
    assert_eq!(doc.editing(), &[TURNED]);
}

#[test]
fn transforms_through_an_instance_use_its_placement() {
    let mut doc = table();
    doc.open(TURNED).unwrap();
    let frame = crate::model::ToolFrame {
        source: crate::model::FrameSource::World,
        origin: DVec3::ZERO,
        pov: sketch_core::Pov::FLOOR_PLAN,
        scale: 100.0,
        locked: false,
        angles: None,
    };
    let (op, _) = doc
        .plan_transform(
            vec![ElementRef::Object(LEG)],
            frame,
            crate::ops::TransformKind::Move {
                by: DVec3::new(0.0, 0.0, 3.0),
            },
            false,
        )
        .unwrap();
    doc.apply(op).unwrap();
    // The leg's placement in the definition moved along local Y.
    let t = doc.state().objects[&LEG].transform.translation;
    assert!(close(t, DVec3::new(0.0, 3.0, 0.0)), "{t}");
}

#[test]
fn opening_clears_the_selection_and_closing_selects_the_object() {
    let mut doc = table();
    doc.pick(
        PickMethod::Elements {
            elements: vec![ElementRef::Object(FIRST)],
            how: "click".into(),
        },
        None,
    )
    .unwrap();
    let rev = doc.revision();
    doc.open(FIRST).unwrap();
    assert!(doc.selection.items().is_empty());
    assert!(doc.revision() > rev);
    assert_eq!(doc.close(false), Some(FIRST));
    assert!(doc.editing().is_empty());
    assert!(doc.selection.contains(&ElementRef::Object(FIRST)));
    assert_eq!(doc.close(false), None);
    // Closing everything selects the outermost object.
    let group = doc.fresh_id();
    doc.apply(Operation::Group {
        id: group,
        name: "Table".into(),
        members: vec![FIRST, TURNED],
    })
    .unwrap();
    doc.open(FIRST).unwrap();
    assert_eq!(doc.editing(), &[group, FIRST]);
    assert_eq!(doc.close(true), Some(group));
    assert!(doc.editing().is_empty());
    assert_eq!(doc.selection.items().len(), 1);
    assert!(doc.selection.contains(&ElementRef::Object(group)));
}

#[test]
fn picks_stay_inside_the_open_context() {
    let mut doc = table();
    doc.open(FIRST).unwrap();
    let face = ElementRef::Face { body: LEG, f: 1 };
    let n = doc
        .pick(
            PickMethod::Elements {
                elements: vec![face, ElementRef::Object(TURNED)],
                how: "click".into(),
            },
            None,
        )
        .unwrap();
    assert_eq!(n, 1);
    assert!(doc.selection.contains(&face));
    assert!(doc.in_context(&face));
    assert!(!doc.in_context(&ElementRef::Object(TURNED)));
    // All: the objects directly inside, or the kinds already selected.
    doc.pick(PickMethod::All, Some(Operator::Replace)).unwrap();
    assert_eq!(doc.selection.items().len(), 6);
    doc.selection.clear(&doc.state().clone());
    doc.pick(PickMethod::All, None).unwrap();
    assert_eq!(
        doc.selection.items().iter().copied().collect::<Vec<_>>(),
        vec![ElementRef::Object(LEG)]
    );
    doc.selection.filter = Filter::of([Kind::Vertex]);
    doc.pick(PickMethod::All, None).unwrap();
    assert_eq!(doc.selection.items().len(), 8);
    assert!(doc.in_context(&ElementRef::Vertex { body: LEG, v: 0 }));
}

#[test]
fn deleting_the_open_instance_closes_it() {
    let mut doc = table();
    doc.open(TURNED).unwrap();
    doc.apply(Operation::Delete {
        elements: vec![ElementRef::Object(TURNED)],
    })
    .unwrap();
    assert!(doc.editing().is_empty());
    doc.undo().unwrap();
    assert!(doc.editing().is_empty());
    assert_eq!(doc.open(LEG), Err(DocError::WrongKind));
}

#[test]
fn the_scene_dims_everything_but_the_open_placement() {
    let mut doc = table();
    let closed = Scene::build(doc.state(), &[]);
    assert!(closed.dimmed().is_empty());
    let filter = Filter::default();
    // A click on a closed instance picks the instance.
    assert_eq!(
        closed.click_target(doc.state(), &filter, PickedKind::Face, 0),
        Some(ElementRef::Object(FIRST))
    );
    doc.open(FIRST).unwrap();
    let open = Scene::build(doc.state(), doc.editing());
    // The leg's 12 triangles are inside once (FIRST) and dimmed once (TURNED).
    assert_eq!(open.dimmed().len(), 12);
    assert_eq!(open.triangle_objects[0], LEG);
    assert!(open.is_inside(PickedKind::Face, 0));
    assert!(!open.is_inside(PickedKind::Face, 12));
    assert!(open.is_inside(PickedKind::Vertex, 0));
    assert!(!open.is_inside(PickedKind::Vertex, 8));
    assert!(open.is_inside(PickedKind::Edge, 0));
    assert!(!open.is_inside(PickedKind::Edge, 12));
    assert!(!open.is_inside(PickedKind::Face, 999));
    let face = open.triangle_faces[0];
    assert_eq!(
        open.click_target(doc.state(), &filter, PickedKind::Face, 0),
        Some(face)
    );
    assert_eq!(
        open.click_target(doc.state(), &filter, PickedKind::Face, 12),
        None
    );
    // Objects only: the body inside stands for its face.
    let bodies = Filter::of([Kind::Body]);
    assert_eq!(
        open.click_target(doc.state(), &bodies, PickedKind::Face, 0),
        Some(ElementRef::Object(LEG))
    );
    assert_eq!(
        open.click_target(doc.state(), &Filter::of([Kind::Plane]), PickedKind::Face, 0),
        None
    );
    assert_eq!(
        open.element_at(PickedKind::Vertex, 0),
        Some((ElementRef::Vertex { body: LEG, v: 0 }, LEG))
    );
    assert!(open.element_at(PickedKind::Edge, 999).is_none());
    // The selected face is highlighted on the open placement only.
    let selected = [face].into_iter().collect();
    let (tri, _, _) = open.highlight(&selected);
    assert!(tri.iter().all(|&i| i < 12) && !tri.is_empty());
}

#[test]
fn a_click_inside_a_closed_group_reaches_the_element() {
    // Unlike a closed instance, a closed group does not stand for its bodies' faces.
    let mut doc = Document::new();
    let (body, group) = (Id(400), Id(401));
    doc.apply(Operation::AddBody {
        id: body,
        name: "Box".into(),
        mesh: Arc::new(PolyMesh::cuboid(DVec3::ZERO, DVec3::splat(10.0))),
        parent: None,
    })
    .unwrap();
    doc.apply(Operation::Group {
        id: group,
        name: "Group".into(),
        members: vec![body],
    })
    .unwrap();
    let scene = Scene::build(doc.state(), &[]);
    let face = scene.triangle_faces[0];
    assert_eq!(
        scene.click_target(doc.state(), &Filter::default(), PickedKind::Face, 0),
        Some(face)
    );
    assert_eq!(
        scene.click_target(doc.state(), &Filter::of([Kind::Group]), PickedKind::Face, 0),
        Some(ElementRef::Object(group))
    );
}
