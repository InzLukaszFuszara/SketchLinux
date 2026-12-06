// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exact checks of the polygon mesh: building it from triangles, editing and validating it
//! (ROADMAP §6.2: the nightly mutation run must find these functions covered).

use super::*;

fn unit_box() -> PolyMesh {
    PolyMesh::cuboid(DVec3::ZERO, DVec3::splat(10.0))
}

fn verts(m: &PolyMesh, f: u32) -> Vec<u32> {
    m.face(f).unwrap().verts.clone()
}

#[test]
fn edge_keys_are_sorted() {
    assert_eq!(edge_key(3, 1), (1, 3));
    assert_eq!(edge_key(1, 3), (1, 3));
    assert_eq!(edge_key(2, 2), (2, 2));
}

fn p(x: f64, y: f64) -> DVec3 {
    DVec3::new(x, y, 0.0)
}

#[test]
fn two_triangles_with_a_hidden_diagonal_make_a_quad() {
    let quad = TriMesh {
        positions: vec![p(0.0, 0.0), p(1.0, 0.0), p(1.0, 1.0), p(0.0, 1.0)],
        triangles: vec![[0, 1, 2], [0, 2, 3]],
        edges: vec![[0, 1], [1, 2], [2, 3], [3, 0]],
    };
    let m = PolyMesh::from_trimesh(&quad);
    assert_eq!(m.faces.len(), 1);
    assert_eq!(m.faces[0].verts, vec![0, 1, 2, 3]);
    assert_eq!((m.next_vertex, m.next_face), (4, 1));
    // Without drawn edges every triangle stays a face.
    let bare = TriMesh {
        edges: Vec::new(),
        ..quad
    };
    let m = PolyMesh::from_trimesh(&bare);
    assert_eq!(
        m.faces.iter().map(|f| f.verts.clone()).collect::<Vec<_>>(),
        vec![vec![0, 1, 2], vec![0, 2, 3]]
    );
}

#[test]
fn a_fan_becomes_one_polygon_without_its_centre() {
    let fan = TriMesh {
        positions: vec![p(0.0, 0.0), p(2.0, 0.0), p(1.0, 2.0), p(1.0, 0.7)],
        triangles: vec![[3, 0, 1], [3, 1, 2], [3, 2, 0]],
        edges: vec![[0, 1], [1, 2], [2, 0]],
    };
    let m = PolyMesh::from_trimesh(&fan);
    assert_eq!(m.vertices.len(), 3);
    assert_eq!(m.faces.len(), 1);
    assert_eq!(m.faces[0].verts, vec![0, 1, 2]);
    assert!(m.vertices.iter().all(|v| v.pos != p(1.0, 0.7)));
}

#[test]
fn a_ring_of_triangles_is_no_disc_and_keeps_its_triangles() {
    // Outer square 0–3, inner square 4–7; only the two boundaries are drawn.
    let positions = vec![
        p(0.0, 0.0),
        p(3.0, 0.0),
        p(3.0, 3.0),
        p(0.0, 3.0),
        p(1.0, 1.0),
        p(2.0, 1.0),
        p(2.0, 2.0),
        p(1.0, 2.0),
    ];
    let mut triangles = Vec::new();
    let mut edges = Vec::new();
    for i in 0..4u32 {
        let (o0, o1, n0, n1) = (i, (i + 1) % 4, 4 + i, 4 + (i + 1) % 4);
        triangles.push([o0, o1, n1]);
        triangles.push([o0, n1, n0]);
        edges.push([o0, o1]);
        edges.push([n0, n1]);
    }
    let m = PolyMesh::from_trimesh(&TriMesh {
        positions,
        triangles,
        edges,
    });
    assert_eq!(m.faces.len(), 8);
    assert!(m.faces.iter().all(|f| f.verts.len() == 3));
}

#[test]
fn fan_triangulation_of_quads() {
    let m = unit_box();
    let (tris, owner) = m.triangulate();
    assert_eq!(tris.len(), 12);
    // Face 1 (top) is 4, 5, 6, 7.
    assert_eq!(tris[2], [4, 5, 6]);
    assert_eq!(tris[3], [4, 6, 7]);
    assert_eq!(&owner[..4], &[0, 0, 1, 1]);
}

#[test]
fn splitting_an_edge_takes_the_next_id() {
    let mut m = unit_box();
    assert_eq!(m.split_edge(0, 1, 0.25), Some(8));
    assert_eq!(m.next_vertex, 9);
    assert_eq!(m.position(8), Some(DVec3::new(2.5, 0.0, 0.0)));
    assert_eq!(verts(&m, 0), vec![0, 3, 2, 1, 8]);
    assert_eq!(verts(&m, 2), vec![0, 8, 1, 5, 4]);
    assert_eq!(m.split_edge(0, 99, 0.5), None);
    assert_eq!(m.next_vertex, 9);
}

#[test]
fn merging_neighbours_closes_faces_and_drops_collapsed_ones() {
    // A box: merging 1 into 0 leaves triangles, nothing vanishes.
    let mut m = unit_box();
    assert!(m.merge_vertices(0, 1).is_empty());
    assert_eq!(verts(&m, 0), vec![0, 3, 2]);
    assert_eq!(verts(&m, 2), vec![0, 5, 4]);
    assert_eq!(verts(&m, 5), vec![0, 2, 6, 5]);
    assert_eq!(m.faces.len(), 6);
    assert!(m.position(1).is_none());
    assert!(m.position(0).is_some());
    // Two triangles: merging along their own edge removes the first.
    let mut t = PolyMesh::from_trimesh(&TriMesh {
        positions: vec![p(0.0, 0.0), p(1.0, 0.0), p(1.0, 1.0), p(0.0, 1.0)],
        triangles: vec![[0, 1, 2], [0, 2, 3]],
        edges: Vec::new(),
    });
    assert_eq!(t.merge_vertices(0, 1), vec![0]);
    assert_eq!(t.faces.len(), 1);
    assert_eq!(t.faces[0].verts, vec![0, 2, 3]);
    assert_eq!(t.vertices.len(), 3);
    // Merging the first and last corner of a triangle closes it into a doubled edge: it goes.
    let mut t = PolyMesh::from_trimesh(&TriMesh {
        positions: vec![p(0.0, 0.0), p(1.0, 0.0), p(1.0, 1.0), p(0.0, 1.0)],
        triangles: vec![[0, 1, 2], [0, 2, 3]],
        edges: Vec::new(),
    });
    assert_eq!(t.merge_vertices(0, 3), vec![1]);
    assert_eq!(t.faces.len(), 1);
    assert_eq!(t.faces[0].verts, vec![0, 1, 2]);
}

#[test]
fn deleting_faces_removes_the_vertices_they_alone_used() {
    let mut m = unit_box();
    assert!(m.delete_faces(&[0].into_iter().collect()).is_empty());
    assert_eq!(m.faces.len(), 5);
    assert!(m.face(0).is_none());
    // The three faces around vertex 6.
    let mut m = unit_box();
    assert_eq!(m.delete_faces(&[1, 3, 5].into_iter().collect()), vec![6]);
    assert_eq!(m.vertices.len(), 7);
    let mut m = unit_box();
    m.vertices.push(Vertex {
        id: 8,
        pos: DVec3::ONE,
    });
    m.next_vertex = 9;
    assert_eq!(m.remove_unused_vertices(), vec![8]);
    assert_eq!(m.vertices.len(), 8);
    assert!(m.remove_unused_vertices().is_empty());
}

#[test]
fn validation_finds_every_broken_invariant() {
    assert_eq!(unit_box().validate(), Ok(()));
    let broken = |edit: fn(&mut PolyMesh)| {
        let mut m = unit_box();
        edit(&mut m);
        m.validate().unwrap_err()
    };
    assert_eq!(broken(|m| m.next_vertex = 7), "bad vertex id 7");
    assert_eq!(broken(|m| m.vertices[1].id = 0), "bad vertex id 0");
    assert_eq!(
        broken(|m| m.vertices[2].pos.y = f64::NAN),
        "vertex 2 is not finite"
    );
    assert_eq!(broken(|m| m.next_face = 5), "bad face id 5");
    assert_eq!(broken(|m| m.faces[1].id = 0), "bad face id 0");
    assert_eq!(
        broken(|m| m.faces[3].verts.truncate(2)),
        "face 3 is degenerate"
    );
    assert_eq!(broken(|m| m.faces[3].verts[1] = 2), "face 3 is degenerate");
    assert_eq!(
        broken(|m| m.faces[4].verts[0] = 9),
        "face 4 uses a missing vertex"
    );
    // A triangle is fine.
    let mut m = unit_box();
    m.faces[0].verts.pop();
    assert_eq!(m.validate(), Ok(()));
}

#[test]
fn memory_estimate() {
    let m = unit_box();
    let expected = 8 * std::mem::size_of::<Vertex>() + 6 * (std::mem::size_of::<Face>() + 4 * 4);
    assert_eq!(m.bytes(), expected);
    let mut tri = unit_box();
    tri.faces[0].verts.pop();
    assert_eq!(tri.bytes(), expected - 4);
}
