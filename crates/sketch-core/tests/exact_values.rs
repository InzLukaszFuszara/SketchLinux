// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: LGPL-3.0-or-later

//! Exact-value and invariant tests that close gaps found by mutation testing (ROADMAP §6.2):
//! each test pins a formula to hand-computed numbers, so a changed operator cannot survive.
#![allow(missing_docs)]

use glam::{DQuat, DVec2, DVec3};
use sketch_core::camera::{drag_quaternion, slerp, sphere_point};
use sketch_core::section::{clip_distances, plane_section, polyline_length};
use sketch_core::{
    Camera, CubicBezier, Frame, OrbitMode, Pov, Slab, SlabMode, StandardView, TriMesh,
};

const E: f64 = 1e-12;

fn close3(a: DVec3, b: DVec3) -> bool {
    (a - b).length() < 1e-9
}

fn same_rotation(a: DQuat, b: DQuat) -> bool {
    a.dot(b).abs() > 1.0 - 1e-12
}

// ------------------------------------------------------------------ Bézier

#[test]
fn bezier_eval_split_sample_exact() {
    let c = CubicBezier::new(
        DVec2::ZERO,
        DVec2::new(0.0, 1.0),
        DVec2::new(1.0, 1.0),
        DVec2::new(1.0, 0.0),
    );
    assert!((c.eval(0.5) - DVec2::new(0.5, 0.75)).length() < E);
    assert!((c.eval(0.25) - DVec2::new(0.15625, 0.5625)).length() < E);
    let pts = c.sample(2);
    assert_eq!(pts.len(), 3);
    assert!((pts[1] - DVec2::new(0.5, 0.75)).length() < E);
    assert_eq!(pts[0], DVec2::ZERO);
    assert!((pts[2] - DVec2::new(1.0, 0.0)).length() < E);
    assert_eq!(c.sample(0).len(), 2, "n is at least 1");
}

#[test]
fn chordal_segments_exact() {
    // P0−2P1+P2 = (1, −5), P1−2P2+P3 = (−1, 8): M = 6·√65, n = ceil(√(M / 0.08)) = 25.
    let c = CubicBezier::new(
        DVec2::ZERO,
        DVec2::new(1.0, 2.0),
        DVec2::new(3.0, -1.0),
        DVec2::new(4.0, 4.0),
    );
    assert_eq!(c.chordal_segments(0.01), 25);
    assert_eq!(c.chordal_segments(1.0), 3);
    let line = CubicBezier::new(
        DVec2::ZERO,
        DVec2::new(1.0, 1.0),
        DVec2::new(2.0, 2.0),
        DVec2::new(3.0, 3.0),
    );
    assert_eq!(line.chordal_segments(0.01), 1);
}

// ------------------------------------------------------------------ frame and POV

#[test]
fn frame_matrix_and_plane_points() {
    let f = Frame::new(DVec3::new(1.0, 2.0, 3.0), Pov::FRONT).unwrap();
    let m = f.matrix();
    assert!(close3(m.x_axis, f.u) && close3(m.y_axis, f.w) && close3(m.z_axis, f.n));
    assert!(close3(
        f.plane_point(DVec2::new(2.0, 5.0)),
        DVec3::new(3.0, 2.0, 8.0)
    ));
}

#[test]
fn pov_parse_rejects_non_finite_and_canonical_is_exact() {
    assert!(Pov::parse("inf; 0; 0").is_err());
    assert!(Pov::parse("nan 0 0").is_err());
    assert!(Pov::canonical_from_normal(DVec3::ZERO).is_err());
    assert!(Pov::canonical_from_normal(DVec3::NAN).is_err());
    for p in [
        Pov::new(0.0, 50.0, 0.0),
        Pov::new(0.0, -20.0, 35.0),
        Pov::new(0.0, 80.0, -40.0),
    ] {
        let back = Pov::canonical_from_normal(p.plane_normal().unwrap()).unwrap();
        assert!(
            (back.y - p.y).abs() < 1e-9 && (back.z - p.z).abs() < 1e-9,
            "{p:?} → {back:?}"
        );
        assert_eq!(back.x, 0.0);
    }
}

#[test]
fn tilt_directions_and_angles() {
    let t = Pov::new(0.0, 100.0, 0.0).tilt().unwrap();
    assert!((t.angle_deg - 45.0).abs() < 1e-9);
    assert!((t.rising_towards.unwrap() - DVec2::new(0.0, -1.0)).length() < 1e-12);
    let t = Pov::new(0.0, 0.0, 50.0).tilt().unwrap();
    assert!((t.angle_deg - 0.5f64.atan().to_degrees()).abs() < 1e-9);
    assert!((t.rising_towards.unwrap() - DVec2::X).length() < 1e-12);
    assert_eq!(Pov::FLOOR_PLAN.tilt().unwrap().rising_towards, None);
    let front = Pov::FRONT.tilt().unwrap();
    assert!((front.angle_deg - 90.0).abs() < 1e-9);
    assert_eq!(front.rising_towards, None);
    // Upside-down plane: v = (−1, 0, ½) gives m = (−1/√5·½·2…) with m_z < 0; the rising
    // direction is flipped by sign(m_z).
    let down = Pov::new(-200.0, 0.0, 50.0).tilt().unwrap();
    assert!((down.angle_deg - (-2.0 / 5f64.sqrt()).acos().to_degrees()).abs() < 1e-9);
    assert!((down.rising_towards.unwrap() - DVec2::new(-1.0, 0.0)).length() < 1e-12);
}

// ------------------------------------------------------------------ slab and sections

#[test]
fn slab_tolerance_modes_and_window_test() {
    let s = Slab::new(DVec3::ZERO, Pov::FLOOR_PLAN, 4.0, SlabMode::Centred).unwrap();
    assert!(s.contains(DVec3::new(0.0, 0.0, 2.0 + 1e-10)));
    assert!(!s.contains(DVec3::new(0.0, 0.0, 2.0 + 1e-6)));
    assert!(!s.contains(DVec3::new(0.0, 0.0, -2.0 - 1e-6)));
    let f = Slab::new(DVec3::ZERO, Pov::FLOOR_PLAN, 4.0, SlabMode::InFront).unwrap();
    assert!(f.contains(DVec3::new(0.0, 0.0, -1e-10)));
    assert!(!f.contains(DVec3::new(0.0, 0.0, -1e-6)));
    assert!(!s.contains_all(&[]));
    assert!(s.contains_all(&[DVec3::ZERO, DVec3::new(5.0, 5.0, 1.0)]));
    assert!(!s.contains_all(&[DVec3::ZERO, DVec3::new(0.0, 0.0, 3.0)]));
    assert_eq!(clip_distances(&f, DVec3::new(0.0, 0.0, 1.0)), (3.0, 1.0));
    assert_eq!(clip_distances(&s, DVec3::new(0.0, 0.0, -1.0)), (3.0, 1.0));
}

#[test]
fn section_of_one_triangle_is_an_exact_open_segment() {
    let m = TriMesh {
        positions: vec![
            DVec3::ZERO,
            DVec3::new(2.0, 0.0, 0.0),
            DVec3::new(0.0, 0.0, 2.0),
        ],
        triangles: vec![[0, 1, 2]],
        edges: Vec::new(),
    };
    let loops = plane_section(&m, DVec3::Z, 1.0);
    assert_eq!(loops.len(), 1);
    let mut pts = loops[0].clone();
    pts.sort_by(|a, b| a.x.total_cmp(&b.x));
    assert_eq!(pts.len(), 2, "open chain is not closed");
    assert!(close3(pts[0], DVec3::new(0.0, 0.0, 1.0)) && close3(pts[1], DVec3::new(1.0, 0.0, 1.0)));
    assert!((polyline_length(&loops[0]) - 1.0).abs() < E);
    assert!(plane_section(&m, DVec3::Z, 5.0).is_empty());
    // A vertex exactly on the plane counts as above: the cut at z = 0 touches only vertices.
    assert!(plane_section(&m, DVec3::Z, 0.0).is_empty());
}

#[test]
fn torus_cut_through_the_middle_gives_two_circles() {
    let t = TriMesh::torus(40.0, 14.0, 64, 28);
    // Plane z = 14.5 (just above the middle ring): inner and outer circle.
    let loops = plane_section(&t, DVec3::Z, 14.5);
    assert_eq!(loops.len(), 2);
    for l in &loops {
        assert!(l.first() == l.last(), "closed");
        assert!(l.len() > 64);
    }
    let mut lengths: Vec<f64> = loops.iter().map(|l| polyline_length(l)).collect();
    lengths.sort_by(f64::total_cmp);
    assert!(lengths[0] < lengths[1]);
    assert!(
        lengths[0] > 2.0 * std::f64::consts::PI * 25.0 * 0.95
            && lengths[1] < 2.0 * std::f64::consts::PI * 54.0
    );
}

// ------------------------------------------------------------------ meshes

fn edge_use(m: &TriMesh) -> std::collections::HashMap<(u32, u32), usize> {
    let mut map = std::collections::HashMap::new();
    for t in &m.triangles {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            *map.entry((a.min(b), a.max(b))).or_insert(0) += 1;
        }
    }
    map
}

#[test]
fn torus_is_a_closed_manifold_of_genus_one() {
    let (r, s) = (12, 8);
    let t = TriMesh::torus(40.0, 14.0, r, s);
    assert_eq!(t.positions.len(), (r * s) as usize);
    assert_eq!(t.triangles.len(), (2 * r * s) as usize);
    assert_eq!(t.edges.len(), (2 * r * s) as usize);
    let edges = edge_use(&t);
    assert!(edges.values().all(|&n| n == 2), "closed manifold");
    let euler = t.positions.len() as i64 - edges.len() as i64 + t.triangles.len() as i64;
    assert_eq!(euler, 0, "V − E + F = 0 for a torus");
    let (lo, hi) = t.bounds();
    assert!((hi.z - 28.0).abs() < 1e-9 && lo.z.abs() < 1e-9);
    assert!((hi.x - 54.0).abs() < 1e-9);
}

#[test]
fn woven_revolution_is_closed_with_outward_normals() {
    let (rows, cols) = (5, 16);
    let m = TriMesh::woven_revolution(40.0, rows, cols, |z| 10.0 + z / 10.0);
    assert_eq!(m.positions.len(), (rows * cols + 2) as usize);
    assert_eq!(
        m.triangles.len(),
        (2 * (rows - 1) * cols + 2 * cols) as usize
    );
    assert_eq!(m.edges.len(), ((rows - 1) * cols + rows * cols) as usize);
    let edges = edge_use(&m);
    assert!(edges.values().all(|&n| n == 2));
    assert_eq!(
        m.positions.len() as i64 - edges.len() as i64 + m.triangles.len() as i64,
        2
    );
    let normals = m.vertex_normals();
    // Side vertices of the middle ring point away from the Z axis; cap centres point down / up.
    let i = (2 * cols) as usize;
    let radial = DVec3::new(m.positions[i].x, m.positions[i].y, 0.0).normalize();
    assert!(normals[i].dot(radial) > 0.9);
    assert!(close3(normals[(rows * cols) as usize], DVec3::NEG_Z));
    assert!(close3(normals[(rows * cols + 1) as usize], DVec3::Z));
    let (lo, hi) = m.bounds();
    assert!((hi.z - 40.0).abs() < E && lo.z.abs() < E && (hi.x - 14.0).abs() < 1e-9);
    let (c, r) = m.bounding_sphere();
    assert!((c.z - 20.0).abs() < 1e-9);
    assert!(r > 20.0 && r < 25.0);
}

#[test]
fn samples_have_the_documented_size() {
    let (lo, hi) = TriMesh::sample_cylinder().bounds();
    assert!((hi.z - lo.z - 100.0).abs() < E && (hi.x - 20.0).abs() < 1e-9);
    let (lo, hi) = TriMesh::sample_vase().bounds();
    assert!((hi.z - lo.z - 120.0).abs() < E);
}

// ------------------------------------------------------------------ camera

#[test]
fn sphere_point_exact_values() {
    assert!(close3(
        sphere_point(400.0, 300.0, 800.0, 600.0, 0.9),
        DVec3::Z
    ));
    // On the hyperbolic sheet at d = r: z = r/2, so x/z = 2.
    let p = sphere_point(400.0 + 0.9 * 300.0, 300.0, 800.0, 600.0, 0.9);
    assert!((p.x / p.z - 2.0).abs() < 1e-9 && p.y.abs() < E);
    // Above the centre: +y (screen up).
    assert!(sphere_point(400.0, 200.0, 800.0, 600.0, 0.9).y > 0.0);
    // Boundary of the sphere part, d² = r²/2: 45°.
    let d = 0.9 / 2f64.sqrt();
    let q = sphere_point(400.0, 300.0 - d * 300.0, 800.0, 600.0, 0.9);
    assert!((q.y - q.z).abs() < 1e-9);
}

#[test]
fn drag_quaternion_and_slerp_exact() {
    assert!(same_rotation(
        drag_quaternion(DVec3::Z, DVec3::Z),
        DQuat::IDENTITY
    ));
    let q = drag_quaternion(DVec3::Z, DVec3::X);
    assert!(close3(q * DVec3::Z, DVec3::X));
    assert!((q.angle_between(DQuat::IDENTITY).to_degrees() - 90.0).abs() < 1e-9);
    let a = DQuat::IDENTITY;
    let b = DQuat::from_rotation_z(std::f64::consts::FRAC_PI_2);
    let quarter = slerp(a, b, 0.25);
    assert!((quarter.angle_between(a).to_degrees() - 22.5).abs() < 1e-9);
    assert!(same_rotation(slerp(a, -b, 0.25), quarter), "shortest arc");
    let tiny = DQuat::from_rotation_z(1e-9);
    assert!(same_rotation(
        slerp(a, tiny, 0.5),
        DQuat::from_rotation_z(5e-10)
    ));
}

#[test]
fn standard_views_all_point_correctly() {
    let back = |v: StandardView| v.orientation() * DVec3::Z;
    assert!(close3(back(StandardView::Back), DVec3::Y));
    assert!(close3(back(StandardView::Right), DVec3::X));
    assert!(close3(back(StandardView::Left), DVec3::NEG_X));
    assert!(close3(back(StandardView::Bottom), DVec3::NEG_Z));
    assert!(close3(
        back(StandardView::Iso),
        DVec3::new(1.0, -1.0, 1.0).normalize()
    ));
    let names: Vec<&str> = StandardView::ALL.iter().map(|v| v.name()).collect();
    assert_eq!(
        names,
        ["Front", "Back", "Right", "Left", "Top", "Bottom", "Iso"]
    );
}

fn front() -> Camera {
    Camera {
        orientation: StandardView::Front.orientation(),
        distance: 100.0,
        ..Camera::default()
    }
}

#[test]
fn orbit_step_pan_zoom_and_extents_exact() {
    let mut c = front();
    c.orbit_step(true, 90.0);
    assert!(
        close3(c.axes().2, DVec3::X),
        "Front + 90° about the view's vertical = Right"
    );
    let mut c = front();
    c.orbit_step(false, -90.0);
    assert!(
        close3(c.axes().2, DVec3::Z),
        "−90° about the view's right axis looks down"
    );

    let mut c = front();
    let wpp = 2.0 * 100.0 * (35f64.to_radians() / 2.0).tan() / 600.0;
    c.pan(100.0, 50.0, 600.0);
    assert!(close3(c.pivot, DVec3::new(-100.0 * wpp, 0.0, 50.0 * wpp)));

    let mut c = front();
    c.zoom(2.0);
    assert!((c.distance - 50.0).abs() < E);
    c.zoom(1e-12);
    assert!((c.distance - 1e7).abs() < 1e-3, "clamped");

    let mut c = front();
    c.zoom_at(2.0, 400.0, 300.0, 800.0, 600.0);
    assert!(
        (c.distance - 50.0).abs() < E && close3(c.pivot, DVec3::ZERO),
        "centre zoom keeps the pivot"
    );
    let mut c = front();
    c.zoom_at(2.0, 800.0, 300.0, 800.0, 600.0);
    assert!(
        c.pivot.x > 0.0 && c.pivot.y.abs() < E,
        "zooming towards the right edge moves the pivot right"
    );

    let mut c = front();
    c.zoom_extents(DVec3::new(1.0, 2.0, 3.0), 10.0);
    assert!(close3(c.pivot, DVec3::new(1.0, 2.0, 3.0)));
    assert!((c.distance - 10.0 / (35f64.to_radians() / 2.0).sin() * 1.1).abs() < 1e-9);
}

#[test]
fn projection_puts_the_pivot_in_the_centre_and_the_top_edge_at_zero() {
    for orthographic in [false, true] {
        let c = Camera {
            orthographic,
            ..front()
        };
        let (x, y) = c.project(c.pivot, 800.0, 600.0);
        assert!((x - 400.0).abs() < 1e-9 && (y - 300.0).abs() < 1e-9);
        let h = c.distance * (c.fov_y_deg.to_radians() / 2.0).tan();
        let (_, top) = c.project(c.pivot + DVec3::Z * h, 800.0, 600.0);
        assert!(top.abs() < 1e-6, "{top}");
        let (right, _) = c.project(c.pivot + DVec3::X * h * 800.0 / 600.0, 800.0, 600.0);
        assert!((right - 800.0).abs() < 1e-6, "{right}");
    }
}

#[test]
fn level_horizon_removes_roll() {
    let mut c = front();
    c.orientation = (c.orientation * DQuat::from_rotation_z(0.4)).normalize();
    let back = c.axes().2;
    c.level_horizon();
    assert!(close3(c.axes().2, back));
    assert!(c.axes().0.z.abs() < 1e-12, "right axis is horizontal");
    assert!(close3(c.axes().1, DVec3::Z));
}

#[test]
fn turntable_drag_yaws_about_world_z() {
    let mut c = Camera {
        mode: OrbitMode::Turntable,
        ..front()
    };
    let s = c.begin_drag(400.0, 300.0, 800.0, 600.0);
    c.update_drag(&s, 700.0, 300.0, 800.0, 600.0); // half the smaller side → −90° yaw
    assert!(close3(c.axes().2, DVec3::NEG_X), "{:?}", c.axes().2);
    let mut c = Camera {
        mode: OrbitMode::Turntable,
        ..front()
    };
    let s = c.begin_drag(400.0, 300.0, 800.0, 600.0);
    c.update_drag(&s, 400.0, 450.0, 800.0, 600.0); // quarter → pitch −45°
    assert!((c.axes().2.dot(DVec3::NEG_Y) - 45f64.to_radians().cos()).abs() < 1e-9);
}

#[test]
fn trackball_drag_rotates_the_scene_with_the_pointer() {
    let mut c = front();
    let s = c.begin_drag(400.0, 300.0, 800.0, 600.0);
    c.update_drag(&s, 500.0, 300.0, 800.0, 600.0);
    // Dragging right turns the object right, i.e. the eye moves left (−X).
    assert!(c.axes().2.x < 0.0);
}

// ------------------------------------------------------------------ second round (mutation testing)

#[test]
fn ring_edges_join_neighbours_and_caps_sit_at_the_ends() {
    let (rows, cols) = (4, 8);
    let m = TriMesh::woven_revolution(30.0, rows, cols, |_| 5.0);
    for e in &m.edges {
        assert_ne!(e[0], e[1], "no degenerate edges");
        let d = (m.positions[e[0] as usize] - m.positions[e[1] as usize]).length();
        assert!(d > 1.0 && d < 10.1, "edges join neighbours: {d}");
    }
    let n = (rows * cols) as usize;
    assert!(close3(m.positions[n], DVec3::ZERO));
    assert!(close3(m.positions[n + 1], DVec3::new(0.0, 0.0, 30.0)));
}

#[test]
fn torus_normals_point_out_of_the_tube() {
    let t = TriMesh::torus(40.0, 14.0, 24, 12);
    let normals = t.vertex_normals();
    for (p, n) in t.positions.iter().zip(&normals) {
        let ring_centre = DVec3::new(p.x, p.y, 0.0).normalize() * 40.0 + DVec3::new(0.0, 0.0, 14.0);
        assert!(n.dot((*p - ring_centre).normalize()) > 0.95, "{p:?}");
    }
}

#[test]
fn vase_profile_is_the_documented_curve() {
    let v = TriMesh::sample_vase();
    let radius = |ring: usize| {
        let p = v.positions[ring * 48];
        DVec3::new(p.x, p.y, 0.0).length()
    };
    let profile = |z: f64| {
        let t = z / 120.0;
        28.0 + 16.0 * (std::f64::consts::PI * t * 1.2).sin() - 8.0 * t
    };
    for ring in [0usize, 6, 12, 18, 24] {
        let z = 120.0 * ring as f64 / 24.0;
        assert!((radius(ring) - profile(z)).abs() < 1e-9, "ring {ring}");
        assert!((v.positions[ring * 48].z - z).abs() < 1e-12);
    }
}

#[test]
fn canonical_pov_ignores_the_length_of_the_normal() {
    assert_eq!(
        Pov::canonical_from_normal(DVec3::new(0.0, -3.0, 0.0)).unwrap(),
        Pov::FRONT
    );
    assert_eq!(
        Pov::canonical_from_normal(DVec3::new(0.25, 0.0, 0.0)).unwrap(),
        Pov::RIGHT
    );
    let m = Pov::new(0.0, 0.0, 100.0).plane_normal().unwrap() * 7.0;
    assert_eq!(
        Pov::canonical_from_normal(m).unwrap(),
        Pov::new(0.0, 0.0, 100.0)
    );
}

#[test]
fn turntable_drag_down_looks_from_above() {
    let mut c = Camera {
        mode: OrbitMode::Turntable,
        ..front()
    };
    let s = c.begin_drag(400.0, 300.0, 800.0, 600.0);
    c.update_drag(&s, 400.0, 450.0, 800.0, 600.0);
    let back = c.axes().2;
    assert!(
        (back.z - 45f64.to_radians().sin()).abs() < 1e-9,
        "eye rises: {back:?}"
    );
}

#[test]
fn near_and_far_clipping_planes() {
    for orthographic in [false, true] {
        let c = Camera {
            orthographic,
            ..front()
        };
        let vp = c.projection_matrix(800.0 / 600.0) * c.view_matrix();
        let (_, _, back) = c.axes();
        let depth = |dist_from_eye: f64| {
            let p = c.eye() - back * dist_from_eye;
            let clip = vp * p.extend(1.0);
            clip.z / clip.w
        };
        // near = 1 mm (1 % of 100 mm), far = 100·100 + 1000 = 11 000 mm.
        assert!(depth(0.5) < 0.0, "closer than the near plane is clipped");
        assert!((0.0..=1.0).contains(&depth(1.5)));
        assert!((0.0..=1.0).contains(&depth(10_900.0)));
        assert!(depth(11_100.0) > 1.0, "beyond the far plane is clipped");
    }
}

#[test]
fn open_section_chain_starting_in_the_middle_is_one_polyline() {
    // A vertical strip x ∈ [0, 3], z ∈ [0, 2], numbered so that the smallest edge keys lie in
    // the middle: walking must first go back to one end.
    let columns = [2.0, 1.0, 3.0, 0.0]; // vertex k: bottom 2k, top 2k+1 at x = columns[k]
    let mut positions = Vec::new();
    for x in columns {
        positions.push(DVec3::new(x, 0.0, 0.0));
        positions.push(DVec3::new(x, 0.0, 2.0));
    }
    let col = |x: usize| columns.iter().position(|c| *c == x as f64).unwrap() as u32;
    let mut triangles = Vec::new();
    for x in 0..3 {
        let (a, b) = (col(x), col(x + 1));
        triangles.push([2 * a, 2 * b, 2 * b + 1]);
        triangles.push([2 * a, 2 * b + 1, 2 * a + 1]);
    }
    let m = TriMesh {
        positions,
        triangles,
        edges: Vec::new(),
    };
    let loops = plane_section(&m, DVec3::Z, 1.0);
    assert_eq!(loops.len(), 1, "one chain, not split");
    assert_eq!(loops[0].len(), 7);
    assert!(loops[0].first() != loops[0].last(), "open");
    assert!((polyline_length(&loops[0]) - 3.0).abs() < 1e-12);
    let ends: Vec<f64> = [loops[0][0].x, loops[0][6].x].to_vec();
    assert!(ends.contains(&0.0) && ends.contains(&3.0), "{ends:?}");
}
