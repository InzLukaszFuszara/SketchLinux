// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Property tests of the document (ROADMAP §6, issues M2.1, M2.3 and M2.13):
//!
//! - ids survive save/load, undo/redo and unrelated edits, and are never reused;
//! - saving and loading a random document gives the same state hash;
//! - after random split and merge sequences the selection equals an independent oracle of
//!   the lineage rules (split → all children, merge → selected if any parent was, gone →
//!   vanished).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use glam::DVec3;
use proptest::prelude::*;
use sketch_core::Unit;
use sketch_doc::file;
use sketch_doc::{Document, ElementRef, Id, ObjectKind, Operation, Operator, PickMethod, PolyMesh};

/// Cases per property: the default here, or `PROPTEST_CASES` (nightly runs many more).
fn cases(default: u32) -> u32 {
    std::env::var("PROPTEST_CASES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

/// One random edit; indices are taken modulo what exists when it is applied.
#[derive(Debug, Clone)]
enum Edit {
    AddBox(f64),
    Move(usize, f64),
    Split(usize, usize, f64),
    Merge(usize, usize, usize),
    Rename(usize),
    CreateTag,
    Units(usize),
}

fn edit() -> impl Strategy<Value = Edit> {
    prop_oneof![
        (1.0..50.0f64).prop_map(Edit::AddBox),
        (any::<usize>(), -20.0..20.0f64).prop_map(|(i, d)| Edit::Move(i, d)),
        (any::<usize>(), any::<usize>(), 0.1..0.9f64).prop_map(|(i, j, t)| Edit::Split(i, j, t)),
        (any::<usize>(), any::<usize>(), any::<usize>()).prop_map(|(i, j, k)| Edit::Merge(i, j, k)),
        any::<usize>().prop_map(Edit::Rename),
        Just(Edit::CreateTag),
        (0..5usize).prop_map(Edit::Units),
    ]
}

fn bodies(doc: &Document) -> Vec<Id> {
    doc.state()
        .objects
        .iter()
        .filter(|(_, o)| matches!(o.kind, ObjectKind::Body(_)))
        .map(|(id, _)| *id)
        .collect()
}

/// Stable ids of every body: its vertex ids and face ids.
fn mesh_ids(doc: &Document) -> BTreeMap<Id, (Vec<u32>, Vec<u32>)> {
    bodies(doc)
        .into_iter()
        .filter_map(|b| {
            let m = doc.state().mesh(b)?;
            Some((
                b,
                (
                    m.vertices.iter().map(|v| v.id).collect(),
                    m.faces.iter().map(|f| f.id).collect(),
                ),
            ))
        })
        .collect()
}

fn add_box(doc: &mut Document, size: f64) -> Id {
    let id = doc.fresh_id();
    doc.apply(Operation::AddBody {
        id,
        name: "Box".into(),
        mesh: Arc::new(PolyMesh::cuboid(DVec3::ZERO, DVec3::splat(size))),
        parent: None,
    })
    .expect("adding a box works");
    id
}

/// Applies an edit; returns whether it may change existing mesh ids (split and merge).
fn apply(doc: &mut Document, e: &Edit) -> bool {
    let bs = bodies(doc);
    let pick = |i: usize| bs[i % bs.len()];
    match e {
        Edit::AddBox(s) => {
            add_box(doc, *s);
            false
        }
        Edit::Move(i, d) => {
            let _ = doc.apply(Operation::Move {
                elements: vec![ElementRef::Object(pick(*i))],
                delta: DVec3::new(*d, -*d, 0.5 * *d),
                via: Vec::new(),
            });
            false
        }
        Edit::Rename(i) => {
            let _ = doc.apply(Operation::Rename {
                element: ElementRef::Object(pick(*i)),
                name: format!("Body {i}"),
            });
            false
        }
        Edit::CreateTag => {
            let id = doc.fresh_id();
            let _ = doc.apply(Operation::CreateTag {
                id,
                name: format!("Tag {}", id.0),
            });
            false
        }
        Edit::Units(u) => {
            let _ = doc.apply(Operation::SetUnits {
                unit: Unit::ALL[*u % Unit::ALL.len()],
            });
            false
        }
        Edit::Split(i, j, t) => {
            let body = pick(*i);
            let edges: Vec<_> = doc
                .state()
                .mesh(body)
                .unwrap()
                .edges()
                .into_iter()
                .collect();
            // Merges can collapse a body until it has no edges left.
            if let Some(&(a, b)) = edges.get(*j % edges.len().max(1)) {
                let _ = doc.apply(Operation::SplitEdge { body, a, b, t: *t });
            }
            true
        }
        Edit::Merge(i, j, k) => {
            let body = pick(*i);
            let ids: Vec<u32> = doc
                .state()
                .mesh(body)
                .unwrap()
                .vertices
                .iter()
                .map(|v| v.id)
                .collect();
            let (keep, remove) = (ids[*j % ids.len()], ids[*k % ids.len()]);
            if keep != remove {
                let _ = doc.apply(Operation::MergeVertices { body, keep, remove });
            }
            true
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(cases(64)))]

    /// M2.1 and M2.3: ids survive unrelated edits, undo/redo and save/load; ids are never
    /// reused after undo; a saved and reloaded document has the same state hash.
    #[test]
    fn ids_survive_edits_undo_and_save(edits in prop::collection::vec(edit(), 1..25)) {
        let mut doc = Document::new();
        add_box(&mut doc, 10.0);
        let start = doc.state_hash();
        let start_steps = doc.undo_labels().len();
        let mut issued = BTreeSet::new();
        for e in &edits {
            let before = mesh_ids(&doc);
            let topological = apply(&mut doc, e);
            let after = mesh_ids(&doc);
            if !topological {
                // Unrelated edits keep every existing body and all of its ids.
                for (body, ids) in &before {
                    prop_assert_eq!(after.get(body), Some(ids));
                }
            }
            issued.extend(doc.state().objects.keys().copied());
            issued.extend(doc.state().tags.keys().copied());
        }
        let end = doc.state_hash();

        // Save → load: identical state, same ids, same id counter.
        let bytes = file::to_bytes(&doc, None).unwrap();
        let loaded = file::from_bytes(&bytes).unwrap();
        prop_assert_eq!(loaded.state_hash(), end.clone());
        prop_assert_eq!(mesh_ids(&loaded), mesh_ids(&doc));
        prop_assert_eq!(loaded.issued_ids(), doc.issued_ids());

        // Undo everything → the start; redo everything → the end.
        let steps = doc.undo_labels().len() - start_steps;
        for _ in 0..steps {
            doc.undo().unwrap();
        }
        prop_assert_eq!(doc.state_hash(), start);
        for _ in 0..steps {
            doc.redo().unwrap();
        }
        prop_assert_eq!(doc.state_hash(), end);

        // After undo, a new element gets an id that was never handed out before.
        for _ in 0..steps {
            doc.undo().unwrap();
        }
        let fresh = add_box(&mut doc, 5.0);
        prop_assert!(!issued.contains(&fresh), "id {fresh:?} was reused");
    }
}

/// Selected vertices and edges according to the oracle of the lineage rules.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Oracle(BTreeSet<ElementRef>);

impl Oracle {
    fn split(&mut self, body: Id, a: u32, b: u32, v: u32) {
        let e = ElementRef::edge(body, a, b);
        if self.0.remove(&e) {
            self.0.insert(ElementRef::edge(body, a, v));
            self.0.insert(ElementRef::edge(body, v, b));
        }
    }

    fn merge(&mut self, body: Id, keep: u32, remove: u32) {
        let map = |v: u32| if v == remove { keep } else { v };
        self.0 = self
            .0
            .iter()
            .filter_map(|e| match *e {
                ElementRef::Vertex { body: b, v } if b == body => {
                    Some(ElementRef::Vertex { body, v: map(v) })
                }
                ElementRef::Edge { body: b, a, b: c } if b == body => {
                    let (x, y) = (map(a), map(c));
                    (x != y).then(|| ElementRef::edge(body, x, y))
                }
                other => Some(other),
            })
            .collect();
    }

    /// Elements that no longer exist vanish.
    fn prune(&mut self, doc: &Document) {
        self.0.retain(|e| doc.state().exists(e));
    }
}

fn vertices_and_edges(doc: &Document) -> BTreeSet<ElementRef> {
    doc.selection
        .items()
        .iter()
        .filter(|e| matches!(e, ElementRef::Vertex { .. } | ElementRef::Edge { .. }))
        .copied()
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(cases(128)))]

    /// M2.13: random split and merge sequences on a selected cuboid; the selection equals the
    /// oracle's lineage closure.
    #[test]
    fn selection_follows_split_and_merge(
        mask in any::<u64>(),
        ops in prop::collection::vec((any::<bool>(), any::<usize>(), any::<usize>(), 0.1..0.9f64), 1..20),
    ) {
        let mut doc = Document::new();
        let body = add_box(&mut doc, 10.0);
        let mesh = doc.state().mesh(body).unwrap().clone();
        let mut all: Vec<ElementRef> = mesh
            .vertices
            .iter()
            .map(|v| ElementRef::Vertex { body, v: v.id })
            .collect();
        all.extend(mesh.edges().into_iter().map(|(a, b)| ElementRef::edge(body, a, b)));
        let chosen: Vec<ElementRef> = all
            .iter()
            .enumerate()
            .filter(|(i, _)| mask >> (i % 64) & 1 == 1)
            .map(|(_, e)| *e)
            .collect();
        let st = doc.state().clone();
        doc.selection
            .pick(&st, PickMethod::Elements { elements: chosen.clone(), how: "script".into() }, Some(Operator::Replace))
            .unwrap();
        let mut oracle = Oracle(chosen.into_iter().collect());
        prop_assert_eq!(&vertices_and_edges(&doc), &oracle.0);

        for (split, i, j, t) in ops {
            let m = doc.state().mesh(body).unwrap().clone();
            if split {
                let edges: Vec<_> = m.edges().into_iter().collect();
                if edges.is_empty() {
                    continue;
                }
                let (a, b) = edges[i % edges.len()];
                let v = m.next_vertex;
                if doc.apply(Operation::SplitEdge { body, a, b, t }).is_ok() {
                    oracle.split(body, a, b, v);
                }
            } else {
                let ids: Vec<u32> = m.vertices.iter().map(|v| v.id).collect();
                let (keep, remove) = (ids[i % ids.len()], ids[j % ids.len()]);
                if keep == remove {
                    continue;
                }
                if doc.apply(Operation::MergeVertices { body, keep, remove }).is_ok() {
                    oracle.merge(body, keep, remove);
                }
            }
            oracle.prune(&doc);
            prop_assert_eq!(&vertices_and_edges(&doc), &oracle.0);
        }
    }
}
