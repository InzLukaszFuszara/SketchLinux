// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rendering and picking on the Vulkan device of the machine (lavapipe in CI). Skipped when no
//! Vulkan device is available.

use glam::DVec3;
use sketch_core::{Camera, CubeView, Pov, Slab, SlabMode, StandardView, TriMesh};
use sketch_render::{
    Element, ElementKind, FrameOutput, OffscreenRenderer, Scene, SectionMode, Theme, Transfer,
};

fn renderer() -> Option<OffscreenRenderer> {
    OffscreenRenderer::new()
        .map_err(|e| eprintln!("skipping: {e}"))
        .ok()
}

fn torus_camera(mesh: &TriMesh, view: StandardView) -> Camera {
    let (c, r) = mesh.bounding_sphere();
    let mut cam = Camera {
        orientation: view.orientation(),
        ..Camera::default()
    };
    cam.zoom_extents(c, r);
    cam
}

#[test]
fn picks_faces_edges_and_vertices_of_the_torus() {
    let Some(mut r) = renderer() else { return };
    let mesh = TriMesh::torus(40.0, 14.0, 64, 28);
    let cam = torus_camera(&mesh, StandardView::Top);
    let mut scene = Scene::new(&mesh, &cam);
    scene.revision = 1;
    // The hole of the torus seen from above: nothing.
    assert_eq!(r.pick(&scene, 400, 300, 200.0, 150.0, 4).unwrap(), None);
    // On the ring: a face (radius 0) whose point lies on the torus surface.
    // Between the rings and rows of the woven torus (no edge or vertex nearby).
    let (a, v) = (0.37f64, 1.46f64);
    let rr = 40.0 + 14.0 * v.cos();
    let p = cam.project(
        DVec3::new(rr * a.cos(), rr * a.sin(), 14.0 + 14.0 * v.sin()),
        400.0,
        300.0,
    );
    let hit = r
        .pick(&scene, 400, 300, p.0, p.1, 0)
        .unwrap()
        .expect("a face");
    assert_eq!(hit.element.kind, ElementKind::Face);
    let q = hit.point;
    let ring = (q.x.hypot(q.y) - 40.0).hypot(q.z - 14.0);
    assert!(
        (ring - 14.0).abs() < 0.5,
        "point {q} is {ring} from the tube axis"
    );
    // Next to a vertex: the vertex wins within the radius.
    let v = mesh.positions[7 * 28 + 7];
    let s = cam.project(v, 400.0, 300.0);
    if let Some(hit) = r.pick(&scene, 400, 300, s.0 + 1.0, s.1, 5).unwrap() {
        assert_eq!(hit.element.kind, ElementKind::Vertex);
    }
}

#[test]
fn picks_the_face_under_a_cursor_on_whole_pixels() {
    // Pointers report whole pixel coordinates: the cursor then sits on a pixel corner and the
    // four pixels around it are equally near; the one it covers must win, so a click in the
    // middle of a face picks that face, with the window's pick radius.
    let Some(mut r) = renderer() else { return };
    let mesh = TriMesh::torus(40.0, 14.0, 64, 28);
    let cam = torus_camera(&mesh, StandardView::Top);
    let mut scene = Scene::new(&mesh, &cam);
    scene.revision = 1;
    let (a, v) = (0.37f64, 1.46f64);
    let rr = 40.0 + 14.0 * v.cos();
    let p = cam.project(
        DVec3::new(rr * a.cos(), rr * a.sin(), 14.0 + 14.0 * v.sin()),
        400.0,
        300.0,
    );
    for (x, y) in [(p.0.floor(), p.1.floor()), (p.0.ceil(), p.1.ceil())] {
        let hit = r.pick(&scene, 400, 300, x, y, 1).unwrap();
        assert!(hit.is_some(), "nothing picked at ({x}, {y})");
    }
}

#[test]
fn cut_mode_makes_the_hidden_part_unpickable() {
    let Some(mut r) = renderer() else { return };
    let mesh = TriMesh::sample_cylinder();
    let cam = torus_camera(&mesh, StandardView::Front);
    let slab = Slab::new(
        DVec3::new(0.0, 0.0, 50.0),
        Pov::FLOOR_PLAN,
        10.0,
        SlabMode::Centred,
    )
    .ok();
    let top = cam.project(DVec3::new(0.0, -20.0, 91.0), 400.0, 300.0);
    let mut scene = Scene::new(&mesh, &cam);
    assert!(r.pick(&scene, 400, 300, top.0, top.1, 0).unwrap().is_some());
    scene.slab = slab;
    scene.mode = SectionMode::Cut;
    assert_eq!(r.pick(&scene, 400, 300, top.0, top.1, 0).unwrap(), None);
}

#[test]
fn dark_theme_horizon_and_selection_are_drawn() {
    let Some(mut r) = renderer() else { return };
    let mesh = TriMesh::torus(40.0, 14.0, 32, 16);
    let cam = torus_camera(&mesh, StandardView::Front);
    let mut scene = Scene::new(&mesh, &cam);
    scene.horizon = false;
    scene.theme = Theme::Dark;
    let img = r.render(&scene, 160, 120).unwrap();
    let bg = Theme::Dark.background_rgb8();
    let corner = img.pixel(1, 1);
    assert!((0..3).all(|c| corner[c].abs_diff(bg[c]) <= 2), "{corner:?}");
    // With the horizon the top-left corner is sky (bluish), the bottom-left ground.
    scene.horizon = true;
    scene.grid = false;
    scene.theme = Theme::Light;
    let img = r.render(&scene, 160, 120).unwrap();
    let (sky, ground) = (img.pixel(1, 1), img.pixel(1, 118));
    assert!(sky[2] > sky[0], "sky {sky:?}");
    assert!(ground[0] >= ground[2], "ground {ground:?}");
    // A selected face is tinted.
    let before = r.render(&scene, 160, 120).unwrap();
    let hit = r.pick(&scene, 160, 120, 80.0, 60.0 + 25.0, 0).unwrap();
    if let Some(hit) = hit {
        let selected = [hit.element];
        scene.selected = &selected;
        let after = r.render(&scene, 160, 120).unwrap();
        assert_ne!(before.pixels, after.pixels);
    }
}

#[test]
fn frames_are_shared_as_dmabuf_when_supported() {
    let Some(mut r) = renderer() else { return };
    let mesh = TriMesh::sample_vase();
    let cam = torus_camera(&mesh, StandardView::Iso);
    let scene = Scene::new(&mesh, &cam);
    match r.render_frame(&scene, 200, 100).unwrap() {
        FrameOutput::Dmabuf(f) => {
            assert_eq!(r.transfer(), Transfer::Dmabuf);
            assert_eq!((f.width, f.height), (200, 100));
            assert!(f.stride >= 800 && f.stride % 256 == 0);
            assert!(f.fd >= 0);
            // While the consumer holds the frame, the next frame uses another buffer.
            let FrameOutput::Dmabuf(g) = r.render_frame(&scene, 200, 100).unwrap() else {
                panic!("expected a dma-buf")
            };
            assert_ne!(f.fd, g.fd);
            f.release()();
            g.release()();
        }
        FrameOutput::Pixels(img) => {
            // No export on this driver: the renderer has fallen back to the CPU copy for good.
            assert_eq!(r.transfer(), Transfer::CpuCopy);
            let d = r.diagnostics();
            assert!(!d.dmabuf_supported || d.dmabuf_error.is_some());
            assert_eq!((img.width, img.height), (200, 100));
        }
    }
    r.set_dmabuf(false);
    assert!(matches!(
        r.render_frame(&scene, 200, 100).unwrap(),
        FrameOutput::Pixels(_)
    ));
    let _ = CubeView::all();
    let _ = Element {
        kind: ElementKind::Curve,
        index: 0,
    };
}

/// Pixels close to the section fill (or its hatching), seen from above.
fn cap_pixels(r: &mut OffscreenRenderer, mesh: &TriMesh, mode: SectionMode) -> usize {
    let cam = torus_camera(mesh, StandardView::Top);
    let mut scene = Scene::new(mesh, &cam);
    scene.revision = 0;
    scene.mode = mode;
    scene.slab = Some(
        Slab::new(
            DVec3::new(0.0, 0.0, 50.0),
            Pov::FLOOR_PLAN,
            4.0,
            SlabMode::Centred,
        )
        .unwrap(),
    );
    let img = r.render(&scene, 200, 150).unwrap();
    let fill = Theme::Light.section_fill();
    let near =
        |c: [u8; 4], k: f32| (0..3).all(|i| (f32::from(c[i]) - fill[i] * k * 255.0).abs() < 40.0);
    img.pixels
        .chunks_exact(4)
        .filter(|c| {
            let c = [c[0], c[1], c[2], c[3]];
            near(c, 0.45)
                || (0..3).all(|i| {
                    (f32::from(c[i]) - (fill[i] + (1.0 - fill[i]) * 0.35) * 255.0).abs() < 40.0
                })
        })
        .count()
}

#[test]
fn closed_meshes_are_capped_and_open_ones_only_outlined() {
    let Some(mut r) = renderer() else { return };
    let closed = TriMesh::sample_cylinder();
    assert!(closed.is_watertight());
    let mut open = closed.clone();
    // Drop the top lid: the tube is open.
    let lid = 63;
    open.triangles.truncate(open.triangles.len() - lid);
    assert!(!open.is_watertight());
    let off = cap_pixels(&mut r, &closed, SectionMode::Off);
    let cut = cap_pixels(&mut r, &closed, SectionMode::Cut);
    let slab = cap_pixels(&mut r, &closed, SectionMode::Slab);
    let open_cut = cap_pixels(&mut r, &open, SectionMode::Cut);
    assert!(cut > off + 800, "cut {cut} vs off {off}");
    assert!(slab > off + 800, "slab {slab} vs off {off}");
    assert!(
        open_cut < off + 200,
        "open mesh capped: {open_cut} vs {off}"
    );
}

#[test]
fn gpu_section_outline_matches_the_cpu_reference() {
    let Some(mut r) = renderer() else { return };
    let mesh = TriMesh::torus(40.0, 14.0, 64, 28);
    for pov in [
        Pov::FLOOR_PLAN,
        Pov::new(0.0, 0.0, 30.0),
        Pov::new(-100.0, -100.0, 0.0),
    ] {
        let slab = Slab::new(DVec3::new(3.0, 1.0, 5.0), pov, 6.0, SlabMode::Centred).unwrap();
        let gpu: f64 = r
            .section_outline(&mesh, 7, &slab)
            .unwrap()
            .iter()
            .map(|[a, b]| a.distance(*b))
            .sum();
        let n = slab.frame.n;
        let o = n.dot(slab.frame.origin);
        let (lo, hi) = slab.range();
        let cpu: f64 = [o + hi, o + lo]
            .into_iter()
            .flat_map(|off| sketch_core::section::plane_section(&mesh, n, off))
            .map(|p| p.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>())
            .sum();
        assert!(cpu > 0.0);
        assert!(
            (gpu - cpu).abs() / cpu < 0.005,
            "{pov:?}: gpu {gpu} cpu {cpu}"
        );
    }
}
