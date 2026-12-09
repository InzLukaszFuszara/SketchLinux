// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exact checks of cutting a slab out of a mesh: both parts are closed, valid and together
//! hold the volume of the whole.

use super::*;
use sketch_core::TriMesh;

/// Volume enclosed by a closed mesh (divergence theorem over fans of its faces).
fn volume(m: &PolyMesh) -> f64 {
    let index = m.vertex_index();
    m.faces
        .iter()
        .map(|f| {
            let p = m.face_points(f, &index);
            (1..p.len() - 1)
                .map(|k| p[0].dot(p[k].cross(p[k + 1])) / 6.0)
                .sum::<f64>()
        })
        .sum()
}

/// Every half-edge has its twin: the mesh is closed and consistently oriented.
fn closed(m: &PolyMesh) -> bool {
    let mut half = BTreeSet::new();
    for f in &m.faces {
        let k = f.verts.len();
        for i in 0..k {
            half.insert((f.verts[i], f.verts[(i + 1) % k]));
        }
    }
    half.iter().all(|(u, v)| half.contains(&(*v, *u)))
}

fn heights(m: &PolyMesh) -> (f64, f64) {
    m.vertices.iter().fold((f64::MAX, f64::MIN), |(lo, hi), v| {
        (lo.min(v.pos.z), hi.max(v.pos.z))
    })
}

#[test]
fn a_box_cut_through_its_middle_gives_two_closed_boxes() {
    let b = PolyMesh::cuboid(DVec3::ZERO, DVec3::splat(10.0));
    let (outside, slice) = cut_slab(&b, DVec3::Z, 3.0, 7.0);
    for part in [&outside, &slice] {
        part.validate().unwrap();
        assert!(closed(part));
    }
    assert!((volume(&slice) - 400.0).abs() < 1e-9);
    assert!((volume(&outside) - 600.0).abs() < 1e-9);
    assert_eq!(heights(&slice), (3.0, 7.0));
    // Two caps of one quad each, and four side quads.
    assert_eq!(slice.faces.len(), 6);
    assert!(slice.faces.iter().all(|f| f.verts.len() == 4));
    // The two pieces outside are one mesh with 12 faces; untouched faces keep their ids.
    assert_eq!(outside.faces.len(), 12);
    let top = b
        .faces
        .iter()
        .find(|f| b.face_normal(f, &b.vertex_index()).z > 0.9)
        .unwrap();
    assert!(outside.faces.iter().any(|f| f.id == top.id));
    // No id is used by both meshes for a new element, and the counters run past them all.
    for part in [&outside, &slice] {
        assert!(part.vertices.iter().all(|v| v.id < part.next_vertex));
        assert!(part.faces.iter().all(|f| f.id < part.next_face));
    }
}

#[test]
fn a_slab_beside_or_around_a_box_cuts_nothing() {
    let b = PolyMesh::cuboid(DVec3::ZERO, DVec3::splat(10.0));
    let (outside, slice) = cut_slab(&b, DVec3::Z, 20.0, 30.0);
    assert!(slice.faces.is_empty());
    assert_eq!(outside.faces.len(), 6);
    let (outside, slice) = cut_slab(&b, DVec3::Z, -1.0, 11.0);
    assert!(outside.faces.is_empty());
    assert_eq!(slice.faces.len(), 6);
    // A plane through the box's top: the top face stays the slice's, no cap is added.
    let (outside, slice) = cut_slab(&b, DVec3::Z, 5.0, 10.0);
    assert!(closed(&slice) && closed(&outside));
    assert_eq!(slice.faces.len(), 6);
    assert!((volume(&slice) - 500.0).abs() < 1e-9);
}

#[test]
fn a_torus_cut_through_its_hole_is_closed_by_rings_with_holes() {
    let t = PolyMesh::from_trimesh(&TriMesh::torus(40.0, 14.0, 32, 12));
    let whole = volume(&t);
    // Horizontal: the caps are rings (outline with a hole).
    let (outside, slice) = cut_slab(&t, DVec3::Z, -3.0, 4.0);
    for part in [&outside, &slice] {
        part.validate().unwrap();
        assert!(closed(part), "a part is open");
    }
    assert!((volume(&outside) + volume(&slice) - whole).abs() < 1e-6 * whole);
    // Vertical, off centre: the slice is two separate pieces of the ring.
    let (outside, slice) = cut_slab(&t, DVec3::X, -5.0, 5.0);
    assert!(closed(&outside) && closed(&slice));
    assert!((volume(&outside) + volume(&slice) - whole).abs() < 1e-6 * whole);
    assert!(volume(&slice) > 0.0);
}

#[test]
fn a_tilted_slab_conserves_the_volume_of_a_box() {
    let b = PolyMesh::cuboid(DVec3::ZERO, DVec3::splat(10.0));
    let m = DVec3::new(1.0, 2.0, 3.0);
    let (outside, slice) = cut_slab(&b, m, 10.0, 25.0);
    assert!(closed(&outside) && closed(&slice));
    assert!((volume(&outside) + volume(&slice) - 1000.0).abs() < 1e-9);
    assert!(slice.vertices.iter().all(|v| {
        let f = m.dot(v.pos);
        (10.0 - 1e-9..=25.0 + 1e-9).contains(&f)
    }));
}

/// Half-edges without a twin: the open boundary.
fn open_edges(m: &PolyMesh) -> Vec<(u32, u32)> {
    let mut half = BTreeSet::new();
    for f in &m.faces {
        let k = f.verts.len();
        for i in 0..k {
            half.insert((f.verts[i], f.verts[(i + 1) % k]));
        }
    }
    half.iter()
        .filter(|(u, v)| !half.contains(&(*v, *u)))
        .copied()
        .collect()
}

#[test]
fn cutting_one_side_face_leaves_an_opening_without_cracks() {
    let b = PolyMesh::cuboid(DVec3::ZERO, DVec3::splat(10.0));
    let index = b.vertex_index();
    let side = b
        .faces
        .iter()
        .find(|f| b.face_normal(f, &index).x < -0.9)
        .unwrap()
        .id;
    let (rest, slice) = cut_faces(&b, &BTreeSet::from([side]), DVec3::Z, 3.0, 7.0);
    rest.validate().unwrap();
    slice.validate().unwrap();
    // The slice is the band of the side face in the slab, one open quad.
    assert_eq!(slice.faces.len(), 1);
    assert_eq!(heights(&slice), (3.0, 7.0));
    assert!(slice.vertices.iter().all(|v| v.pos.x == 0.0));
    assert_eq!(open_edges(&slice).len(), 4);
    // The rest: five whole faces and the side's two bands, with an opening of four edges where
    // the slice was; the neighbours took the new points, so nothing else is open.
    assert_eq!(rest.faces.len(), 7);
    let opening = open_edges(&rest);
    assert_eq!(opening.len(), 4, "{opening:?}");
    let ids = rest.vertex_index();
    for (u, v) in opening {
        let (p, q) = (rest.vertices[ids[&u]].pos, rest.vertices[ids[&v]].pos);
        assert!(p.x == 0.0 && q.x == 0.0 && (3.0..=7.0).contains(&p.z));
    }
    for part in [&rest, &slice] {
        assert!(part.vertices.iter().all(|v| v.id < part.next_vertex));
        assert!(part.faces.iter().all(|f| f.id < part.next_face));
    }
}

#[test]
fn faces_not_chosen_or_outside_the_slab_are_not_cut() {
    let b = PolyMesh::cuboid(DVec3::ZERO, DVec3::splat(10.0));
    let index = b.vertex_index();
    let top = b
        .faces
        .iter()
        .find(|f| b.face_normal(f, &index).z > 0.9)
        .unwrap()
        .id;
    let (rest, slice) = cut_faces(&b, &BTreeSet::from([top]), DVec3::Z, 3.0, 7.0);
    assert!(slice.faces.is_empty());
    assert_eq!(rest.faces.len(), 6);
    assert!(closed(&rest));
    let (rest, slice) = cut_faces(&b, &BTreeSet::new(), DVec3::Z, 3.0, 7.0);
    assert!(slice.faces.is_empty());
    assert_eq!(rest.faces, b.faces);
}
