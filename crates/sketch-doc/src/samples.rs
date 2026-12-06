// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Built-in sample documents (the empty state, scripts and BDD scenarios).

use std::sync::Arc;

use glam::DVec3;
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

/// A sample opened like a file: its body is the document's starting point (not an undoable
/// edit), and the section slab sits at half its height.
pub fn document(name: &str) -> Option<Document> {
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
    let (lo, hi) = Scene::build(&base, None).mesh.bounds();
    base.section.height = (lo.z + hi.z) / 2.0;
    let mut doc = Document::from_parts(base, Timeline::default());
    doc.mark_saved();
    Some(doc)
}

#[cfg(test)]
mod checks;
