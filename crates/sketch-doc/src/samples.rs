// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Built-in sample documents (the empty state, scripts and BDD scenarios).

use std::sync::Arc;

use glam::{DAffine3, DVec3};
use sketch_core::TriMesh;

use crate::document::{Document, Timeline};
use crate::model::{DocumentState, Id};
use crate::ops::Operation;
use crate::polymesh::PolyMesh;
use crate::scene::Scene;

/// Names of the samples.
pub const NAMES: [&str; 4] = ["vase", "torus", "cylinder", "box"];

/// Id of the sample's body.
pub const BODY: Id = Id(101);

/// Ids in the `table` sample: the top, the leg's body, the leg's definition, its four
/// instances (one in each corner) and the group that holds them all.
pub const TABLE: [Id; 8] = [
    Id(101),
    Id(102),
    Id(201),
    Id(202),
    Id(203),
    Id(204),
    Id(205),
    Id(300),
];

/// A table for editing groups and components in place (ROADMAP §7 M3.12): a *Table* group
/// holding a top and four instances of a *Leg* component. Not offered on the empty state.
fn table() -> Option<Document> {
    let [top, leg, def, first, second, third, fourth, group] = TABLE;
    let place = |id, x, y| Operation::PlaceInstance {
        id,
        definition: def,
        transform: DAffine3::from_translation(DVec3::new(x, y, 0.0)),
    };
    let mut base = DocumentState::default();
    let ops = [
        Operation::AddBody {
            id: top,
            name: "Top".into(),
            mesh: Arc::new(PolyMesh::cuboid(
                DVec3::new(0.0, 0.0, 70.0),
                DVec3::new(120.0, 60.0, 4.0),
            )),
            parent: None,
        },
        Operation::AddBody {
            id: leg,
            name: "Leg".into(),
            mesh: Arc::new(PolyMesh::cuboid(DVec3::ZERO, DVec3::new(5.0, 5.0, 70.0))),
            parent: None,
        },
        Operation::MakeComponent {
            definition: def,
            instance: first,
            name: "Leg".into(),
            members: vec![leg],
        },
        place(second, 115.0, 0.0),
        place(third, 115.0, 55.0),
        place(fourth, 0.0, 55.0),
        Operation::Group {
            id: group,
            name: "Table".into(),
            members: vec![top, first, second, third, fourth],
        },
    ];
    for op in ops {
        op.apply(&mut base).ok()?;
    }
    let mut doc = Document::from_parts(base, Timeline::default());
    doc.mark_saved();
    Some(doc)
}

/// A sample opened like a file: its body is the document's starting point (not an undoable
/// edit), and the section slab sits at half its height.
pub fn document(name: &str) -> Option<Document> {
    if name == "table" {
        return table();
    }
    let mesh = match name {
        "vase" => PolyMesh::from_trimesh(&TriMesh::sample_vase()),
        "torus" => PolyMesh::from_trimesh(&TriMesh::torus(40.0, 14.0, 64, 28)),
        "cylinder" => PolyMesh::from_trimesh(&TriMesh::sample_cylinder()),
        "box" => PolyMesh::cuboid(DVec3::ZERO, DVec3::new(40.0, 30.0, 20.0)),
        _ => return None,
    };
    let mut base = DocumentState::default();
    Operation::AddBody {
        id: BODY,
        name: name.into(),
        mesh: Arc::new(mesh),
        parent: None,
    }
    .apply(&mut base)
    .ok()?;
    let (lo, hi) = Scene::build(&base, &[]).mesh.bounds();
    base.section.height = (lo.z + hi.z) / 2.0;
    let mut doc = Document::from_parts(base, Timeline::default());
    doc.mark_saved();
    Some(doc)
}

#[cfg(test)]
mod checks;
