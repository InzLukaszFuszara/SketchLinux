// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Any text as a selection query: parsing and evaluating never panic.
#![no_main]
use std::sync::Arc;

use libfuzzer_sys::fuzz_target;
use sketch_doc::{DocumentState, Filter, Id, Operation, PolyMesh};

fuzz_target!(|text: &str| {
    if sketch_doc::query::parse(text).is_ok() {
        let mut st = DocumentState::default();
        Operation::AddBody {
            id: Id(101),
            name: "Box".into(),
            mesh: Arc::new(PolyMesh::cuboid(glam::DVec3::ZERO, glam::DVec3::ONE)),
            parent: None,
        }
        .apply(&mut st)
        .expect("adding a body works");
        let _ = sketch_doc::query::select(&st, text, &Filter::default());
    }
});
