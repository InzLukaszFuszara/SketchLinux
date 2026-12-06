// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Frame time of every section display mode on 1 M triangles (ROADMAP §7 M3.6): the target is
//! 60 fps, a frame in at most 16.7 ms, on a GPU. Run with `cargo bench -p sketch-render`.
//!
//! The device the frames were measured on is written to `target/criterion/frame-device.json`,
//! so that `scripts/check-criterion.rb` holds a software renderer (lavapipe in CI) to the
//! frame-time target only as a report.
#![allow(missing_docs)]

use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use glam::DVec3;
use sketch_core::{Camera, Pov, Slab, SlabMode, TriMesh};
use sketch_render::{OffscreenRenderer, Scene, SectionMode};

fn bench(c: &mut Criterion) {
    let Ok(mut renderer) = OffscreenRenderer::new() else {
        eprintln!("no Vulkan device: frame benchmark skipped");
        return;
    };
    // 1000 × 500 quads = 1 M triangles.
    let mesh = TriMesh::torus(40.0, 14.0, 1000, 500);
    assert_eq!(mesh.triangles.len(), 1_000_000);
    let mut camera = Camera::default();
    let (centre, radius) = mesh.bounding_sphere();
    camera.zoom_extents(centre, radius);
    let slab = Slab::new(
        DVec3::ZERO,
        Pov::new(0.0, 0.0, 30.0),
        6.0,
        SlabMode::Centred,
    )
    .unwrap();
    let d = renderer.diagnostics();
    let device = format!("{{\"device\": {:?}, \"kind\": {:?}}}\n", d.device, d.kind);
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/criterion");
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("frame-device.json"), device);

    let mut group = c.benchmark_group("frame on 1 M triangles");
    group.sample_size(10);
    for mode in SectionMode::ALL {
        group.bench_function(mode.name().to_lowercase(), |b| {
            b.iter(|| {
                let mut scene = Scene::new(&mesh, &camera);
                scene.slab = Some(slab);
                scene.mode = mode;
                scene.revision = 1;
                black_box(renderer.render(&scene, 1280, 800).unwrap());
            })
        });
    }
    group.finish();
}

criterion_group!(benches, bench);
criterion_main!(benches);
