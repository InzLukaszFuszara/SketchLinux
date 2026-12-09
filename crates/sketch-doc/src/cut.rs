// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cutting a slab out of a polygon mesh (ROADMAP §3.15 *Transforms in the section*, *Cut out*):
//! the mesh is split by the slab's two planes and every cut is closed by flat faces, so a closed
//! body gives two closed parts — `[MATH-15.4]`. Cutting chosen faces only leaves both parts
//! open ([`cut_faces`]).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use glam::{DVec2, DVec3};

use crate::polymesh::{Face, PolyMesh, Vertex, edge_key};

/// Which side of a level a value lies on: `-1` below, `0` on it (within `eps`), `1` above.
fn side(f: f64, level: f64, eps: f64) -> i8 {
    if f < level - eps {
        -1
    } else if f > level + eps {
        1
    } else {
        0
    }
}

/// Splits `mesh` where the linear function `f(p) = m·p` takes the value `level`: the part with
/// `f ≤ level` and the part with `f ≥ level`, each closed over the cut. Vertices and faces that
/// are not cut keep their ids; the points of the cut, the halves of cut faces and the closing
/// faces get new ids, shared by neither part, and both parts continue the id counters past
/// them (so they can be joined again without clashes).
pub fn split(mesh: &PolyMesh, m: DVec3, level: f64) -> (PolyMesh, PolyMesh) {
    let (below, above, _) = split_with(mesh, m, level, true);
    (below, above)
}

/// New points where the cut crossed an edge, by the edge's key.
type Crossings = HashMap<(u32, u32), u32>;

/// [`split`], closing the cut only with `close`; also returns the points made on edges.
fn split_with(
    mesh: &PolyMesh,
    m: DVec3,
    level: f64,
    close: bool,
) -> (PolyMesh, PolyMesh, Crossings) {
    let index = mesh.vertex_index();
    let pos = |id: u32| mesh.vertices[index[&id]].pos;
    let reach = mesh
        .vertices
        .iter()
        .map(|v| m.dot(v.pos).abs())
        .fold(level.abs(), f64::max);
    let eps = 1e-9 * (1.0 + reach);
    let sides: HashMap<u32, i8> = mesh
        .vertices
        .iter()
        .map(|v| (v.id, side(m.dot(v.pos), level, eps)))
        .collect();
    let mut next_vertex = mesh.next_vertex;
    let mut next_face = mesh.next_face;
    let mut new_points: BTreeMap<u32, DVec3> = BTreeMap::new();
    let mut crossings: Crossings = HashMap::new();
    let mut below: Vec<Face> = Vec::new();
    let mut above: Vec<Face> = Vec::new();
    let mut on: BTreeSet<u32> = sides
        .iter()
        .filter(|(_, s)| **s == 0)
        .map(|(id, _)| *id)
        .collect();
    for face in &mesh.faces {
        let s: Vec<i8> = face.verts.iter().map(|v| sides[v]).collect();
        let (lo, hi) = (s.iter().any(|x| *x < 0), s.iter().any(|x| *x > 0));
        match (lo, hi) {
            (true, false) => below.push(face.clone()),
            (false, true) => above.push(face.clone()),
            (false, false) => {
                // A face lying on the level closes the part it faces away from.
                let n = PolyMesh::polygon_area_vector(&mesh.face_points(face, &index));
                if n.dot(m) >= 0.0 {
                    below.push(face.clone());
                } else {
                    above.push(face.clone());
                }
            }
            (true, true) => {
                let k = face.verts.len();
                let mut ring = Vec::with_capacity(k + 2);
                for i in 0..k {
                    let (u, v) = (face.verts[i], face.verts[(i + 1) % k]);
                    ring.push((u, sides[&u]));
                    if sides[&u] * sides[&v] < 0 {
                        let key = edge_key(u, v);
                        let id = *crossings.entry(key).or_insert_with(|| {
                            // From the lower id, so both faces of the edge get the same point.
                            let (a, b) = key;
                            let x = sketch_core::section::level_crossing(
                                pos(a),
                                pos(b),
                                m.dot(pos(a)),
                                m.dot(pos(b)),
                                level,
                            )
                            .unwrap_or_else(|| pos(a).lerp(pos(b), 0.5));
                            let id = next_vertex;
                            next_vertex += 1;
                            new_points.insert(id, x);
                            id
                        });
                        on.insert(id);
                        ring.push((id, 0));
                    }
                }
                for (part, keep) in [(&mut below, -1i8), (&mut above, 1i8)] {
                    let verts: Vec<u32> = ring
                        .iter()
                        .filter(|(_, s)| *s == 0 || *s == keep)
                        .map(|(v, _)| *v)
                        .collect();
                    if verts.len() >= 3 {
                        part.push(Face {
                            id: next_face,
                            verts,
                        });
                        next_face += 1;
                    }
                }
            }
        }
    }
    let point = |id: u32| new_points.get(&id).copied().unwrap_or_else(|| pos(id));
    let mut parts = [below, above];
    // The closing faces: below the level they face along +m, above it along −m.
    for (part, normal) in parts.iter_mut().zip([m, -m]) {
        if !close {
            break;
        }
        let caps = closing_faces(part, &on, normal, &point);
        for verts in caps {
            part.push(Face {
                id: next_face,
                verts,
            });
            next_face += 1;
        }
    }
    let [below, above] = parts;
    let build = |faces: Vec<Face>| with_used_vertices(faces, &point, next_vertex, next_face);
    (build(below), build(above), crossings)
}

/// A mesh of `faces` with the vertices they use, placed by `point`.
fn with_used_vertices(
    faces: Vec<Face>,
    point: &impl Fn(u32) -> DVec3,
    next_vertex: u32,
    next_face: u32,
) -> PolyMesh {
    let used: BTreeSet<u32> = faces.iter().flat_map(|f| f.verts.iter().copied()).collect();
    PolyMesh {
        vertices: used
            .into_iter()
            .map(|id| Vertex { id, pos: point(id) })
            .collect(),
        faces,
        next_vertex,
        next_face,
    }
}

/// Faces that close the open boundary a part has on the level: the boundary's half-edges that
/// lie on the level, reversed and chained into loops (ROADMAP `[MATH-15.4]`).
fn closing_faces(
    faces: &[Face],
    on: &BTreeSet<u32>,
    normal: DVec3,
    point: &impl Fn(u32) -> DVec3,
) -> Vec<Vec<u32>> {
    let mut half: BTreeSet<(u32, u32)> = BTreeSet::new();
    for f in faces {
        let k = f.verts.len();
        for i in 0..k {
            half.insert((f.verts[i], f.verts[(i + 1) % k]));
        }
    }
    // Reversed open half-edges on the level, from each start point.
    let mut next: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for &(u, v) in &half {
        if !half.contains(&(v, u)) && on.contains(&u) && on.contains(&v) {
            next.entry(v).or_default().push(u);
        }
    }
    let mut loops: Vec<Vec<u32>> = Vec::new();
    while let Some((&start, _)) = next.iter().find(|(_, ends)| !ends.is_empty()) {
        let mut chain = vec![start];
        let mut cur = start;
        while let Some(to) = next.get_mut(&cur).and_then(|ends| ends.pop()) {
            if to == start {
                break;
            }
            if chain.contains(&to) {
                // A loop that touches itself: cut it off here.
                let at = chain.iter().position(|x| *x == to).unwrap_or(0);
                let inner: Vec<u32> = chain.split_off(at + 1);
                let mut closed = vec![to];
                closed.extend(inner);
                if closed.len() >= 3 {
                    loops.push(closed);
                }
                cur = to;
                continue;
            }
            chain.push(to);
            cur = to;
        }
        if chain.len() >= 3 {
            loops.push(chain);
        }
    }
    if loops.is_empty() {
        return Vec::new();
    }
    // 2D coordinates on the level, seen from outside the part (along `normal`).
    let n = normal.normalize_or_zero();
    let u = n.any_orthonormal_vector();
    let w = n.cross(u);
    let flat: Vec<Vec<DVec2>> = loops
        .iter()
        .map(|l| {
            l.iter()
                .map(|id| {
                    let p = point(*id);
                    DVec2::new(p.dot(u), p.dot(w))
                })
                .collect()
        })
        .collect();
    sketch_core::section::cap_faces(&flat)
        .into_iter()
        .map(|f| {
            f.into_iter()
                .map(|(l, i)| loops[l][i])
                .collect::<Vec<u32>>()
        })
        .filter(|f| f.iter().collect::<BTreeSet<_>>().len() == f.len())
        .collect()
}

/// Cuts the slab `lo ≤ m·p ≤ hi` out of `mesh`: what lies outside it (both sides, one mesh)
/// and the slice, both closed over the cuts. Either may have no faces.
pub fn cut_slab(mesh: &PolyMesh, m: DVec3, lo: f64, hi: f64) -> (PolyMesh, PolyMesh) {
    let (under, rest) = split(mesh, m, lo);
    let (slice, over) = split(&rest, m, hi);
    let mut outside = under;
    let known: BTreeSet<u32> = outside.vertices.iter().map(|v| v.id).collect();
    outside
        .vertices
        .extend(over.vertices.into_iter().filter(|v| !known.contains(&v.id)));
    outside.faces.extend(over.faces);
    outside.next_vertex = over.next_vertex.max(outside.next_vertex);
    outside.next_face = over.next_face.max(outside.next_face);
    let mut slice = slice;
    slice.next_vertex = outside.next_vertex;
    slice.next_face = outside.next_face;
    (outside, slice)
}

/// Cuts the parts of the faces `chosen` that lie in the slab `lo ≤ m·p ≤ hi` out of `mesh`,
/// without closing anything: the rest (the other faces and what of the chosen faces lies
/// outside the slab) and the slice. Where a chosen face is cut on an edge it shares with
/// another face, the point is put into that face too, so the rest has no cracks; it has an
/// opening where the slice was. Either may have no faces.
pub fn cut_faces(
    mesh: &PolyMesh,
    chosen: &BTreeSet<u32>,
    m: DVec3,
    lo: f64,
    hi: f64,
) -> (PolyMesh, PolyMesh) {
    let index = mesh.vertex_index();
    let (picked, mut kept): (Vec<Face>, Vec<Face>) = mesh
        .faces
        .iter()
        .cloned()
        .partition(|f| chosen.contains(&f.id));
    let point = |id: u32| mesh.vertices[index[&id]].pos;
    let part = with_used_vertices(picked, &point, mesh.next_vertex, mesh.next_face);
    let (under, rest, first) = split_with(&part, m, lo, false);
    let (slice, over, second) = split_with(&rest, m, hi, false);
    for crossings in [&first, &second] {
        for face in &mut kept {
            insert_crossings(face, crossings);
        }
    }
    let mut points: HashMap<u32, DVec3> = mesh.vertices.iter().map(|v| (v.id, v.pos)).collect();
    for v in under.vertices.iter().chain(&over.vertices) {
        points.insert(v.id, v.pos);
    }
    kept.extend(under.faces);
    kept.extend(over.faces);
    let (next_vertex, next_face) = (over.next_vertex, over.next_face);
    let outside = with_used_vertices(kept, &|id| points[&id], next_vertex, next_face);
    let mut slice = slice;
    slice.next_vertex = next_vertex;
    slice.next_face = next_face;
    (outside, slice)
}

/// Puts the points made on edges of `face` into its ring, between the edge's ends.
fn insert_crossings(face: &mut Face, crossings: &Crossings) {
    let k = face.verts.len();
    let mut ring = Vec::with_capacity(k);
    for i in 0..k {
        let (u, v) = (face.verts[i], face.verts[(i + 1) % k]);
        ring.push(u);
        if let Some(x) = crossings.get(&edge_key(u, v)) {
            ring.push(*x);
        }
    }
    face.verts = ring;
}

#[cfg(test)]
mod checks;
