// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: LGPL-3.0-or-later

//! Geometry kernel benchmarks (ROADMAP §6.3). Run with `cargo bench -p sketch-core`.
#![allow(missing_docs)]

use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use glam::{DVec2, DVec3};
use sketch_core::camera::{orientation_after_drag, sphere_point};
use sketch_core::section::plane_section;
use sketch_core::units::parse_length;
use sketch_core::{Camera, CubicBezier, Frame, Pov, TriMesh, Unit};

fn curves(n: usize) -> Vec<CubicBezier> {
    // Deterministic pseudo-random control points.
    let mut x = 0x2545_F491_4F6C_DD1Du64;
    let mut next = || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % 20_000) as f64 / 100.0 - 100.0
    };
    (0..n)
        .map(|_| {
            CubicBezier::new(
                DVec2::new(next(), next()),
                DVec2::new(next(), next()),
                DVec2::new(next(), next()),
                DVec2::new(next(), next()),
            )
        })
        .collect()
}

fn bench(c: &mut Criterion) {
    c.bench_function("frame from POV", |b| {
        b.iter(|| Frame::new(DVec3::ZERO, black_box(Pov::new(12.5, -30.0, 75.0))))
    });
    let cs = curves(1000);
    c.bench_function("chordal sampling, 1000 cubic segments, ε = 0.01 mm", |b| {
        b.iter(|| {
            cs.iter()
                .map(|cv| cv.sample(cv.chordal_segments(black_box(0.01))).len())
                .sum::<usize>()
        })
    });
    let mesh = TriMesh::sample_cylinder();
    c.bench_function("section outline of the sample cylinder", |b| {
        b.iter(|| plane_section(&mesh, DVec3::Z, black_box(51.0)))
    });
    let cam = Camera::default();
    c.bench_function("trackball drag update", |b| {
        b.iter(|| {
            let p0 = sphere_point(black_box(300.0), 200.0, 800.0, 600.0, 0.9);
            let p1 = sphere_point(black_box(420.0), 260.0, 800.0, 600.0, 0.9);
            orientation_after_drag(cam.orientation, p0, p1)
        })
    });
    c.bench_function("parse 3' 6 1/2\"", |b| {
        b.iter(|| parse_length(black_box("3' 6 1/2\""), Unit::Millimetre))
    });
}

criterion_group!(benches, bench);
criterion_main!(benches);
