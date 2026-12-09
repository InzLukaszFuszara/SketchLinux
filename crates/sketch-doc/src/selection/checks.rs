// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exact checks of the selection: names, its own undo, history edits, pickability and sets
//! (ROADMAP §6.2: the nightly mutation run must find these functions covered).

use std::sync::Arc;

use glam::DVec3;

use super::*;
use crate::model::{SelectionSet, Tag};
use crate::ops::Operation;
use crate::polymesh::PolyMesh;

const BOX: Id = Id(200);

fn with_box() -> DocumentState {
    let mut st = DocumentState::default();
    Operation::AddBody {
        id: BOX,
        name: "Box".into(),
        mesh: Arc::new(PolyMesh::cuboid(DVec3::ZERO, DVec3::splat(10.0))),
        parent: None,
    }
    .apply(&mut st)
    .unwrap();
    st
}

fn face(f: u32) -> ElementRef {
    ElementRef::Face { body: BOX, f }
}

fn elements(e: &[ElementRef]) -> PickMethod {
    PickMethod::Elements {
        elements: e.to_vec(),
        how: "click".into(),
    }
}

#[test]
fn names_of_operators_methods_and_errors() {
    for o in Operator::ALL {
        assert_eq!(Operator::parse(o.name()), Some(o));
    }
    assert_eq!(Operator::Toggle.name(), "toggle");
    assert_eq!(Operator::parse("intersect"), Some(Operator::Intersect));
    assert_eq!(Operator::parse("xor"), None);
    assert_eq!(elements(&[]).name(), "click");
    assert_eq!(PickMethod::All.name(), "all");
    assert_eq!(PickMethod::Grow.name(), "grow");
    assert_eq!(
        PickMethod::Query {
            text: "visible".into()
        }
        .name(),
        "query"
    );
    assert_eq!(
        SelectionError::BadSeed.message_id(),
        "The element to start from does not fit this pick method"
    );
    assert_eq!(
        SelectionError::NoSuchStep.message_id(),
        "There is no such selection step"
    );
    assert_eq!(
        SelectionError::NothingToUndo.message_id(),
        "Nothing to undo"
    );
    let q = query::parse("").unwrap_err();
    assert_eq!(SelectionError::Query(q).message_id(), "The query is empty");
}

#[test]
fn filters_and_set_recipes() {
    assert!(Filter::default().allows(Kind::Edge));
    let faces = Filter::of([Kind::Face]);
    assert!(faces.allows(Kind::Face));
    assert!(!faces.allows(Kind::Edge));
    assert_eq!(faces.0.len(), 1);
    assert!(!SetRecipe::Static { elements: vec![] }.is_live());
    assert!(SetRecipe::Query { text: "x".into() }.is_live());
    assert!(SetRecipe::Steps { steps: vec![] }.is_live());
}

#[test]
fn counts_contents_and_clearing() {
    let st = with_box();
    let mut sel = Selection::default();
    sel.pick(
        &st,
        elements(&[face(0), face(1), ElementRef::Object(BOX)]),
        None,
    )
    .unwrap();
    assert!(sel.contains(&face(1)));
    assert!(!sel.contains(&face(2)));
    assert_eq!(
        sel.count_by_kind(&st),
        [(Kind::Face, 2), (Kind::Body, 1)].into_iter().collect()
    );
    assert_eq!(sel.history().len(), 1);
    assert_eq!(sel.history()[0].count, 3);
    sel.clear(&st);
    assert!(sel.items().is_empty());
    assert_eq!(sel.history().len(), 2);
    assert_eq!(sel.history()[1].method, PickMethod::None);
}

#[test]
fn the_selection_has_its_own_undo_of_a_thousand_steps() {
    let st = with_box();
    let mut sel = Selection::default();
    assert_eq!(sel.undo_step(), Err(SelectionError::NothingToUndo));
    assert_eq!(sel.redo_step(), Err(SelectionError::NothingToUndo));
    sel.pick(&st, elements(&[face(0)]), None).unwrap();
    sel.pick(&st, elements(&[face(1)]), Some(Operator::Add))
        .unwrap();
    sel.undo_step().unwrap();
    assert_eq!(sel.items(), &[face(0)].into_iter().collect());
    assert_eq!(sel.history().len(), 1);
    sel.redo_step().unwrap();
    assert_eq!(sel.items().len(), 2);
    assert_eq!(sel.history().len(), 2);
    // A new step clears the redo list.
    sel.undo_step().unwrap();
    sel.pick(&st, elements(&[face(2)]), Some(Operator::Add))
        .unwrap();
    assert_eq!(sel.redo_step(), Err(SelectionError::NothingToUndo));
    // Only the last 1000 steps can be undone.
    let mut sel = Selection::default();
    for _ in 0..1001 {
        sel.pick(&st, PickMethod::None, None).unwrap();
    }
    for _ in 0..1000 {
        sel.undo_step().unwrap();
    }
    assert_eq!(sel.undo_step(), Err(SelectionError::NothingToUndo));
    assert_eq!(sel.history().len(), 1);
}

#[test]
fn history_steps_can_be_switched_off_and_changed() {
    let mut st = with_box();
    let mut sel = Selection::default();
    sel.pick(&st, elements(&[face(0), face(1)]), None).unwrap();
    sel.pick(&st, elements(&[face(1)]), Some(Operator::Subtract))
        .unwrap();
    assert_eq!(sel.items(), &[face(0)].into_iter().collect());
    assert_eq!(
        sel.set_step_enabled(&st, 2, false),
        Err(SelectionError::NoSuchStep)
    );
    assert_eq!(
        sel.set_step_operator(&st, 2, Operator::Add),
        Err(SelectionError::NoSuchStep)
    );
    assert_eq!(sel.set_step_enabled(&st, 1, false), Ok(vec![]));
    assert_eq!(sel.items().len(), 2);
    assert_eq!(sel.history()[1].count, 2);
    sel.set_step_enabled(&st, 1, true).unwrap();
    assert_eq!(
        sel.set_step_operator(&st, 1, Operator::Intersect),
        Ok(vec![])
    );
    assert_eq!(sel.items(), &[face(1)].into_iter().collect());
    sel.undo_step().unwrap();
    assert_eq!(sel.history()[1].operator, Operator::Subtract);
    // After face 0 is deleted the recomputed history reports it.
    Operation::Delete {
        elements: vec![face(0)],
    }
    .apply(&mut st)
    .unwrap();
    assert_eq!(sel.set_step_enabled(&st, 1, true), Ok(vec![face(0)]));
    assert_eq!(
        sel.set_step_operator(&st, 1, Operator::Add),
        Ok(vec![face(0)])
    );
    assert_eq!(sel.recompute(&st), vec![face(0)]);
    assert_eq!(sel.items(), &[face(1)].into_iter().collect());
    // Disabled steps report nothing.
    sel.set_step_enabled(&st, 0, false).unwrap();
    assert_eq!(sel.recompute(&st), vec![]);
}

#[test]
fn pruning_reports_what_no_longer_exists() {
    let mut st = with_box();
    let mut sel = Selection::default();
    sel.pick(&st, elements(&[face(0), face(1)]), None).unwrap();
    assert!(sel.prune(&st).is_empty());
    Operation::Delete {
        elements: vec![face(1)],
    }
    .apply(&mut st)
    .unwrap();
    assert_eq!(sel.prune(&st), vec![face(1)]);
    assert_eq!(sel.items(), &[face(0)].into_iter().collect());
}

#[test]
fn hidden_locked_filtered_and_missing_elements_are_not_pickable() {
    let mut st = with_box();
    let any = Filter::default();
    assert!(pickable(&st, &face(0), &any));
    assert!(pickable(
        &st,
        &ElementRef::Plane(crate::model::FLOOR_PLAN),
        &any
    ));
    assert!(!pickable(&st, &face(0), &Filter::of([Kind::Edge])));
    assert!(!pickable(&st, &face(9), &any));
    assert!(!pickable(&st, &ElementRef::Object(Id(9)), &any));
    for (visible, locked) in [(false, false), (true, true)] {
        let mut s = st.clone();
        s.tags.insert(
            Id(500),
            Tag {
                name: "T".into(),
                visible,
                locked,
            },
        );
        s.objects.get_mut(&BOX).unwrap().tags.insert(Id(500));
        assert!(!pickable(&s, &face(0), &any));
        assert!(!pickable(&s, &ElementRef::Object(BOX), &any));
    }
    st.tags.insert(
        Id(500),
        Tag {
            name: "T".into(),
            visible: true,
            locked: false,
        },
    );
    st.objects.get_mut(&BOX).unwrap().tags.insert(Id(500));
    assert!(pickable(&st, &face(0), &any));
}

#[test]
fn sets_hold_static_live_and_replayed_contents() {
    let mut st = with_box();
    let mut add = |id: u64, recipe| {
        st.sets.insert(
            Id(id),
            SelectionSet {
                name: "S".into(),
                recipe,
            },
        );
    };
    add(
        600,
        SetRecipe::Static {
            elements: vec![face(0), face(9)],
        },
    );
    add(
        601,
        SetRecipe::Query {
            text: "face.area > 50".into(),
        },
    );
    add(
        602,
        SetRecipe::Steps {
            steps: vec![Step {
                method: elements(&[face(3)]),
                operator: Operator::Replace,
                filter: Filter::default(),
                count: 1,
                enabled: true,
            }],
        },
    );
    add(603, SetRecipe::Query { text: "(".into() });
    assert_eq!(
        set_elements(&st, Id(600)),
        Ok([face(0)].into_iter().collect())
    );
    assert_eq!(set_elements(&st, Id(601)).unwrap().len(), 6);
    assert_eq!(
        set_elements(&st, Id(602)),
        Ok([face(3)].into_iter().collect())
    );
    assert!(matches!(
        set_elements(&st, Id(603)),
        Err(SelectionError::Query(_))
    ));
    assert_eq!(set_elements(&st, Id(604)), Err(SelectionError::NoSuchStep));
}

#[test]
fn in_the_section_scope_pointing_reaches_only_into_the_slab() {
    let mut st = with_box();
    // A 4 mm slab around a floor plan 10 mm up: 8 to 12 mm, so the top face and the four
    // sides reach into it, the bottom face does not.
    st.section.depth = 4.0;
    st.planes.get_mut(&st.active_plane).unwrap().origin = DVec3::new(0.0, 0.0, 10.0);
    let all: Vec<ElementRef> = st
        .mesh(BOX)
        .unwrap()
        .faces
        .iter()
        .map(|f| face(f.id))
        .collect();
    assert_eq!(all.len(), 6);
    let mut sel = Selection::default();
    assert_eq!(sel.scope, Scope::Free);
    assert_eq!(sel.pick(&st, elements(&all), None).unwrap(), 6);
    sel.scope = Scope::InSection;
    assert_eq!(sel.pick(&st, elements(&all), None).unwrap(), 5);
    let slab = st.section_slab().unwrap();
    assert!(sel.items().iter().all(|e| st.reaches_into(&slab, e)));
    assert!(st.reaches_into(&slab, &ElementRef::Object(BOX)));
    // Scripts and the outliner name their elements: the scope leaves them alone.
    let named = PickMethod::Elements {
        elements: all.clone(),
        how: "script".into(),
    };
    assert_eq!(sel.pick(&st, named, None).unwrap(), 6);
    // A slab away from the box: pointing reaches nothing.
    st.planes.get_mut(&st.active_plane).unwrap().origin = DVec3::new(0.0, 0.0, 50.0);
    assert_eq!(sel.pick(&st, elements(&all), None).unwrap(), 0);
    assert!(!st.reaches_into(&st.section_slab().unwrap(), &ElementRef::Object(BOX)));
    assert_eq!(Scope::parse("In section"), Some(Scope::InSection));
    assert_eq!(Scope::parse(Scope::Free.name()), Some(Scope::Free));
    assert_eq!(Scope::parse("sideways"), None);
}
