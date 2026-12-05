// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: LGPL-3.0-or-later
//! Arbitrary (also degenerate) meshes cut by arbitrary planes: no panic, no endless loop,
//! finite outlines whose points lie on the plane.
#![no_main]
use arbitrary::Arbitrary;
use glam::DVec3;
use libfuzzer_sys::fuzz_target;
use sketch_core::TriMesh;
use sketch_core::section::{plane_section, polyline_length};

#[derive(Arbitrary, Debug)]
struct Input {
    points: Vec<(i16, i16, i16)>,
    triangles: Vec<(u8, u8, u8)>,
    normal: (i8, i8, i8),
    offset: i16,
}

fuzz_target!(|input: Input| {
    if input.points.is_empty() {
        return;
    }
    let n = DVec3::new(
        input.normal.0.into(),
        input.normal.1.into(),
        input.normal.2.into(),
    );
    if n.length() < 1e-9 {
        return;
    }
    let n = n.normalize();
    let mut mesh = TriMesh::default();
    mesh.positions = input
        .points
        .iter()
        .map(|p| DVec3::new(p.0.into(), p.1.into(), p.2.into()))
        .collect();
    let len = mesh.positions.len();
    mesh.triangles = input
        .triangles
        .iter()
        .map(|t| [t.0, t.1, t.2].map(|i| (usize::from(i) % len) as u32))
        .collect();
    let offset = f64::from(input.offset);
    for poly in plane_section(&mesh, n, offset) {
        assert!(polyline_length(&poly).is_finite());
        for p in poly {
            assert!(
                (n.dot(p) - offset).abs() < 1e-6 * (1.0 + p.length()),
                "{p:?}"
            );
        }
    }
});
