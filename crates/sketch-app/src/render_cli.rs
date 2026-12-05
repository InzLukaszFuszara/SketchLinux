// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `--render=out.png`: renders a sample object without a window (screenshots, `@render` tests).

use std::process::ExitCode;

use glam::DVec3;
use sketch_core::{Camera, Pov, Slab, SlabMode, StandardView, TriMesh};
use sketch_render::{OffscreenRenderer, Scene, SectionMode};

/// Built-in sample object by name.
pub fn sample(name: &str) -> Option<TriMesh> {
    match name {
        "vase" => Some(TriMesh::sample_vase()),
        "torus" => Some(TriMesh::torus(40.0, 14.0, 64, 28)),
        "cylinder" => Some(TriMesh::sample_cylinder()),
        _ => None,
    }
}

fn opt<'a>(args: &'a [String], key: &str) -> Option<&'a str> {
    args.iter()
        .find_map(|a| a.strip_prefix(key)?.strip_prefix('='))
}

pub fn run(path: &str, args: &[String]) -> ExitCode {
    let mesh = match sample(opt(args, "--sample").unwrap_or("vase")) {
        Some(m) => m,
        None => {
            eprintln!("unknown sample; use vase, torus or cylinder");
            return ExitCode::from(2);
        }
    };
    let view = opt(args, "--view")
        .and_then(|v| {
            StandardView::ALL
                .into_iter()
                .find(|s| s.name().eq_ignore_ascii_case(v))
        })
        .unwrap_or(StandardView::Iso);
    let mode = opt(args, "--mode")
        .and_then(SectionMode::parse)
        .unwrap_or(SectionMode::Off);
    let (width, height) = opt(args, "--size")
        .and_then(|s| s.split_once('x'))
        .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
        .unwrap_or((1200u32, 800u32));
    let (centre, radius) = mesh.bounding_sphere();
    let mut camera = Camera {
        orientation: view.orientation(),
        ..Camera::default()
    };
    camera.zoom_extents(centre, radius);
    let height_mm: f64 = opt(args, "--slab-height")
        .and_then(|v| v.parse().ok())
        .unwrap_or(centre.z);
    let depth: f64 = opt(args, "--slab-depth")
        .and_then(|v| v.parse().ok())
        .unwrap_or(20.0);
    let slab = Slab::new(
        DVec3::new(0.0, 0.0, height_mm),
        Pov::FLOOR_PLAN,
        depth,
        SlabMode::Centred,
    )
    .ok();
    let scene = Scene {
        mesh: &mesh,
        camera: &camera,
        slab,
        mode,
        grid: true,
        grid_spacing: 10.0,
        plane: None,
    };
    let result = OffscreenRenderer::new()
        .and_then(|mut r| r.render(&scene, width, height))
        .and_then(|img| img.write_png(std::path::Path::new(path)));
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
