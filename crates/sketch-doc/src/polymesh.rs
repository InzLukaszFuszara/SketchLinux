// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Polygon meshes with stable element ids (ROADMAP §3.4 *Kinds and identity*).
//!
//! Vertices and faces carry ids that never change and are never reused within a mesh; an edge
//! is identified by the (sorted) ids of its two vertices. Buffer positions are an implementation
//! detail and never leave this module.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use glam::DVec3;
use serde::{Deserialize, Serialize};
use sketch_core::TriMesh;

/// A mesh vertex.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Vertex {
    /// Stable id within the mesh.
    pub id: u32,
    /// Position in the body's local coordinates (mm).
    pub pos: DVec3,
}

/// A polygon face: vertex ids counter-clockwise seen from outside.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Face {
    /// Stable id within the mesh.
    pub id: u32,
    /// Vertex ids of the boundary loop.
    pub verts: Vec<u32>,
}

/// An edge key `(a, b)` with `a < b`.
pub type EdgeKey = (u32, u32);

/// Sorted edge key.
pub fn edge_key(a: u32, b: u32) -> EdgeKey {
    (a.min(b), a.max(b))
}

/// A polygon mesh.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PolyMesh {
    /// Vertices in storage order.
    pub vertices: Vec<Vertex>,
    /// Faces in storage order.
    pub faces: Vec<Face>,
    /// Next unused vertex id.
    pub next_vertex: u32,
    /// Next unused face id.
    pub next_face: u32,
}

impl PolyMesh {
    /// Builds a polygon mesh from a triangle mesh: triangles that share an edge which is not one
    /// of the mesh's drawn edges (a quad diagonal, a cap spoke) are merged into one polygon.
    pub fn from_trimesh(tri: &TriMesh) -> Self {
        let drawn: BTreeSet<EdgeKey> = tri.edges.iter().map(|[a, b]| edge_key(*a, *b)).collect();
        // Union-find over triangles joined across hidden edges.
        let n = tri.triangles.len();
        let mut parent: Vec<usize> = (0..n).collect();
        fn find(p: &mut [usize], mut i: usize) -> usize {
            while p[i] != i {
                p[i] = p[p[i]];
                i = p[i];
            }
            i
        }
        let mut by_edge: HashMap<EdgeKey, usize> = HashMap::new();
        for (t, tr) in tri.triangles.iter().enumerate() {
            for k in 0..3 {
                let e = edge_key(tr[k], tr[(k + 1) % 3]);
                if drawn.is_empty() || drawn.contains(&e) {
                    continue;
                }
                if let Some(&o) = by_edge.get(&e) {
                    let (ra, rb) = (find(&mut parent, t), find(&mut parent, o));
                    parent[ra] = rb;
                } else {
                    by_edge.insert(e, t);
                }
            }
        }
        let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for t in 0..n {
            let r = find(&mut parent, t);
            groups.entry(r).or_default().push(t);
        }
        let mut faces = Vec::new();
        for tris in groups.values() {
            // Boundary of the group: directed edges whose reverse is not in the group.
            let directed: BTreeSet<(u32, u32)> = tris
                .iter()
                .flat_map(|&t| {
                    let tr = tri.triangles[t];
                    (0..3).map(move |k| (tr[k], tr[(k + 1) % 3]))
                })
                .collect();
            let next: HashMap<u32, u32> = directed
                .iter()
                .filter(|(a, b)| !directed.contains(&(*b, *a)))
                .map(|(a, b)| (*a, *b))
                .collect();
            let Some(&start) = next.keys().min() else {
                continue;
            };
            let mut loop_ = vec![start];
            let mut v = next[&start];
            while v != start && loop_.len() <= next.len() {
                loop_.push(v);
                match next.get(&v) {
                    Some(&w) => v = w,
                    None => break,
                }
            }
            if loop_.len() == next.len() && loop_.len() >= 3 {
                faces.push(loop_);
            } else {
                // Not a simple disc: keep the triangles.
                faces.extend(tris.iter().map(|&t| tri.triangles[t].to_vec()));
            }
        }
        // Drop vertices no face uses (e.g. the centres of fan caps) and renumber densely.
        let used: BTreeSet<u32> = faces.iter().flatten().copied().collect();
        let map: HashMap<u32, u32> = used
            .iter()
            .enumerate()
            .map(|(i, v)| (*v, i as u32))
            .collect();
        let vertices = used
            .iter()
            .map(|v| Vertex {
                id: map[v],
                pos: tri.positions[*v as usize],
            })
            .collect::<Vec<_>>();
        let faces = faces
            .into_iter()
            .enumerate()
            .map(|(i, f)| Face {
                id: i as u32,
                verts: f.iter().map(|v| map[v]).collect(),
            })
            .collect::<Vec<_>>();
        Self {
            next_vertex: vertices.len() as u32,
            next_face: faces.len() as u32,
            vertices,
            faces,
        }
    }

    /// An axis-aligned box with its minimum corner at `min` and the given size: 8 vertices,
    /// 12 edges and 6 quad faces (bottom, top, front, back, left, right).
    pub fn cuboid(min: DVec3, size: DVec3) -> Self {
        let p = |x: f64, y: f64, z: f64| min + size * DVec3::new(x, y, z);
        let pos = [
            p(0., 0., 0.),
            p(1., 0., 0.),
            p(1., 1., 0.),
            p(0., 1., 0.),
            p(0., 0., 1.),
            p(1., 0., 1.),
            p(1., 1., 1.),
            p(0., 1., 1.),
        ];
        let faces: [[u32; 4]; 6] = [
            [0, 3, 2, 1], // bottom (−Z)
            [4, 5, 6, 7], // top (+Z)
            [0, 1, 5, 4], // front (−Y)
            [2, 3, 7, 6], // back (+Y)
            [3, 0, 4, 7], // left (−X)
            [1, 2, 6, 5], // right (+X)
        ];
        Self {
            vertices: pos
                .iter()
                .enumerate()
                .map(|(i, p)| Vertex {
                    id: i as u32,
                    pos: *p,
                })
                .collect(),
            faces: faces
                .iter()
                .enumerate()
                .map(|(i, f)| Face {
                    id: i as u32,
                    verts: f.to_vec(),
                })
                .collect(),
            next_vertex: 8,
            next_face: 6,
        }
    }

    /// Index of a vertex id in `vertices`.
    pub fn vertex_index(&self) -> HashMap<u32, usize> {
        self.vertices
            .iter()
            .enumerate()
            .map(|(i, v)| (v.id, i))
            .collect()
    }

    /// Position of a vertex id.
    pub fn position(&self, id: u32) -> Option<DVec3> {
        self.vertices.iter().find(|v| v.id == id).map(|v| v.pos)
    }

    /// The face with this id.
    pub fn face(&self, id: u32) -> Option<&Face> {
        self.faces.iter().find(|f| f.id == id)
    }

    /// All edges, sorted.
    pub fn edges(&self) -> BTreeSet<EdgeKey> {
        self.faces
            .iter()
            .flat_map(|f| {
                let n = f.verts.len();
                (0..n).map(move |k| edge_key(f.verts[k], f.verts[(k + 1) % n]))
            })
            .collect()
    }

    /// Faces around each edge.
    pub fn edge_faces(&self) -> HashMap<EdgeKey, Vec<u32>> {
        let mut m: HashMap<EdgeKey, Vec<u32>> = HashMap::new();
        for f in &self.faces {
            let n = f.verts.len();
            for k in 0..n {
                m.entry(edge_key(f.verts[k], f.verts[(k + 1) % n]))
                    .or_default()
                    .push(f.id);
            }
        }
        m
    }

    /// Edge neighbours of each vertex.
    pub fn vertex_neighbours(&self) -> HashMap<u32, BTreeSet<u32>> {
        let mut m: HashMap<u32, BTreeSet<u32>> = HashMap::new();
        for (a, b) in self.edges() {
            m.entry(a).or_default().insert(b);
            m.entry(b).or_default().insert(a);
        }
        m
    }

    /// Positions of a face's vertices.
    pub fn face_points(&self, face: &Face, index: &HashMap<u32, usize>) -> Vec<DVec3> {
        face.verts
            .iter()
            .filter_map(|v| index.get(v).map(|i| self.vertices[*i].pos))
            .collect()
    }

    /// Newell normal times twice the area of a planar polygon.
    pub fn polygon_area_vector(points: &[DVec3]) -> DVec3 {
        let n = points.len();
        (0..n).fold(DVec3::ZERO, |acc, k| {
            acc + points[k].cross(points[(k + 1) % n])
        })
    }

    /// Area of a face (mm²).
    pub fn face_area(&self, face: &Face, index: &HashMap<u32, usize>) -> f64 {
        Self::polygon_area_vector(&self.face_points(face, index)).length() / 2.0
    }

    /// Unit normal of a face.
    pub fn face_normal(&self, face: &Face, index: &HashMap<u32, usize>) -> DVec3 {
        Self::polygon_area_vector(&self.face_points(face, index)).normalize_or_zero()
    }

    /// Fan triangulation of every face (faces are convex or nearly so); returns the triangle
    /// corners as vertex indices and the face id of each triangle.
    pub fn triangulate(&self) -> (Vec<[u32; 3]>, Vec<u32>) {
        let index = self.vertex_index();
        let mut tris = Vec::new();
        let mut owner = Vec::new();
        for f in &self.faces {
            let idx: Vec<u32> = f
                .verts
                .iter()
                .filter_map(|v| index.get(v).map(|i| *i as u32))
                .collect();
            for k in 1..idx.len().saturating_sub(1) {
                tris.push([idx[0], idx[k], idx[k + 1]]);
                owner.push(f.id);
            }
        }
        (tris, owner)
    }

    /// Moves vertices by `delta`.
    pub fn move_vertices(&mut self, ids: &BTreeSet<u32>, delta: DVec3) {
        for v in &mut self.vertices {
            if ids.contains(&v.id) {
                v.pos += delta;
            }
        }
    }

    /// Splits the edge `(a, b)` at parameter `t` (from `a`): inserts a new vertex into every
    /// face that uses the edge and returns its id.
    pub fn split_edge(&mut self, a: u32, b: u32, t: f64) -> Option<u32> {
        let (pa, pb) = (self.position(a)?, self.position(b)?);
        let id = self.next_vertex;
        self.next_vertex += 1;
        self.vertices.push(Vertex {
            id,
            pos: pa.lerp(pb, t),
        });
        for f in &mut self.faces {
            let n = f.verts.len();
            for k in 0..n {
                let (u, v) = (f.verts[k], f.verts[(k + 1) % n]);
                if edge_key(u, v) == edge_key(a, b) {
                    f.verts.insert(k + 1, id);
                    break;
                }
            }
        }
        Some(id)
    }

    /// Merges vertex `remove` into `keep`; faces that collapse below three vertices vanish.
    /// Returns the ids of the vanished faces.
    pub fn merge_vertices(&mut self, keep: u32, remove: u32) -> Vec<u32> {
        let mut vanished = Vec::new();
        for f in &mut self.faces {
            for v in &mut f.verts {
                if *v == remove {
                    *v = keep;
                }
            }
            // `keep` now appears at most twice; after `dedup` only the wrap-around pair can
            // remain, and a face shorter than three vanishes anyway.
            f.verts.dedup();
            if f.verts.len() >= 3 && f.verts.first() == f.verts.last() {
                f.verts.pop();
            }
            if f.verts.len() < 3 {
                vanished.push(f.id);
            }
        }
        self.faces.retain(|f| f.verts.len() >= 3);
        self.vertices.retain(|v| v.id != remove);
        vanished
    }

    /// Removes faces and then every vertex no face uses; returns the removed vertex ids.
    pub fn delete_faces(&mut self, ids: &BTreeSet<u32>) -> Vec<u32> {
        self.faces.retain(|f| !ids.contains(&f.id));
        self.remove_unused_vertices()
    }

    /// Removes vertices that no face uses; returns their ids.
    pub fn remove_unused_vertices(&mut self) -> Vec<u32> {
        let used: BTreeSet<u32> = self.faces.iter().flat_map(|f| f.verts.clone()).collect();
        let removed = self
            .vertices
            .iter()
            .filter(|v| !used.contains(&v.id))
            .map(|v| v.id)
            .collect();
        self.vertices.retain(|v| used.contains(&v.id));
        removed
    }

    /// Checks the invariants a loaded mesh must hold: unique ids below the counters, faces
    /// of at least three distinct existing vertices, finite positions.
    pub fn validate(&self) -> Result<(), String> {
        let mut ids = std::collections::BTreeSet::new();
        for v in &self.vertices {
            if v.id >= self.next_vertex || !ids.insert(v.id) {
                return Err(format!("bad vertex id {}", v.id));
            }
            if !v.pos.is_finite() {
                return Err(format!("vertex {} is not finite", v.id));
            }
        }
        let mut fids = std::collections::BTreeSet::new();
        for f in &self.faces {
            if f.id >= self.next_face || !fids.insert(f.id) {
                return Err(format!("bad face id {}", f.id));
            }
            let distinct: std::collections::BTreeSet<_> = f.verts.iter().collect();
            if f.verts.len() < 3 || distinct.len() != f.verts.len() {
                return Err(format!("face {} is degenerate", f.id));
            }
            if f.verts.iter().any(|v| !ids.contains(v)) {
                return Err(format!("face {} uses a missing vertex", f.id));
            }
        }
        Ok(())
    }

    /// Approximate memory use in bytes (for the undo budget).
    pub fn bytes(&self) -> usize {
        self.vertices.len() * std::mem::size_of::<Vertex>()
            + self
                .faces
                .iter()
                .map(|f| std::mem::size_of::<Face>() + f.verts.len() * 4)
                .sum::<usize>()
    }
}

#[cfg(test)]
mod checks;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn box_has_8_vertices_12_edges_6_faces_and_outward_normals() {
        let m = PolyMesh::cuboid(DVec3::ZERO, DVec3::splat(10.0));
        assert_eq!(m.vertices.len(), 8);
        assert_eq!(m.edges().len(), 12);
        assert_eq!(m.faces.len(), 6);
        let idx = m.vertex_index();
        let centre = DVec3::splat(5.0);
        for f in &m.faces {
            let pts = m.face_points(f, &idx);
            let c = pts.iter().sum::<DVec3>() / pts.len() as f64;
            assert!(
                m.face_normal(f, &idx).dot(c - centre) > 0.0,
                "face {}",
                f.id
            );
            assert!((m.face_area(f, &idx) - 100.0).abs() < 1e-9);
        }
    }

    #[test]
    fn quads_are_recovered_from_the_torus_sample() {
        let t = TriMesh::torus(40.0, 14.0, 64, 28);
        let m = PolyMesh::from_trimesh(&t);
        assert_eq!(m.faces.len(), 64 * 28);
        assert!(m.faces.iter().all(|f| f.verts.len() == 4));
        assert_eq!(m.edges().len(), 2 * 64 * 28);
    }

    #[test]
    fn cylinder_caps_become_one_polygon_each() {
        let m = PolyMesh::from_trimesh(&TriMesh::sample_cylinder());
        let caps = m.faces.iter().filter(|f| f.verts.len() == 63).count();
        assert_eq!(caps, 2);
        assert_eq!(m.faces.len(), 50 * 63 + 2);
    }

    #[test]
    fn splitting_an_edge_inserts_the_vertex_in_both_faces() {
        let mut m = PolyMesh::cuboid(DVec3::ZERO, DVec3::splat(10.0));
        let v = m.split_edge(0, 1, 0.5).unwrap();
        assert_eq!(m.position(v), Some(DVec3::new(5.0, 0.0, 0.0)));
        assert_eq!(m.faces.iter().filter(|f| f.verts.contains(&v)).count(), 2);
        assert_eq!(m.edges().len(), 13);
        let (tris, _) = m.triangulate();
        assert_eq!(tris.len(), 12 + 2);
    }
}
