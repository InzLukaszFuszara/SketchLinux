// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pick methods (ROADMAP §3.4): everything, topological picks on polygon meshes, similarity and
//! screen-space regions (rubber band, lasso, touch, paint).

use std::collections::{BTreeSet, HashMap, VecDeque};

use glam::{DAffine3, DVec3};
use serde::{Deserialize, Serialize};
use sketch_core::Camera;

use crate::model::{DocumentState, ElementRef, Id, Kind, ObjectKind};
use crate::polymesh::{EdgeKey, PolyMesh, edge_key};
use crate::selection::{Filter, Similarity};

/// Bodies whose elements can be addressed: at the top level or in groups, not inside a
/// component definition (those are edited through the definition).
pub fn addressable_bodies(st: &DocumentState) -> Vec<Id> {
    st.objects
        .iter()
        .filter(|(id, o)| {
            matches!(o.kind, ObjectKind::Body(_))
                && !st
                    .ancestors(**id)
                    .iter()
                    .any(|p| st.definitions.contains_key(p))
        })
        .map(|(id, _)| *id)
        .collect()
}

fn mesh_elements(body: Id, m: &PolyMesh, kind: Kind) -> Vec<ElementRef> {
    match kind {
        Kind::Vertex => m
            .vertices
            .iter()
            .map(|v| ElementRef::Vertex { body, v: v.id })
            .collect(),
        Kind::Edge => m
            .edges()
            .into_iter()
            .map(|(a, b)| ElementRef::Edge { body, a, b })
            .collect(),
        Kind::Face => m
            .faces
            .iter()
            .map(|f| ElementRef::Face { body, f: f.id })
            .collect(),
        _ => Vec::new(),
    }
}

/// The kinds a pick that covers many elements (All, a box) takes: those the filter allows;
/// with an empty filter the kinds already selected, or the top-level objects when nothing is
/// selected.
pub fn wide_kinds(
    st: &DocumentState,
    filter: &Filter,
    current: &BTreeSet<ElementRef>,
) -> BTreeSet<Kind> {
    if !filter.0.is_empty() {
        filter.0.clone()
    } else if !current.is_empty() {
        current.iter().filter_map(|e| st.kind_of(e)).collect()
    } else {
        [Kind::Body, Kind::Group, Kind::Instance]
            .into_iter()
            .collect()
    }
}

/// Everything the filter allows, of the kinds of [`wide_kinds`].
pub fn all(
    st: &DocumentState,
    filter: &Filter,
    current: &BTreeSet<ElementRef>,
) -> BTreeSet<ElementRef> {
    let kinds = wide_kinds(st, filter, current);
    let mut out = BTreeSet::new();
    for kind in kinds {
        match kind {
            Kind::Vertex | Kind::Edge | Kind::Face => {
                for b in addressable_bodies(st) {
                    if let Some(m) = st.mesh(b) {
                        out.extend(mesh_elements(b, m, kind));
                    }
                }
            }
            Kind::Body | Kind::Group | Kind::Instance => {
                for id in st.children(None) {
                    if st.kind_of(&ElementRef::Object(id)) == Some(kind) {
                        out.insert(ElementRef::Object(id));
                    }
                }
            }
            Kind::Plane => out.extend(st.planes.keys().map(|id| ElementRef::Plane(*id))),
            Kind::Tag => out.extend(st.tags.keys().map(|id| ElementRef::Tag(*id))),
            Kind::SelectionSet => out.extend(st.sets.keys().map(|id| ElementRef::Set(*id))),
            Kind::Feature => {}
        }
    }
    out
}

/// Vertex ids of a mesh element.
fn element_vertices(m: &PolyMesh, e: &ElementRef) -> Vec<u32> {
    match *e {
        ElementRef::Vertex { v, .. } => vec![v],
        ElementRef::Edge { a, b, .. } => vec![a, b],
        ElementRef::Face { f, .. } => m.face(f).map(|f| f.verts.clone()).unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// Elements of the same kind as `e` whose vertices all lie in `verts`.
fn elements_within(body: Id, m: &PolyMesh, kind: Kind, verts: &BTreeSet<u32>) -> Vec<ElementRef> {
    mesh_elements(body, m, kind)
        .into_iter()
        .filter(|x| element_vertices(m, x).iter().all(|v| verts.contains(v)))
        .collect()
}

/// Elements connected to the selection through shared vertices (one shell).
pub fn connected(st: &DocumentState, current: &BTreeSet<ElementRef>) -> BTreeSet<ElementRef> {
    let mut out = BTreeSet::new();
    for e in current {
        let (Some(body), Some(kind)) = (e.body(), st.kind_of(e)) else {
            out.insert(*e);
            continue;
        };
        let Some(m) = st.mesh(body) else { continue };
        let nb = m.vertex_neighbours();
        let mut seen: BTreeSet<u32> = BTreeSet::new();
        let mut queue: VecDeque<u32> = element_vertices(m, e).into();
        while let Some(v) = queue.pop_front() {
            if seen.insert(v) {
                queue.extend(nb.get(&v).into_iter().flatten().copied());
            }
        }
        out.extend(elements_within(body, m, kind, &seen));
    }
    out
}

/// One ring of neighbours more: vertices along edges, edges sharing a vertex, faces sharing an
/// edge.
pub fn grow(st: &DocumentState, current: &BTreeSet<ElementRef>) -> BTreeSet<ElementRef> {
    let mut out = current.clone();
    for e in current {
        let Some(body) = e.body() else { continue };
        let Some(m) = st.mesh(body) else { continue };
        out.extend(neighbours(body, m, e));
    }
    out
}

/// One ring less: elements with an unselected neighbour are dropped.
pub fn shrink(st: &DocumentState, current: &BTreeSet<ElementRef>) -> BTreeSet<ElementRef> {
    current
        .iter()
        .filter(|e| {
            let Some(body) = e.body() else { return true };
            let Some(m) = st.mesh(body) else { return false };
            neighbours(body, m, e).iter().all(|n| current.contains(n))
        })
        .copied()
        .collect()
}

fn neighbours(body: Id, m: &PolyMesh, e: &ElementRef) -> Vec<ElementRef> {
    match *e {
        ElementRef::Vertex { v, .. } => m
            .vertex_neighbours()
            .get(&v)
            .into_iter()
            .flatten()
            .map(|n| ElementRef::Vertex { body, v: *n })
            .collect(),
        ElementRef::Edge { a, b, .. } => m
            .edges()
            .into_iter()
            .filter(|(x, y)| (*x, *y) != (a, b) && [x, y].iter().any(|v| **v == a || **v == b))
            .map(|(x, y)| ElementRef::Edge { body, a: x, b: y })
            .collect(),
        ElementRef::Face { f, .. } => {
            let Some(face) = m.face(f) else {
                return Vec::new();
            };
            let ef = m.edge_faces();
            let n = face.verts.len();
            (0..n)
                .flat_map(|k| {
                    ef.get(&edge_key(face.verts[k], face.verts[(k + 1) % n]))
                        .cloned()
                        .unwrap_or_default()
                })
                .filter(|g| *g != f)
                .map(|g| ElementRef::Face { body, f: g })
                .collect()
        }
        _ => Vec::new(),
    }
}

/// The edge loop through an edge: at every vertex of valence 4 the loop continues along the
/// edge that shares no face with the incoming one.
pub fn edge_loop(st: &DocumentState, edge: &ElementRef) -> Option<BTreeSet<ElementRef>> {
    let body = edge.body()?;
    let (a, b) = edge.edge_key()?;
    let m = st.mesh(body)?;
    if !m.edges().contains(&(a, b)) {
        return None;
    }
    let nb = m.vertex_neighbours();
    let ef = m.edge_faces();
    let mut out: BTreeSet<EdgeKey> = [(a, b)].into_iter().collect();
    for (prev0, cur0) in [(a, b), (b, a)] {
        let (mut prev, mut cur) = (prev0, cur0);
        loop {
            let around = nb.get(&cur)?;
            if around.len() != 4 {
                break;
            }
            let incoming = ef.get(&edge_key(prev, cur)).cloned().unwrap_or_default();
            let next: Vec<u32> = around
                .iter()
                .copied()
                .filter(|n| *n != prev)
                .filter(|n| {
                    let faces = ef.get(&edge_key(cur, *n)).cloned().unwrap_or_default();
                    !faces.iter().any(|f| incoming.contains(f))
                })
                .collect();
            let [n] = next[..] else { break };
            if !out.insert(edge_key(cur, n)) {
                break;
            }
            (prev, cur) = (cur, n);
        }
    }
    Some(
        out.into_iter()
            .map(|(a, b)| ElementRef::Edge { body, a, b })
            .collect(),
    )
}

/// The edge ring across an edge: through every quad the ring continues on the opposite edge.
pub fn edge_ring(st: &DocumentState, edge: &ElementRef) -> Option<BTreeSet<ElementRef>> {
    let body = edge.body()?;
    let start = edge.edge_key()?;
    let m = st.mesh(body)?;
    let ef = m.edge_faces();
    let first_faces = ef.get(&start)?.clone();
    let mut out: BTreeSet<EdgeKey> = [start].into_iter().collect();
    for f0 in first_faces {
        let (mut e, mut f) = (start, f0);
        while let Some(face) = m.face(f) {
            if face.verts.len() != 4 {
                break;
            }
            let n = face.verts.len();
            let opposite = (0..n)
                .map(|k| edge_key(face.verts[k], face.verts[(k + 1) % n]))
                .find(|(x, y)| ![e.0, e.1].contains(x) && ![e.0, e.1].contains(y));
            let Some(o) = opposite else { break };
            if !out.insert(o) {
                break;
            }
            let Some(next) = ef.get(&o).and_then(|fs| fs.iter().find(|g| **g != f)) else {
                break;
            };
            (e, f) = (o, *next);
        }
    }
    Some(
        out.into_iter()
            .map(|(a, b)| ElementRef::Edge { body, a, b })
            .collect(),
    )
}

/// Faces connected to `face` whose normals are within `degrees` of its normal.
pub fn faces_within_angle(
    st: &DocumentState,
    face: &ElementRef,
    degrees: f64,
) -> Option<BTreeSet<ElementRef>> {
    let ElementRef::Face { body, f } = *face else {
        return None;
    };
    let m = st.mesh(body)?;
    let index = m.vertex_index();
    let n0 = m.face_normal(m.face(f)?, &index);
    let limit = degrees.to_radians().cos() - 1e-12;
    let mut seen = BTreeSet::new();
    let mut queue = VecDeque::from([*face]);
    while let Some(e) = queue.pop_front() {
        if !seen.insert(e) {
            continue;
        }
        for n in neighbours(body, m, &e) {
            let ElementRef::Face { f: g, .. } = n else {
                continue;
            };
            let Some(gf) = m.face(g) else { continue };
            if !seen.contains(&n) && m.face_normal(gf, &index).dot(n0) >= limit {
                queue.push_back(n);
            }
        }
    }
    Some(seen)
}

/// World points of an object (bodies, groups, instances) for sizes and screen regions.
pub fn object_polygons(st: &DocumentState, id: Id) -> Vec<Vec<DVec3>> {
    let mut out = Vec::new();
    collect_polygons(st, id, st.world_transform(id), &mut out, 0);
    out
}

fn collect_polygons(
    st: &DocumentState,
    id: Id,
    t: DAffine3,
    out: &mut Vec<Vec<DVec3>>,
    depth: usize,
) {
    if depth > 32 {
        return;
    }
    let Some(o) = st.objects.get(&id) else { return };
    match &o.kind {
        ObjectKind::Body(m) => {
            let index = m.vertex_index();
            for f in &m.faces {
                out.push(
                    m.face_points(f, &index)
                        .into_iter()
                        .map(|p| t.transform_point3(p))
                        .collect(),
                );
            }
        }
        ObjectKind::Group => {
            for c in st.children(Some(id)) {
                let ct = t * st.objects[&c].transform;
                collect_polygons(st, c, ct, out, depth + 1);
            }
        }
        ObjectKind::Instance { definition } => {
            for c in st.children(Some(*definition)) {
                let ct = t * st.objects[&c].transform;
                collect_polygons(st, c, ct, out, depth + 1);
            }
        }
    }
}

/// Size used by *similar by size*: face area, edge length, or the diagonal of an object's
/// bounding box (mm, mm²).
pub fn size_of(st: &DocumentState, e: &ElementRef) -> Option<f64> {
    match *e {
        ElementRef::Face { body, f } => {
            let m = st.mesh(body)?;
            let s = st.world_transform(body).matrix3;
            let idx = m.vertex_index();
            let pts: Vec<DVec3> = m
                .face_points(m.face(f)?, &idx)
                .iter()
                .map(|p| s * *p)
                .collect();
            Some(PolyMesh::polygon_area_vector(&pts).length() / 2.0)
        }
        ElementRef::Edge { body, a, b } => {
            let m = st.mesh(body)?;
            let s = st.world_transform(body).matrix3;
            Some((s * (m.position(a)? - m.position(b)?)).length())
        }
        ElementRef::Object(id) => {
            let pts: Vec<DVec3> = object_polygons(st, id).into_iter().flatten().collect();
            let lo = pts.iter().copied().reduce(DVec3::min)?;
            let hi = pts.iter().copied().reduce(DVec3::max)?;
            Some((hi - lo).length())
        }
        _ => None,
    }
}

/// Elements similar to `seed`.
pub fn similar(
    st: &DocumentState,
    seed: &ElementRef,
    by: Similarity,
    tolerance: f64,
    filter: &Filter,
) -> Option<BTreeSet<ElementRef>> {
    let kind = st.kind_of(seed)?;
    if !st.exists(seed) {
        return None;
    }
    let candidates = all(st, &Filter::of([kind]), &BTreeSet::new());
    let owner = |e: &ElementRef| match e {
        ElementRef::Object(id) => Some(*id),
        other => other.body(),
    };
    let result: BTreeSet<ElementRef> = match by {
        Similarity::Kind | Similarity::Material => candidates,
        Similarity::Tag => {
            let tags = owner(seed)
                .map(|o| st.effective_tags(o))
                .unwrap_or_default();
            candidates
                .into_iter()
                .filter(|e| owner(e).map(|o| st.effective_tags(o)).unwrap_or_default() == tags)
                .collect()
        }
        Similarity::Definition => {
            let ElementRef::Object(id) = seed else {
                return None;
            };
            let ObjectKind::Instance { definition } = st.objects.get(id)?.kind else {
                return None;
            };
            st.instances_of(definition)
                .into_iter()
                .map(ElementRef::Object)
                .collect()
        }
        Similarity::Size => {
            let s0 = size_of(st, seed)?;
            let tol = tolerance.abs().max(1e-9) * s0.abs().max(1e-12);
            candidates
                .into_iter()
                .filter(|e| size_of(st, e).is_some_and(|s| (s - s0).abs() <= tol))
                .collect()
        }
    };
    let _ = filter;
    Some(result)
}

// --------------------------------------------------------------------------------------------
// Screen-space regions — [MATH-4.3]

/// A region drawn on the screen (pixels).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Region {
    /// Rubber band from `(x0, y0)` to `(x1, y1)`; left→right is a window, right→left crossing.
    Rect {
        /// Press point.
        from: [f64; 2],
        /// Release point.
        to: [f64; 2],
    },
    /// A closed lasso polygon.
    Lasso {
        /// Points of the polygon.
        points: Vec<[f64; 2]>,
        /// Crossing instead of window.
        crossing: bool,
    },
    /// A line dragged across elements: everything it touches.
    Touch {
        /// Points of the polyline.
        points: Vec<[f64; 2]>,
    },
    /// A brush of a radius along a path.
    Paint {
        /// Points of the path.
        points: Vec<[f64; 2]>,
        /// Brush radius (pixels).
        radius: f64,
    },
}

impl Region {
    /// Name recorded in the selection history.
    pub fn how(&self) -> &'static str {
        match self {
            Region::Rect { from, to } if to[0] >= from[0] => "window",
            Region::Rect { .. } => "crossing",
            Region::Lasso { .. } => "lasso",
            Region::Touch { .. } => "touch",
            Region::Paint { .. } => "paint",
        }
    }
}

type P2 = [f64; 2];

/// Even–odd point-in-polygon test.
pub fn point_in_polygon(p: P2, poly: &[P2]) -> bool {
    let n = poly.len();
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a[1] > p[1]) != (b[1] > p[1]) {
            let x = a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
            if p[0] < x {
                inside = !inside;
            }
        }
    }
    inside
}

fn cross(o: P2, a: P2, b: P2) -> f64 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

/// Whether two signed areas have strictly opposite signs (zero is on neither side).
///
/// `.cargo/mutants.toml` skips turning `>`/`<` into `>=`/`<=` here: a zero area means an end
/// lies on the other segment's line, which `segments_intersect` decides with `on` all the
/// same, so no input can tell those mutants apart.
fn strictly_opposite(a: f64, b: f64) -> bool {
    (a > 0.0 && b < 0.0) || (a < 0.0 && b > 0.0)
}

/// Whether two closed segments intersect.
pub fn segments_intersect(p1: P2, p2: P2, q1: P2, q2: P2) -> bool {
    let (d1, d2) = (cross(q1, q2, p1), cross(q1, q2, p2));
    let (d3, d4) = (cross(p1, p2, q1), cross(p1, p2, q2));
    if strictly_opposite(d1, d2) && strictly_opposite(d3, d4) {
        return true;
    }
    let on = |a: P2, b: P2, p: P2, d: f64| {
        d.abs() < 1e-12
            && p[0] >= a[0].min(b[0]) - 1e-12
            && p[0] <= a[0].max(b[0]) + 1e-12
            && p[1] >= a[1].min(b[1]) - 1e-12
            && p[1] <= a[1].max(b[1]) + 1e-12
    };
    on(q1, q2, p1, d1) || on(q1, q2, p2, d2) || on(p1, p2, q1, d3) || on(p1, p2, q2, d4)
}

/// Distance from a point to a segment.
pub fn point_segment_distance(p: P2, a: P2, b: P2) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    let t = if len2 == 0.0 {
        0.0
    } else {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0)
    };
    ((p[0] - a[0] - t * dx).powi(2) + (p[1] - a[1] - t * dy).powi(2)).sqrt()
}

fn segment_distance(p1: P2, p2: P2, q1: P2, q2: P2) -> f64 {
    if segments_intersect(p1, p2, q1, q2) {
        return 0.0;
    }
    point_segment_distance(p1, q1, q2)
        .min(point_segment_distance(p2, q1, q2))
        .min(point_segment_distance(q1, p1, p2))
        .min(point_segment_distance(q2, p1, p2))
}

/// The projected shape of an element: its points and, for faces, the closed outline.
struct Shape {
    points: Vec<P2>,
    closed: bool,
}

impl Shape {
    fn segments(&self) -> Vec<(P2, P2)> {
        match self.points.len() {
            0 | 1 => Vec::new(),
            2 => vec![(self.points[0], self.points[1])],
            _ if self.closed => ring(&self.points).collect(),
            _ => self.points.windows(2).map(|w| (w[0], w[1])).collect(),
        }
    }
}

/// The sides of a closed polygon, the last one back to the first point.
fn ring(points: &[P2]) -> impl Iterator<Item = (P2, P2)> + '_ {
    let n = points.len();
    (0..n).map(move |k| (points[k], points[(k + 1) % n]))
}

/// Window: every point inside. Crossing: a point inside, an outline crossing the region's
/// boundary, or the region inside a face — `[MATH-4.3]`.
fn region_hits(shapes: &[Shape], region: &Region) -> bool {
    match region {
        Region::Rect { from, to } => {
            let poly = [
                [from[0], from[1]],
                [to[0], from[1]],
                [to[0], to[1]],
                [from[0], to[1]],
            ];
            if to[0] >= from[0] {
                window(shapes, &poly)
            } else {
                crossing(shapes, &poly)
            }
        }
        Region::Lasso {
            points,
            crossing: c,
        } => {
            if *c {
                crossing(shapes, points)
            } else {
                window(shapes, points)
            }
        }
        Region::Touch { points } => near_path(shapes, points, 4.0),
        Region::Paint { points, radius } => near_path(shapes, points, *radius),
    }
}

fn window(shapes: &[Shape], poly: &[P2]) -> bool {
    poly.len() >= 3
        && shapes
            .iter()
            .all(|s| s.points.iter().all(|p| point_in_polygon(*p, poly)))
}

fn crossing(shapes: &[Shape], poly: &[P2]) -> bool {
    if poly.len() < 3 {
        return false;
    }
    shapes.iter().any(|s| {
        s.points.iter().any(|p| point_in_polygon(*p, poly))
            || s.segments()
                .iter()
                .any(|(a, b)| ring(poly).any(|(c, d)| segments_intersect(*a, *b, c, d)))
            || (s.closed && point_in_polygon(poly[0], &s.points))
    })
}

fn near_path(shapes: &[Shape], path: &[P2], radius: f64) -> bool {
    let path_segments: Vec<(P2, P2)> = if path.len() == 1 {
        vec![(path[0], path[0])]
    } else {
        path.windows(2).map(|w| (w[0], w[1])).collect()
    };
    shapes.iter().any(|s| {
        s.points.iter().any(|p| {
            path_segments
                .iter()
                .any(|(a, b)| point_segment_distance(*p, *a, *b) <= radius)
        }) || s.segments().iter().any(|(a, b)| {
            path_segments
                .iter()
                .any(|(c, d)| segment_distance(*a, *b, *c, *d) <= radius)
        }) || (s.closed && path.iter().any(|p| point_in_polygon(*p, &s.points)))
    })
}

/// Quick answers from bounding boxes before the exact tests of [`region_hits`]: an element
/// whose box misses the region's box (grown by the touch or paint radius) is never hit, and
/// one whose box lies inside a window rectangle always is.
struct Prefilter {
    bounds: [f64; 4],
    window: Option<[f64; 4]>,
}

fn bounds_of(points: &[P2], margin: f64) -> [f64; 4] {
    let mut b = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for p in points {
        b = [
            b[0].min(p[0]),
            b[1].min(p[1]),
            b[2].max(p[0]),
            b[3].max(p[1]),
        ];
    }
    [b[0] - margin, b[1] - margin, b[2] + margin, b[3] + margin]
}

impl Prefilter {
    fn new(region: &Region) -> Self {
        match region {
            Region::Rect { from, to } => {
                let bounds = bounds_of(&[*from, *to], 0.0);
                Self {
                    bounds,
                    window: (to[0] >= from[0]).then_some(bounds),
                }
            }
            Region::Lasso { points, .. } => Self {
                bounds: bounds_of(points, 0.0),
                window: None,
            },
            Region::Touch { points } => Self {
                bounds: bounds_of(points, 4.0 + 1e-9),
                window: None,
            },
            Region::Paint { points, radius } => Self {
                bounds: bounds_of(points, radius + 1e-9),
                window: None,
            },
        }
    }

    fn decide(&self, points: &[P2]) -> Option<bool> {
        let b = bounds_of(points, 0.0);
        let r = self.bounds;
        if b[2] < r[0] || b[0] > r[2] || b[3] < r[1] || b[1] > r[3] {
            return Some(false);
        }
        if let Some(w) = self.window {
            // Strictly inside, so boundary cases go to the exact test.
            if b[0] > w[0] && b[2] < w[2] && b[1] > w[1] && b[3] < w[3] {
                return Some(true);
            }
        }
        None
    }
}

/// Whether a mesh's vertex ids are dense enough for a lookup table indexed by id (at most
/// four times as many ids as vertices, plus some slack for small meshes); otherwise a map.
fn dense_ids(m: &PolyMesh) -> bool {
    (m.next_vertex as usize) <= 4 * m.vertices.len() + 64
}

/// Elements of the allowed kinds hit by a screen region (hidden and locked objects excluded;
/// occluded elements count, as in other modellers).
pub fn region_pick(
    st: &DocumentState,
    camera: &Camera,
    viewport: [f64; 2],
    region: &Region,
    filter: &Filter,
) -> Vec<ElementRef> {
    let [w, h] = viewport;
    let (_, _, back) = camera.axes();
    let eye = camera.eye();
    let project = |p: DVec3| -> Option<P2> {
        if !camera.orthographic && (p - eye).dot(-back) <= 1e-6 {
            return None;
        }
        let (x, y) = camera.project(p, w, h);
        Some([x, y])
    };
    let project_all =
        |pts: &[DVec3]| -> Option<Vec<P2>> { pts.iter().map(|p| project(*p)).collect() };
    let mut out = Vec::new();
    let want = |k: Kind| filter.allows(k);
    let pre = Prefilter::new(region);
    // Mesh elements of addressable bodies.
    if [Kind::Vertex, Kind::Edge, Kind::Face].into_iter().any(want) {
        for body in addressable_bodies(st) {
            if !st.is_visible(body) || st.is_locked(body) {
                continue;
            }
            let Some(m) = st.mesh(body) else { continue };
            let t = st.world_transform(body);
            // Screen positions by vertex id: a table when ids are dense (the usual case),
            // a map otherwise.
            let dense = dense_ids(m);
            let mut table: Vec<Option<P2>> = Vec::new();
            let mut map: HashMap<u32, Option<P2>> = HashMap::new();
            if dense {
                table = vec![None; m.next_vertex as usize + 1];
                for v in &m.vertices {
                    if let Some(slot) = table.get_mut(v.id as usize) {
                        *slot = project(t.transform_point3(v.pos));
                    }
                }
            } else {
                map = m
                    .vertices
                    .iter()
                    .map(|v| (v.id, project(t.transform_point3(v.pos))))
                    .collect();
            }
            let screen = |id: u32| -> Option<P2> {
                if dense {
                    table.get(id as usize).copied().flatten()
                } else {
                    map.get(&id).copied().flatten()
                }
            };
            // One buffer reused for every element's outline.
            let mut buf: Vec<P2> = Vec::with_capacity(8);
            let hits = |ids: &[u32], closed: bool, buf: &mut Vec<P2>| -> bool {
                buf.clear();
                for v in ids {
                    match screen(*v) {
                        Some(p) => buf.push(p),
                        None => return false,
                    }
                }
                if let Some(quick) = pre.decide(buf) {
                    return quick;
                }
                let shape = [Shape {
                    points: std::mem::take(buf),
                    closed,
                }];
                let hit = region_hits(&shape, region);
                let [Shape { points, .. }] = shape;
                *buf = points;
                hit
            };
            if want(Kind::Vertex) {
                for v in &m.vertices {
                    if hits(&[v.id], false, &mut buf) {
                        out.push(ElementRef::Vertex { body, v: v.id });
                    }
                }
            }
            if want(Kind::Edge) {
                for (a, b) in m.edges() {
                    if hits(&[a, b], false, &mut buf) {
                        out.push(ElementRef::Edge { body, a, b });
                    }
                }
            }
            if want(Kind::Face) {
                for f in &m.faces {
                    if hits(&f.verts, true, &mut buf) {
                        out.push(ElementRef::Face { body, f: f.id });
                    }
                }
            }
        }
    }
    // Top-level objects.
    for id in st.children(None) {
        let Some(kind) = st.kind_of(&ElementRef::Object(id)) else {
            continue;
        };
        if !want(kind) || !st.is_visible(id) || st.is_locked(id) {
            continue;
        }
        let shapes: Option<Vec<Shape>> = object_polygons(st, id)
            .iter()
            .map(|poly| {
                project_all(poly).map(|points| Shape {
                    points,
                    closed: true,
                })
            })
            .collect();
        if let Some(shapes) = shapes.filter(|s| !s.is_empty())
            && region_hits(&shapes, region)
        {
            out.push(ElementRef::Object(id));
        }
    }
    out
}

/// A section slab as a pick (ROADMAP §3.4 *Section slab*): its reference plane, depth and
/// placement, recorded in the selection history.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SlabPick {
    /// A point of the slab's reference plane (mm).
    pub origin: DVec3,
    /// Orientation.
    pub pov: sketch_core::Pov,
    /// Depth (mm).
    pub depth: f64,
    /// Centred on the plane or in front of it.
    #[serde(default)]
    pub placement: sketch_core::SlabMode,
}

impl SlabPick {
    /// The document's section slab, on the active plane.
    pub fn of_section(st: &crate::model::DocumentState) -> Option<Self> {
        let slab = st.section_slab()?;
        Some(Self {
            origin: slab.frame.origin,
            pov: sketch_core::Pov::canonical_from_normal(slab.frame.n).ok()?,
            depth: slab.depth,
            placement: slab.mode,
        })
    }

    /// The geometric slab.
    pub fn slab(&self) -> Option<sketch_core::Slab> {
        sketch_core::Slab::new(self.origin, self.pov, self.depth, self.placement).ok()
    }
}

/// Elements of the allowed kinds inside a slab — `[MATH-4.2]`: in *window* mode an element
/// counts when all its vertices lie in the slab, in *crossing* mode when any does (hidden and
/// locked objects excluded).
pub fn slab_pick(
    st: &DocumentState,
    slab: &sketch_core::Slab,
    crossing: bool,
    filter: &Filter,
) -> Vec<ElementRef> {
    let want = |k: Kind| filter.allows(k);
    fn test(crossing: bool, inside: impl Iterator<Item = bool>) -> bool {
        let mut any = false;
        for b in inside {
            if b && crossing {
                return true;
            }
            if !b && !crossing {
                return false;
            }
            any = true;
        }
        any && !crossing
    }
    let mut out = Vec::new();
    if [Kind::Vertex, Kind::Edge, Kind::Face].into_iter().any(want) {
        for body in addressable_bodies(st) {
            if !st.is_visible(body) || st.is_locked(body) {
                continue;
            }
            let Some(m) = st.mesh(body) else { continue };
            let t = st.world_transform(body);
            // Inside flags by vertex id (dense ids: a table; otherwise a map).
            let dense = dense_ids(m);
            let mut table: Vec<Option<bool>> = Vec::new();
            let mut map: HashMap<u32, bool> = HashMap::new();
            if dense {
                table = vec![None; m.next_vertex as usize + 1];
                for v in &m.vertices {
                    if let Some(slot) = table.get_mut(v.id as usize) {
                        *slot = Some(slab.contains(t.transform_point3(v.pos)));
                    }
                }
            } else {
                map = m
                    .vertices
                    .iter()
                    .map(|v| (v.id, slab.contains(t.transform_point3(v.pos))))
                    .collect();
            }
            let inside = |id: u32| -> bool {
                if dense {
                    table.get(id as usize).copied().flatten().unwrap_or(false)
                } else {
                    map.get(&id).copied().unwrap_or(false)
                }
            };
            if want(Kind::Vertex) {
                for v in &m.vertices {
                    if inside(v.id) {
                        out.push(ElementRef::Vertex { body, v: v.id });
                    }
                }
            }
            if want(Kind::Edge) {
                for (a, b) in m.edges() {
                    if test(crossing, [a, b].into_iter().map(inside)) {
                        out.push(ElementRef::Edge { body, a, b });
                    }
                }
            }
            if want(Kind::Face) {
                for f in &m.faces {
                    if test(crossing, f.verts.iter().map(|v| inside(*v))) {
                        out.push(ElementRef::Face { body, f: f.id });
                    }
                }
            }
        }
    }
    for id in st.children(None) {
        let Some(kind) = st.kind_of(&ElementRef::Object(id)) else {
            continue;
        };
        if !want(kind) || !st.is_visible(id) || st.is_locked(id) {
            continue;
        }
        let polys = object_polygons(st, id);
        if test(crossing, polys.iter().flatten().map(|p| slab.contains(*p))) {
            out.push(ElementRef::Object(id));
        }
    }
    out
}

#[cfg(test)]
mod checks;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::Operation;
    use std::sync::Arc;

    fn torus() -> (DocumentState, Id) {
        let mut st = DocumentState::default();
        let id = Id(200);
        Operation::AddBody {
            id,
            name: "Torus".into(),
            mesh: Arc::new(PolyMesh::from_trimesh(&sketch_core::TriMesh::torus(
                40.0, 14.0, 64, 28,
            ))),
            parent: None,
        }
        .apply(&mut st)
        .unwrap();
        (st, id)
    }

    #[test]
    fn loops_and_rings_go_round_the_torus() {
        let (st, b) = torus();
        let m = st.mesh(b).unwrap();
        let (a, c) = *m.edges().iter().next().unwrap();
        let e = ElementRef::Edge { body: b, a, b: c };
        let l = edge_loop(&st, &e).unwrap();
        let r = edge_ring(&st, &e).unwrap();
        // Rings and sides: one loop has 64 or 28 edges, the ring the other number.
        let mut sizes = [l.len(), r.len()];
        sizes.sort_unstable();
        assert!(
            sizes == [28, 64] || sizes == [64, 64] || sizes == [28, 28],
            "{sizes:?}"
        );
        assert_eq!(l.len() + r.len(), 64 + 28);
    }

    #[test]
    fn grow_then_shrink_returns_an_interior_face() {
        let (st, b) = torus();
        let f: BTreeSet<_> = [ElementRef::Face { body: b, f: 100 }].into_iter().collect();
        let g = grow(&st, &f);
        assert_eq!(g.len(), 5);
        assert_eq!(shrink(&st, &g), f);
    }

    #[test]
    fn crossing_but_not_window() {
        let square = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        let inside = Shape {
            points: vec![[2.0, 2.0], [8.0, 2.0], [5.0, 8.0]],
            closed: true,
        };
        let across = Shape {
            points: vec![[5.0, 5.0], [20.0, 5.0], [20.0, 9.0]],
            closed: true,
        };
        let around = Shape {
            points: vec![[-5.0, -5.0], [20.0, -5.0], [5.0, 30.0]],
            closed: true,
        };
        assert!(window(std::slice::from_ref(&inside), &square));
        assert!(!window(std::slice::from_ref(&across), &square));
        assert!(crossing(std::slice::from_ref(&across), &square));
        assert!(crossing(std::slice::from_ref(&around), &square));
        assert!(!window(std::slice::from_ref(&around), &square));
    }

    #[test]
    fn slab_picks_window_and_crossing() {
        let (st, b) = torus();
        // The torus lies on z ≥ 0 with its mid-plane at z = 14.
        let mid = DVec3::new(0.0, 0.0, 14.0);
        let slab = sketch_core::Slab::new(
            mid,
            sketch_core::Pov::FLOOR_PLAN,
            8.0,
            sketch_core::SlabMode::Centred,
        )
        .unwrap();
        let t = st.world_transform(b);
        let m = st.mesh(b).unwrap();
        let vertices = slab_pick(&st, &slab, false, &Filter::of([Kind::Vertex]));
        assert!(!vertices.is_empty());
        for e in &vertices {
            let ElementRef::Vertex { v, .. } = *e else {
                panic!("not a vertex: {e:?}")
            };
            let p = t.transform_point3(m.position(v).unwrap());
            assert!((p.z - 14.0).abs() <= 4.0 + 1e-9);
        }
        let faces = Filter::of([Kind::Face]);
        let window = slab_pick(&st, &slab, false, &faces);
        let crossing = slab_pick(&st, &slab, true, &faces);
        assert!(crossing.len() > window.len());
        assert!(window.iter().all(|f| crossing.contains(f)));
        // In front: only the upper half of the band.
        let front = sketch_core::Slab::new(
            mid,
            sketch_core::Pov::FLOOR_PLAN,
            4.0,
            sketch_core::SlabMode::InFront,
        )
        .unwrap();
        let up = slab_pick(&st, &front, false, &Filter::of([Kind::Vertex]));
        assert!(up.len() < vertices.len());
    }
}
