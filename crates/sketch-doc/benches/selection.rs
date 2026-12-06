// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Selection benchmarks (ROADMAP §6.3, issue M2.9). Run with `cargo bench -p sketch-doc`.
//! Targets: a rubber band over 1 M faces and a section slab over 1 M vertices (M3.5), each in
//! under 100 ms.
#![allow(missing_docs)]

use std::hint::black_box;
use std::sync::Arc;

use criterion::{Criterion, criterion_group, criterion_main};
use glam::DVec3;
use sketch_core::{Camera, Pov, Slab, SlabMode};
use sketch_doc::pick::{region_pick, slab_pick};
use sketch_doc::polymesh::{Face, Vertex};
use sketch_doc::{Document, Filter, Kind, Operation, PolyMesh, Region};

/// A flat grid of `n × n` quads, 1 mm apart, centred on the origin.
fn grid(n: u32) -> PolyMesh {
    let side = n + 1;
    let half = f64::from(n) / 2.0;
    let vertices = (0..side * side)
        .map(|i| Vertex {
            id: i,
            pos: DVec3::new(f64::from(i % side) - half, f64::from(i / side) - half, 0.0),
        })
        .collect();
    let faces = (0..n * n)
        .map(|k| {
            let (x, y) = (k % n, k / n);
            let v = y * side + x;
            Face {
                id: k,
                verts: vec![v, v + 1, v + side + 1, v + side],
            }
        })
        .collect();
    PolyMesh {
        vertices,
        faces,
        next_vertex: side * side,
        next_face: n * n,
    }
}

fn bench(c: &mut Criterion) {
    let mut doc = Document::new();
    let id = doc.fresh_id();
    doc.apply(Operation::AddBody {
        id,
        name: "Grid".into(),
        mesh: Arc::new(grid(1000)),
        parent: None,
    })
    .unwrap();
    let st = doc.state().clone();
    let camera = Camera {
        distance: 1600.0,
        ..Camera::default()
    };
    let faces = Filter::of([Kind::Face]);
    let viewport = [1280.0, 860.0];
    let mut group = c.benchmark_group("rubber band over 1 M faces");
    group.sample_size(10);
    for (name, region) in [
        (
            "window",
            Region::Rect {
                from: [300.0, 200.0],
                to: [980.0, 660.0],
            },
        ),
        (
            "crossing",
            Region::Rect {
                from: [980.0, 660.0],
                to: [300.0, 200.0],
            },
        ),
    ] {
        group.bench_function(name, |b| {
            b.iter(|| region_pick(&st, &camera, viewport, black_box(&region), &faces))
        });
    }
    group.finish();

    // A vertical slab 100 mm deep across the middle of the grid: about 10 % of the points.
    let slab = Slab::new(
        DVec3::ZERO,
        Pov::new(-100.0, 0.0, -100.0),
        100.0,
        SlabMode::Centred,
    )
    .unwrap();
    let vertices = Filter::of([Kind::Vertex]);
    let mut group = c.benchmark_group("slab over 1 M vertices");
    group.sample_size(10);
    for (name, crossing) in [("window", false), ("crossing", true)] {
        group.bench_function(name, |b| {
            b.iter(|| slab_pick(&st, black_box(&slab), crossing, &vertices))
        });
    }
    group.finish();
}

criterion_group!(benches, bench);
criterion_main!(benches);
