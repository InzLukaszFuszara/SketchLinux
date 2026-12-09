// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exact checks of the document's counters, undo memory budget, merging and timeline edits
//! (ROADMAP §6.2: the nightly mutation run must find these functions covered).

use std::sync::Arc;

use glam::DVec3;

use super::*;
use crate::model::FLOOR_PLAN;
use crate::polymesh::PolyMesh;
use crate::selection::PickMethod;

fn add_box(doc: &mut Document) -> Id {
    let id = doc.fresh_id();
    doc.apply(Operation::AddBody {
        id,
        name: "Box".into(),
        mesh: Arc::new(PolyMesh::cuboid(DVec3::ZERO, DVec3::splat(10.0))),
        parent: None,
    })
    .unwrap();
    id
}

fn rename(id: Id, name: &str) -> Operation {
    Operation::Rename {
        element: ElementRef::Object(id),
        name: name.into(),
    }
}

#[test]
fn the_default_undo_budget_is_256_mib() {
    assert_eq!(DEFAULT_UNDO_BUDGET, 268_435_456);
    assert_eq!(Document::new().undo_budget, DEFAULT_UNDO_BUDGET);
}

#[test]
fn revisions_and_the_saved_state() {
    let mut doc = Document::new();
    assert_eq!((doc.revision(), doc.model_revision()), (0, 0));
    assert!(!doc.is_dirty());
    let b = add_box(&mut doc);
    assert_eq!((doc.revision(), doc.model_revision()), (1, 1));
    assert!(doc.is_dirty());
    doc.mark_saved();
    assert!(!doc.is_dirty());
    // Selecting changes the revision only.
    doc.selection_changed();
    assert_eq!((doc.revision(), doc.model_revision()), (2, 1));
    assert!(!doc.is_dirty());
    doc.apply(rename(b, "Crate")).unwrap();
    assert_eq!((doc.revision(), doc.model_revision()), (3, 2));
    assert!(doc.is_dirty());
    doc.mark_saved();
    doc.mark_unsaved();
    assert!(doc.is_dirty());
    assert_eq!(doc.object_ids(), [b].into_iter().collect());
}

#[test]
fn ids_handed_out_are_remembered() {
    let mut doc = Document::new();
    assert_eq!(doc.issued_ids(), 100);
    let a = doc.fresh_id();
    let b = doc.fresh_id();
    assert_eq!((a, b), (Id(101), Id(102)));
    assert_eq!(doc.issued_ids(), 102);
    doc.set_issued_ids(150);
    assert_eq!(doc.fresh_id(), Id(151));
    doc.set_issued_ids(10);
    assert_eq!(doc.issued_ids(), 151);
}

#[test]
fn a_samples_base_is_its_starting_point() {
    let doc = crate::samples::document("box").unwrap();
    assert_eq!(doc.base().objects.len(), 1);
    assert!(doc.timeline().features.is_empty());
    assert_eq!(doc.base(), doc.state());
}

#[test]
fn undo_memory_is_counted_per_step() {
    let mut doc = Document::new();
    let b = add_box(&mut doc);
    // The first step stored the empty document.
    assert_eq!(doc.undo_bytes(), 0);
    let box_bytes = doc.state().bytes();
    assert!(box_bytes > 256);
    doc.apply(rename(b, "A")).unwrap();
    // The second stored the box and one feature.
    assert_eq!(doc.undo_bytes(), box_bytes + 256);
    doc.apply(rename(b, "B")).unwrap();
    assert_eq!(doc.undo_bytes(), 2 * box_bytes + 256 + 2 * 256);
    doc.undo().unwrap();
    assert_eq!(doc.undo_bytes(), box_bytes + 256);
    assert_eq!(doc.redo_labels(), vec!["Rename"]);
    doc.redo().unwrap();
    assert_eq!(doc.undo_bytes(), 2 * box_bytes + 256 + 2 * 256);
    assert!(doc.redo_labels().is_empty());
}

#[test]
fn the_oldest_steps_go_when_the_budget_is_exceeded() {
    let mut doc = Document::new();
    let b = add_box(&mut doc);
    let step = doc.state().bytes() + 256;
    // The budget of the second and third rename steps.
    doc.undo_budget = (step + 256) + (step + 512);
    doc.apply(rename(b, "A")).unwrap();
    doc.apply(rename(b, "B")).unwrap();
    assert_eq!(doc.undo_labels(), vec!["Add body", "Rename", "Rename"]);
    doc.apply(rename(b, "C")).unwrap();
    // Now over budget: the oldest steps go until it fits exactly.
    assert_eq!(doc.undo_labels(), vec!["Rename", "Rename"]);
    assert_eq!(doc.undo_bytes(), (step + 256) + (step + 512));
    // Even with no budget the last step stays undoable.
    doc.undo_budget = 0;
    doc.apply(rename(b, "D")).unwrap();
    assert_eq!(doc.undo_labels(), vec!["Rename"]);
    assert_eq!(doc.undo_bytes(), step + 3 * 256);
}

#[test]
fn ending_a_drag_starts_a_new_step() {
    let mut doc = Document::new();
    let b = add_box(&mut doc);
    let mv = Operation::Move {
        elements: vec![ElementRef::Object(b)],
        delta: DVec3::X,
        via: Vec::new(),
    };
    doc.apply_merging(mv.clone(), 0).unwrap();
    doc.end_merge();
    doc.apply_merging(mv.clone(), 10).unwrap();
    assert_eq!(doc.undo_labels(), vec!["Add body", "Move", "Move"]);
    doc.apply_merging(mv, 20).unwrap();
    assert_eq!(doc.undo_labels().len(), 3);
    assert_eq!(doc.timeline().features.len(), 3);
}

#[test]
fn deleted_selected_elements_are_reported_once() {
    let mut doc = Document::new();
    let b = add_box(&mut doc);
    let face = ElementRef::Face { body: b, f: 0 };
    let state = doc.state().clone();
    doc.selection
        .pick(
            &state,
            PickMethod::Elements {
                elements: vec![face, ElementRef::Object(b)],
                how: "click".into(),
            },
            None,
        )
        .unwrap();
    let report = doc
        .apply(Operation::Delete {
            elements: vec![face],
        })
        .unwrap();
    assert_eq!(report.vanished, vec![face]);
    // Undo brings it back; redo prunes it again.
    doc.undo().unwrap();
    doc.selection
        .pick(
            &doc.state().clone(),
            PickMethod::Elements {
                elements: vec![face],
                how: "click".into(),
            },
            None,
        )
        .unwrap();
    assert_eq!(doc.redo().unwrap().vanished, vec![face]);
}

#[test]
fn deleting_features_moves_the_marker_only_when_they_were_active() {
    let mut doc = Document::new();
    let b = add_box(&mut doc);
    doc.apply(rename(b, "A")).unwrap();
    doc.apply(rename(b, "B")).unwrap();
    let ids: Vec<Id> = doc.timeline().features.iter().map(|f| f.id).collect();
    doc.rollback_to(2).unwrap();
    // The first inactive feature: the marker stays.
    doc.delete_feature(ids[2]).unwrap();
    assert_eq!(doc.timeline().marker, 2);
    assert_eq!(doc.timeline().features.len(), 2);
    // An active one: the marker follows.
    doc.delete_feature(ids[1]).unwrap();
    assert_eq!(doc.timeline().marker, 1);
    assert_eq!(doc.state().objects[&b].name, "Box");
    assert_eq!(doc.delete_feature(ids[1]), Err(DocError::NoSuchElement));
    assert_eq!(
        doc.edit_feature(ids[0], rename(b, "C")),
        Err(DocError::WrongKind)
    );
    assert_eq!(doc.rollback_to(5), Err(DocError::NoSuchElement));
    assert_eq!(
        doc.active_plane().name,
        doc.state().planes[&FLOOR_PLAN].name
    );
}

#[test]
fn a_construction_plane_whose_input_goes_is_flagged_in_the_timeline() {
    use crate::construct::{Construction, Distance, Input};
    let mut doc = Document::new();
    let body = add_box(&mut doc);
    let plane = doc.fresh_id();
    doc.apply(Operation::AddConstructionPlane {
        id: plane,
        name: "Offset".into(),
        construction: Construction::Offset {
            base: Input::Face { body, f: 1 },
            distance: Distance::Mm(2.0),
        },
        scale: 1000.0,
    })
    .unwrap();
    assert_eq!(doc.timeline().features[1].error, None);
    doc.apply(Operation::Delete {
        elements: vec![ElementRef::Face { body, f: 1 }],
    })
    .unwrap();
    assert_eq!(
        doc.timeline().features[1].error.as_deref(),
        Some("An input of the construction plane is missing")
    );
    assert_eq!(doc.timeline().features[2].error, None);
}

#[test]
fn a_planned_transform_hands_out_ids_for_every_copied_object() {
    use crate::ops::TransformKind;
    let mut doc = Document::new();
    let (a, b) = (add_box(&mut doc), add_box(&mut doc));
    let group = doc.fresh_id();
    doc.apply(Operation::Group {
        id: group,
        name: "G".into(),
        members: vec![a],
    })
    .unwrap();
    let frame = doc.state().tool_frame();
    let elements = vec![
        ElementRef::Object(group),
        ElementRef::Face { body: b, f: 1 },
        ElementRef::Object(b),
    ];
    let array = TransformKind::LinearArray {
        axis: sketch_core::Axis::U,
        count: 3,
        spacing: 20.0,
    };
    let start = doc.issued_ids();
    let (op, tops) = doc.plan_transform(elements.clone(), frame, array, false);
    // Two copies of the group (2 objects) and of the box (1): 6 ids, 4 top-level copies.
    let Operation::Transform { ids, .. } = &op else {
        panic!("{op:?}")
    };
    let expected: Vec<Id> = (1..=6).map(|k| Id(start + k)).collect();
    assert_eq!(ids, &expected);
    assert_eq!(
        tops,
        [1, 3, 4, 6].map(|k| ElementRef::Object(Id(start + k)))
    );
    // The face cannot be copied; with the objects alone the copies are made.
    assert!(doc.apply(op).is_err());
    let objects = vec![ElementRef::Object(group), ElementRef::Object(b)];
    let (op, tops) = doc.plan_transform(objects, frame, array, false);
    doc.apply(op).unwrap();
    assert_eq!(tops.len(), 4);
    assert!(tops.iter().all(|t| doc.state().kind_of(t).is_some()));
    // Without copies, no ids.
    let mv = TransformKind::Move { by: DVec3::X };
    let (op, tops) = doc.plan_transform(elements, frame, mv, false);
    assert!(tops.is_empty());
    assert!(matches!(op, Operation::Transform { ref ids, copy: false, .. } if ids.is_empty()));
}

#[test]
fn a_section_plane_series_spans_the_model_in_one_undoable_step() {
    // The box sample is 20 mm high; the floor plan at height 0, 5 mm apart: 0, 5, 10, 15, 20.
    let mut doc = crate::samples::document("box").unwrap();
    let op = doc.plan_section_series("Slice", Some(5.0)).unwrap();
    doc.apply(op).unwrap();
    let heights: Vec<f64> = doc
        .state()
        .section_planes
        .values()
        .map(|p| p.origin.z)
        .collect();
    assert_eq!(heights, [0.0, 5.0, 10.0, 15.0, 20.0]);
    assert!(doc.state().section_planes.values().all(|p| p.depth == 5.0));
    assert_eq!(doc.state().active_section_plane, None);
    let names: Vec<&str> = doc
        .state()
        .section_planes
        .values()
        .map(|p| p.name.as_str())
        .collect();
    assert_eq!(
        names,
        ["Slice 1", "Slice 2", "Slice 3", "Slice 4", "Slice 5"]
    );
    doc.undo().unwrap();
    assert!(doc.state().section_planes.is_empty());
    // Bad depths, too many planes and an empty model are refused.
    assert_eq!(
        doc.plan_section_series("S", Some(0.0)).err(),
        Some(DocError::SectionDepth)
    );
    assert_eq!(
        doc.plan_section_series("S", Some(0.001)).err(),
        Some(DocError::TooManySectionPlanes)
    );
    let mut empty = Document::default();
    assert_eq!(
        empty.plan_section_series("S", None).err(),
        Some(DocError::NothingToCut)
    );
}

#[test]
fn a_series_refuses_ids_in_use_and_bad_planes() {
    let mut doc = crate::samples::document("box").unwrap();
    let Operation::AddSectionPlanes { mut planes } =
        doc.plan_section_series("S", Some(10.0)).unwrap()
    else {
        panic!("a series adds section planes");
    };
    let mut bad = planes.clone();
    bad[0].1.depth = -1.0;
    assert_eq!(
        doc.apply(Operation::AddSectionPlanes { planes: bad }).err(),
        Some(DocError::SectionDepth)
    );
    planes[1].0 = planes[0].0;
    assert_eq!(
        doc.apply(Operation::AddSectionPlanes { planes }).err(),
        Some(DocError::WrongKind)
    );
}
