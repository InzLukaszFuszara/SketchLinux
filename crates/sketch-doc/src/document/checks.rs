// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exact checks of the document's counters, undo memory budget, merging and timeline edits
//! (ROADMAP §6.2: the nightly mutation run must find these functions covered).

use std::sync::Arc;

use glam::DVec3;

use super::*;
use crate::model::{FLOOR_PLAN, ObjectKind};
use crate::ops::TransformKind;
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
    let (op, tops) = doc
        .plan_transform(elements.clone(), frame, array, false)
        .unwrap();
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
    let (op, tops) = doc.plan_transform(objects, frame, array, false).unwrap();
    doc.apply(op).unwrap();
    assert_eq!(tops.len(), 4);
    assert!(tops.iter().all(|t| doc.state().kind_of(t).is_some()));
    // Without copies, no ids.
    let mv = TransformKind::Move { by: DVec3::X };
    let (op, tops) = doc.plan_transform(elements, frame, mv, false).unwrap();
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

/// A 10 mm box at the origin, the floor plan at height 5 with a 4 mm section (3 … 7 mm), and
/// the section scope chosen.
fn box_in_section() -> (Document, Id) {
    let mut doc = Document::new();
    let b = add_box(&mut doc);
    doc.apply(Operation::SetPlaneOrigin {
        plane: FLOOR_PLAN,
        origin: DVec3::new(0.0, 0.0, 5.0),
    })
    .unwrap();
    doc.apply(Operation::SetSection {
        section: crate::model::Section {
            mode: "highlight".into(),
            depth: 4.0,
            isolate: false,
        },
    })
    .unwrap();
    doc.selection.scope = crate::selection::Scope::InSection;
    (doc, b)
}

fn heights(doc: &Document, id: Id) -> (f64, f64) {
    let t = doc.state().world_transform(id);
    doc.state()
        .mesh(id)
        .unwrap()
        .vertices
        .iter()
        .map(|v| t.transform_point3(v.pos).z)
        .fold((f64::MAX, f64::MIN), |(a, b), z| (a.min(z), b.max(z)))
}

#[test]
fn a_move_in_the_section_cuts_the_slab_out_and_moves_the_slice() {
    let (mut doc, b) = box_in_section();
    let frame = doc.state().tool_frame();
    let up = TransformKind::Move {
        by: DVec3::new(0.0, 0.0, 20.0),
    };
    let steps = doc.undo_labels().len();
    let (op, tops) = doc
        .plan_transform(vec![ElementRef::Object(b)], frame, up, false)
        .unwrap();
    let Operation::Transform { cut: Some(cut), .. } = &op else {
        panic!("{op:?}")
    };
    assert_eq!(cut.range, (-2.0, 2.0));
    assert_eq!(cut.pieces.len(), 1);
    assert_eq!(cut.pieces[0].name, "Box slice");
    assert_eq!(tops, [ElementRef::Object(cut.pieces[0].piece)]);
    let slice = cut.pieces[0].piece;
    doc.apply(op).unwrap();
    // One undo step; the box keeps 0 … 3 and 7 … 10, the slice moved from 3 … 7 to 23 … 27.
    assert_eq!(doc.undo_labels().len(), steps + 1);
    assert_eq!(heights(&doc, b), (0.0, 10.0));
    assert_eq!(heights(&doc, slice), (23.0, 27.0));
    assert_eq!(doc.state().objects[&slice].name, "Box slice");
    assert_eq!(doc.state().objects[&slice].parent, None);
    let rest = doc.state().mesh(b).unwrap();
    assert!(
        rest.vertices
            .iter()
            .all(|v| v.pos.z <= 3.0 || v.pos.z >= 7.0)
    );
    assert_eq!(rest.faces.len(), 12);
    rest.validate().unwrap();
    // Undo brings the box back whole.
    doc.undo().unwrap();
    assert!(!doc.state().objects.contains_key(&slice));
    assert_eq!(doc.state().mesh(b).unwrap().faces.len(), 6);
}

#[test]
fn the_selection_follows_the_slice_and_a_drag_cuts_once() {
    let (mut doc, b) = box_in_section();
    let frame = doc.state().tool_frame();
    let face = ElementRef::Face { body: b, f: 0 };
    let st = doc.state().clone();
    doc.selection
        .pick(
            &st,
            PickMethod::Elements {
                elements: vec![ElementRef::Object(b)],
                how: "script".into(),
            },
            None,
        )
        .unwrap();
    let step = TransformKind::Move { by: DVec3::X };
    let mut slices = Vec::new();
    for k in 0..3u64 {
        let elements: Vec<ElementRef> = doc.selection.items().iter().copied().collect();
        let (op, tops) = doc.plan_transform(elements, frame, step, false).unwrap();
        doc.apply_merging(op, 1000 + 16 * k).unwrap();
        if !tops.is_empty() {
            doc.selection.show(tops.iter().copied());
            slices = tops;
        }
    }
    doc.end_merge();
    // One cut, one undo step, one slice moved 3 mm along X.
    assert_eq!(slices.len(), 1);
    let ElementRef::Object(slice) = slices[0] else {
        panic!()
    };
    assert_eq!(doc.state().objects.len(), 2);
    assert_eq!(doc.undo_labels().last(), Some(&"Move"));
    let t = doc.state().world_transform(slice);
    let xs: Vec<f64> = doc
        .state()
        .mesh(slice)
        .unwrap()
        .vertices
        .iter()
        .map(|v| t.transform_point3(v.pos).x)
        .collect();
    assert_eq!(xs.iter().copied().fold(f64::MAX, f64::min), 3.0);
    // The lineage of a cut maps the selected body, and its faces, to the slice.
    let (op, _) = {
        doc.undo().unwrap();
        doc.plan_transform(vec![ElementRef::Object(b), face], frame, step, false)
            .unwrap()
    };
    let lineage = op.apply(&mut doc.state().clone()).unwrap();
    assert_eq!(lineage.split.len(), 2);
    assert!(lineage.split.iter().all(|(_, to)| to.len() == 1));
}

#[test]
fn in_the_section_a_body_wholly_inside_moves_whole_and_one_outside_stays() {
    let (mut doc, b) = box_in_section();
    let far = doc.fresh_id();
    doc.apply(Operation::AddBody {
        id: far,
        name: "Far".into(),
        mesh: Arc::new(PolyMesh::cuboid(
            DVec3::new(0.0, 0.0, 100.0),
            DVec3::splat(10.0),
        )),
        parent: None,
    })
    .unwrap();
    // A section deeper than the box holds it whole.
    let mut section = doc.state().section.clone();
    section.depth = 30.0;
    doc.apply(Operation::SetSection { section }).unwrap();
    let frame = doc.state().tool_frame();
    let up = TransformKind::Move { by: DVec3::Z };
    let both = vec![ElementRef::Object(b), ElementRef::Object(far)];
    let (op, tops) = doc.plan_transform(both, frame, up, false).unwrap();
    assert_eq!(tops, [ElementRef::Object(b)]);
    doc.apply(op).unwrap();
    assert_eq!(doc.state().objects.len(), 2);
    assert_eq!(heights(&doc, b), (1.0, 11.0));
    assert_eq!(heights(&doc, far), (100.0, 110.0));
    // Nothing selected in the slab: refused.
    assert_eq!(
        doc.plan_transform(vec![ElementRef::Object(far)], frame, up, false)
            .err(),
        Some(DocError::NothingInSection)
    );
    // The free scope, copies and arrays do not cut.
    doc.selection.scope = crate::selection::Scope::Free;
    let (op, _) = doc
        .plan_transform(vec![ElementRef::Object(far)], frame, up, false)
        .unwrap();
    assert!(matches!(op, Operation::Transform { cut: None, .. }));
    doc.selection.scope = crate::selection::Scope::InSection;
    // Arrays do not cut; a copy cuts a copy of the slab and keeps the body whole.
    let array = TransformKind::LinearArray {
        axis: sketch_core::Axis::U,
        count: 2,
        spacing: 20.0,
    };
    let (op, _) = doc
        .plan_transform(vec![ElementRef::Object(b)], frame, array, false)
        .unwrap();
    assert!(matches!(op, Operation::Transform { cut: None, .. }));
    let mut section = doc.state().section.clone();
    section.depth = 4.0;
    doc.apply(Operation::SetSection { section }).unwrap();
    let (op, tops) = doc
        .plan_transform(vec![ElementRef::Object(b)], frame, up, true)
        .unwrap();
    let Operation::Transform {
        cut: Some(c), ids, ..
    } = &op
    else {
        panic!("{op:?}")
    };
    assert!(c.keep && ids.is_empty() && c.whole.is_empty());
    assert_eq!(tops, c.results());
    doc.apply(op).unwrap();
    assert_eq!(doc.state().mesh(b).unwrap().faces.len(), 6);
    assert_eq!(doc.state().objects.len(), 3);
}

#[test]
fn the_gizmo_sits_in_the_middle_of_what_a_transform_in_the_section_changes() {
    let (mut doc, b) = box_in_section();
    let box_ref = [ElementRef::Object(b)];
    // The section 3 … 7 mm: the middle of the box (5, 5, 5) lies in it.
    assert_eq!(doc.gizmo_centre(&box_ref), Some(DVec3::splat(5.0)));
    // Moved up to 7 … 11 mm, the gizmo goes to the slab's lower face.
    doc.apply(Operation::SetPlaneOrigin {
        plane: FLOOR_PLAN,
        origin: DVec3::new(0.0, 0.0, 9.0),
    })
    .unwrap();
    assert_eq!(doc.gizmo_centre(&box_ref), Some(DVec3::new(5.0, 5.0, 7.0)));
    doc.selection.scope = crate::selection::Scope::Free;
    assert_eq!(doc.gizmo_centre(&box_ref), Some(DVec3::splat(5.0)));
    assert_eq!(doc.gizmo_centre(&[]), None);
}

#[test]
fn cut_out_makes_the_body_a_group_of_the_rest_and_the_slice() {
    let (mut doc, b) = box_in_section();
    let parent = doc.state().objects[&b].parent;
    let steps = doc.undo_labels().len();
    let (op, tops) = doc.plan_cut_out(&[ElementRef::Object(b)], false).unwrap();
    let Operation::CutOut { cut } = &op else {
        panic!("{op:?}")
    };
    let (group, slice) = (cut.pieces[0].group, cut.pieces[0].piece);
    assert_eq!(tops, [ElementRef::Object(slice)]);
    doc.apply(op).unwrap();
    assert_eq!(doc.undo_labels().len(), steps + 1);
    let st = doc.state();
    assert_eq!(st.objects[&group].kind, ObjectKind::Group);
    assert_eq!(st.objects[&group].name, st.objects[&b].name);
    assert_eq!(st.objects[&group].parent, parent);
    assert_eq!(st.children(Some(group)), vec![b, slice]);
    assert_eq!(heights(&doc, b), (0.0, 10.0));
    assert_eq!(heights(&doc, slice), (3.0, 7.0));
    assert_eq!(doc.state().mesh(b).unwrap().faces.len(), 12);
    assert_eq!(doc.state().mesh(slice).unwrap().faces.len(), 6);
    // Undo brings the box back whole, as it was.
    doc.undo().unwrap();
    assert!(!doc.state().objects.contains_key(&group));
    assert_eq!(doc.state().objects[&b].parent, parent);
    assert_eq!(doc.state().mesh(b).unwrap().faces.len(), 6);
}

#[test]
fn cut_out_of_a_copy_keeps_the_body_and_of_faces_leaves_them_open() {
    let (mut doc, b) = box_in_section();
    let (op, _) = doc.plan_cut_out(&[ElementRef::Object(b)], true).unwrap();
    doc.apply(op).unwrap();
    assert_eq!(doc.state().mesh(b).unwrap().faces.len(), 6);

    let (mut doc, b) = box_in_section();
    let mesh = doc.state().mesh(b).unwrap().clone();
    let index = mesh.vertex_index();
    let side = mesh
        .faces
        .iter()
        .find(|f| mesh.face_normal(f, &index).x < -0.9)
        .unwrap();
    let edges: Vec<ElementRef> = (0..4)
        .map(|i| ElementRef::edge(b, side.verts[i], side.verts[(i + 1) % 4]))
        .collect();
    let (op, tops) = doc.plan_cut_out(&edges, false).unwrap();
    let Operation::CutOut { cut } = &op else {
        panic!("{op:?}")
    };
    assert_eq!(cut.pieces[0].faces, BTreeSet::from([side.id]));
    doc.apply(op).unwrap();
    let ElementRef::Object(slice) = tops[0] else {
        panic!()
    };
    assert_eq!(doc.state().mesh(slice).unwrap().faces.len(), 1);
    assert_eq!(doc.state().mesh(b).unwrap().faces.len(), 7);
}

#[test]
fn cut_out_needs_the_section_and_something_in_it() {
    let mut doc = Document::new();
    let b = add_box(&mut doc);
    assert_eq!(
        doc.plan_cut_out(&[ElementRef::Object(b)], false)
            .unwrap_err(),
        DocError::SectionOff
    );
    let (mut doc, b) = box_in_section();
    doc.apply(Operation::SetPlaneOrigin {
        plane: FLOOR_PLAN,
        origin: DVec3::new(0.0, 0.0, 50.0),
    })
    .unwrap();
    assert_eq!(
        doc.plan_cut_out(&[ElementRef::Object(b)], false)
            .unwrap_err(),
        DocError::NothingInSection
    );
}
