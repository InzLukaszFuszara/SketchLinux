// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: LGPL-3.0-or-later

//! Section outlines and clip distances for section display modes (ROADMAP §3.15).

use std::collections::HashMap;

use glam::{DVec2, DVec3};

use crate::mesh::TriMesh;
use crate::slab::{Slab, SlabMode};

/// Clip distances of a point for the slab's two planes; negative means clipped — `[MATH-15.2]`.
///
/// Centred: `(D/2 − δ, δ + D/2)`; in front: `(D − δ, δ)`.
pub fn clip_distances(slab: &Slab, x: DVec3) -> (f64, f64) {
    let d = slab.signed_distance(x);
    match slab.mode {
        SlabMode::Centred => (slab.depth / 2.0 - d, d + slab.depth / 2.0),
        SlabMode::InFront => (slab.depth - d, d),
    }
}

/// The most section planes one series may add (a thin slab through a large model would
/// otherwise add millions).
pub const MAX_SERIES: usize = 1000;

/// Offsets along the normal of the planes of a series through a model that spans `lo ..= hi`
/// along it, `depth` apart and in step with the plane at offset 0 — `[MATH-15.3]`: every
/// section plane holds the slab `k·D − D/2 … k·D + D/2` centred on it, and the series is
/// `t_k = k·D` for every whole `k` whose slab overlaps the span, `⌊lo/D − ½⌋ + 1 ≤ k ≤
/// ⌈hi/D + ½⌉ − 1`, so the slabs cover the whole model; a flat model on the border of two
/// slabs gets the one above (a relative tolerance of 1e-9 drops slabs that only touch the
/// ends). `None` when `depth` is not a positive finite length, the span is not finite or the
/// series would hold more than [`MAX_SERIES`] planes.
pub fn series_offsets(lo: f64, hi: f64, depth: f64) -> Option<Vec<f64>> {
    if !(depth > 0.0 && depth.is_finite() && lo.is_finite() && hi.is_finite()) || lo > hi {
        return None;
    }
    let eps = 1e-9;
    let first = (lo / depth - 0.5 + eps).floor() + 1.0;
    let last = ((hi / depth + 0.5 - eps).ceil() - 1.0).max(first);
    if last - first + 1.0 > MAX_SERIES as f64 {
        return None;
    }
    Some(
        (first as i64..=last as i64)
            .map(|k| k as f64 * depth)
            .collect(),
    )
}

/// Where the edge from `a` to `b` crosses the level `level` of a linear function that is `fa` at
/// `a` and `fb` at `b` — `[MATH-15.4]`: `t = (ℓ − f_a) / (f_b − f_a)`, `x = a + t·(b − a)`.
/// `None` unless the ends lie strictly on either side of the level.
pub fn level_crossing(a: DVec3, b: DVec3, fa: f64, fb: f64, level: f64) -> Option<DVec3> {
    if !((fa < level && level < fb) || (fb < level && level < fa)) {
        return None;
    }
    let t = (level - fa) / (fb - fa);
    Some(a + (b - a) * t)
}

/// Twice the signed area of a 2D polygon (positive when counter-clockwise).
fn signed_area2(p: &[DVec2]) -> f64 {
    (0..p.len())
        .map(|i| p[i].perp_dot(p[(i + 1) % p.len()]))
        .sum()
}

/// Whether `q` lies inside the polygon `p` (even–odd rule).
fn inside(p: &[DVec2], q: DVec2) -> bool {
    let mut odd = false;
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        if (a.y > q.y) != (b.y > q.y) && q.x < a.x + (q.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            odd = !odd;
        }
    }
    odd
}

/// Whether the segments `p–q` and `r–s` cross at a point inside both.
fn segments_cross(p: DVec2, q: DVec2, r: DVec2, s: DVec2) -> bool {
    let d1 = (q - p).perp_dot(r - p);
    let d2 = (q - p).perp_dot(s - p);
    let d3 = (s - r).perp_dot(p - r);
    let d4 = (s - r).perp_dot(q - r);
    d1 * d2 < 0.0 && d3 * d4 < 0.0
}

/// The faces that close a cut — `[MATH-15.4]`. `loops` are the closed loops where a solid was
/// cut, in 2D coordinates on the cut plane seen from outside the part being closed: a loop
/// running counter-clockwise is an outline, one running clockwise a hole, which belongs to the
/// smallest outline that holds it. A convex outline without holes is one face; any other
/// region is cut into triangles by ear clipping, its holes first joined to the outline by a
/// bridge. Faces are lists of `(loop, point)` indices, counter-clockwise.
pub fn cap_faces(loops: &[Vec<DVec2>]) -> Vec<Vec<(usize, usize)>> {
    let areas: Vec<f64> = loops.iter().map(|l| signed_area2(l)).collect();
    let outlines: Vec<usize> = (0..loops.len())
        .filter(|&i| loops[i].len() >= 3 && areas[i] > 0.0)
        .collect();
    let mut holes: Vec<Vec<usize>> = vec![Vec::new(); loops.len()];
    for h in (0..loops.len()).filter(|&i| loops[i].len() >= 3 && areas[i] < 0.0) {
        let owner = outlines
            .iter()
            .copied()
            .filter(|&o| inside(&loops[o], loops[h][0]))
            .min_by(|&a, &b| areas[a].total_cmp(&areas[b]));
        if let Some(o) = owner {
            holes[o].push(h);
        }
    }
    let mut faces = Vec::new();
    for o in outlines {
        let convex = (0..loops[o].len()).all(|i| {
            let n = loops[o].len();
            let (a, b, c) = (loops[o][i], loops[o][(i + 1) % n], loops[o][(i + 2) % n]);
            (b - a).perp_dot(c - b) >= -1e-12 * (b - a).length() * (c - b).length()
        });
        if convex && holes[o].is_empty() {
            faces.push((0..loops[o].len()).map(|i| (o, i)).collect());
            continue;
        }
        let ring = bridge(loops, o, &holes[o]);
        faces.extend(merge_convex(
            loops,
            flip_to_delaunay(loops, ear_clip(loops, &ring)),
        ));
    }
    faces
}

/// Flips inner diagonals of a triangulation until every one is locally Delaunay (Lawson): the
/// outline and the holes stay, and slivers turn into well-shaped triangles — across a ring, a
/// strip from the outline to the hole.
fn flip_to_delaunay(
    loops: &[Vec<DVec2>],
    mut tris: Vec<Vec<(usize, usize)>>,
) -> Vec<Vec<(usize, usize)>> {
    type P = (usize, usize);
    let at = |r: P| loops[r.0][r.1];
    // Whether d lies strictly inside the circle through the counter-clockwise a, b, c.
    let in_circle = |a: DVec2, b: DVec2, c: DVec2, d: DVec2| {
        let (a, b, c) = (a - d, b - d, c - d);
        let det = (a.length_squared()) * b.perp_dot(c) - (b.length_squared()) * a.perp_dot(c)
            + (c.length_squared()) * a.perp_dot(b);
        let scale = a
            .length_squared()
            .max(b.length_squared())
            .max(c.length_squared());
        det > 1e-12 * scale * scale
    };
    let mut owner: HashMap<(P, P), usize> = HashMap::new();
    for (k, t) in tris.iter().enumerate() {
        for i in 0..3 {
            owner.insert((t[i], t[(i + 1) % 3]), k);
        }
    }
    let budget = 50 * tris.len() + 100;
    let mut flips = 0;
    let mut changed = true;
    while changed && flips <= budget {
        changed = false;
        for k in 0..tris.len() {
            let mut i = 0;
            while i < 3 && flips <= budget {
                let t = tris[k].clone();
                let (p, q, r) = (t[i], t[(i + 1) % 3], t[(i + 2) % 3]);
                i += 1;
                let Some(&j) = owner.get(&(q, p)) else {
                    continue;
                };
                let Some(e) = (0..3).find(|&e| tris[j][e] == q && tris[j][(e + 1) % 3] == p) else {
                    continue;
                };
                let s = tris[j][(e + 2) % 3];
                if j == k || s == r || [p, q].contains(&s) || [p, q].contains(&r) {
                    continue;
                }
                let (pp, pq, pr, ps) = (at(p), at(q), at(r), at(s));
                // Only a convex quad p, s, q, r can swap its diagonal.
                let convex = (ps - pp).perp_dot(pq - ps) > 0.0
                    && (pq - ps).perp_dot(pr - pq) > 0.0
                    && (pr - pq).perp_dot(pp - pr) > 0.0
                    && (pp - pr).perp_dot(ps - pp) > 0.0;
                if !(convex && in_circle(pp, pq, pr, ps)) {
                    continue;
                }
                for (t, owner_of) in [(&tris[k], k), (&tris[j], j)] {
                    for x in 0..3 {
                        if owner.get(&(t[x], t[(x + 1) % 3])) == Some(&owner_of) {
                            owner.remove(&(t[x], t[(x + 1) % 3]));
                        }
                    }
                }
                tris[k] = vec![r, p, s];
                tris[j] = vec![s, q, r];
                for idx in [k, j] {
                    let t = tris[idx].clone();
                    for x in 0..3 {
                        owner.insert((t[x], t[(x + 1) % 3]), idx);
                    }
                }
                flips += 1;
                changed = true;
                i = 0;
            }
        }
    }
    tris
}

/// Joins neighbouring faces across their shared edge while the union stays convex (Hertel and
/// Mehlhorn): ear clipping leaves many thin triangles, and fewer, convex faces draw cleaner.
fn merge_convex(loops: &[Vec<DVec2>], faces: Vec<Vec<(usize, usize)>>) -> Vec<Vec<(usize, usize)>> {
    type P = (usize, usize);
    let at = |r: P| loops[r.0][r.1];
    let convex = |f: &[P]| {
        let n = f.len();
        (0..n).all(|i| {
            let (a, b, c) = (at(f[i]), at(f[(i + 1) % n]), at(f[(i + 2) % n]));
            (b - a).perp_dot(c - b) >= -1e-12 * (b - a).length() * (c - b).length()
        }) && f.iter().collect::<std::collections::BTreeSet<_>>().len() == n
    };
    let mut faces: Vec<Option<Vec<P>>> = faces.into_iter().map(Some).collect();
    loop {
        let mut owner: HashMap<(P, P), usize> = HashMap::new();
        for (k, f) in faces.iter().enumerate() {
            if let Some(f) = f {
                for i in 0..f.len() {
                    owner.insert((f[i], f[(i + 1) % f.len()]), k);
                }
            }
        }
        let mut merged = false;
        'faces: for k in 0..faces.len() {
            let Some(a) = faces[k].clone() else { continue };
            for i in 0..a.len() {
                let (p, q) = (a[i], a[(i + 1) % a.len()]);
                let Some(&j) = owner.get(&(q, p)) else {
                    continue;
                };
                if j == k {
                    continue;
                }
                let Some(b) = faces[j].clone() else { continue };
                // a runs … p, q …; b runs … q, p …: join them across p–q.
                let ia = (i + 1) % a.len();
                let ib = b.iter().position(|x| *x == p).unwrap_or(0);
                let mut joined: Vec<P> = (0..a.len()).map(|t| a[(ia + t) % a.len()]).collect();
                joined.extend((1..b.len() - 1).map(|t| b[(ib + t) % b.len()]));
                if convex(&joined) {
                    faces[k] = Some(joined);
                    faces[j] = None;
                    merged = true;
                    break 'faces;
                }
            }
        }
        if !merged {
            break;
        }
    }
    faces.into_iter().flatten().collect()
}

/// The outline `o` with its holes joined in by bridges: one ring of `(loop, point)` indices
/// that visits each bridge end twice.
fn bridge(loops: &[Vec<DVec2>], o: usize, holes: &[usize]) -> Vec<(usize, usize)> {
    let at = |r: (usize, usize)| loops[r.0][r.1];
    let mut ring: Vec<(usize, usize)> = (0..loops[o].len()).map(|i| (o, i)).collect();
    // The hole reaching furthest right first, as is usual: earlier bridges then never block
    // later ones.
    let mut order = holes.to_vec();
    let right = |h: usize| loops[h].iter().map(|p| p.x).fold(f64::MIN, f64::max);
    order.sort_by(|a, b| right(*b).total_cmp(&right(*a)));
    for h in order {
        let m = (0..loops[h].len())
            .max_by(|&a, &b| loops[h][a].x.total_cmp(&loops[h][b].x))
            .unwrap_or(0);
        let pm = loops[h][m];
        // Every edge the bridge must not cross: the ring so far and all holes.
        let mut edges: Vec<(DVec2, DVec2)> = (0..ring.len())
            .map(|k| (at(ring[k]), at(ring[(k + 1) % ring.len()])))
            .collect();
        for &g in holes {
            let l = &loops[g];
            edges.extend((0..l.len()).map(|k| (l[k], l[(k + 1) % l.len()])));
        }
        let visible = |k: usize| {
            let q = at(ring[k]);
            edges.iter().all(|&(a, b)| !segments_cross(pm, q, a, b))
        };
        let best = (0..ring.len()).filter(|&k| visible(k)).min_by(|&a, &b| {
            at(ring[a])
                .distance_squared(pm)
                .total_cmp(&at(ring[b]).distance_squared(pm))
        });
        let Some(k) = best else { continue };
        let n = loops[h].len();
        let mut joined = ring[..=k].to_vec();
        joined.extend((0..=n).map(|j| (h, (m + j) % n)));
        joined.extend_from_slice(&ring[k..]);
        ring = joined;
    }
    ring
}

/// Ear clipping of a counter-clockwise ring (which may visit a point twice, at a bridge).
fn ear_clip(loops: &[Vec<DVec2>], ring: &[(usize, usize)]) -> Vec<Vec<(usize, usize)>> {
    let at = |r: (usize, usize)| loops[r.0][r.1];
    let mut ring = ring.to_vec();
    let mut out = Vec::new();
    let mut guard = 0;
    while ring.len() > 3 && guard < 10 * ring.len() * ring.len() {
        guard += 1;
        let n = ring.len();
        let is_ear = |i: usize| {
            let (ia, ib, ic) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
            let (a, b, c) = (at(ia), at(ib), at(ic));
            if (b - a).perp_dot(c - b) <= 0.0 {
                return false;
            }
            ring.iter().all(|&r| {
                let p = at(r);
                if p == a || p == b || p == c {
                    return true;
                }
                // Strictly inside the triangle blocks the ear.
                !((b - a).perp_dot(p - a) > 0.0
                    && (c - b).perp_dot(p - b) > 0.0
                    && (a - c).perp_dot(p - c) > 0.0)
            })
        };
        // The ear with the widest smallest angle: no slivers, so a ring is closed by a strip
        // whose pairs of triangles then join into quads. Large rings take the first ear.
        let shape = |i: usize| {
            let (a, b, c) = (
                at(ring[(i + n - 1) % n]),
                at(ring[i]),
                at(ring[(i + 1) % n]),
            );
            let angle = |p: DVec2, q: DVec2, r: DVec2| (q - p).angle_to(r - p).abs();
            angle(a, b, c).min(angle(b, c, a)).min(angle(c, a, b))
        };
        let ear = if n <= 400 {
            (0..n)
                .filter(|&i| is_ear(i))
                .max_by(|&x, &y| shape(x).total_cmp(&shape(y)))
        } else {
            (0..n).find(|&i| is_ear(i))
        };
        // A ring with no ear left (rounding) is cut at its first point.
        let i = ear.unwrap_or(0);
        let n = ring.len();
        out.push(vec![ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]]);
        ring.remove(i);
    }
    if ring.len() == 3 {
        out.push(ring);
    }
    out
}

/// Closed or open polylines where the plane `n·x = offset` cuts the mesh — `[MATH-15.1]`.
///
/// Intersections are computed per edge (shared edges give identical points) and chained via
/// the triangles they belong to. Vertices exactly on the plane count as above it.
pub fn plane_section(mesh: &TriMesh, n: DVec3, offset: f64) -> Vec<Vec<DVec3>> {
    let dist: Vec<f64> = mesh.positions.iter().map(|p| n.dot(*p) - offset).collect();
    let above = |i: u32| dist[i as usize] >= 0.0;
    let key = |a: u32, b: u32| (a.min(b), a.max(b));
    let point = |a: u32, b: u32| {
        let (pa, pb) = (mesh.positions[a as usize], mesh.positions[b as usize]);
        let (da, db) = (dist[a as usize], dist[b as usize]);
        pa + (pb - pa) * (da / (da - db))
    };
    // Each crossing triangle contributes one segment between two cut edges.
    let mut links: HashMap<(u32, u32), Vec<(u32, u32)>> = HashMap::new();
    for t in &mesh.triangles {
        let cut: Vec<(u32, u32)> = [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]
            .into_iter()
            .filter(|(a, b)| above(*a) != above(*b))
            .map(|(a, b)| key(a, b))
            .collect();
        if let [e0, e1] = cut[..] {
            links.entry(e0).or_default().push(e1);
            links.entry(e1).or_default().push(e0);
        }
    }
    let mut keys: Vec<(u32, u32)> = links.keys().copied().collect();
    keys.sort_unstable();
    let mut visited = std::collections::HashSet::new();
    let mut loops = Vec::new();
    for startk in keys {
        if visited.contains(&startk) {
            continue;
        }
        // Walk to one end first for open chains.
        let mut begin = startk;
        let mut prev = None;
        loop {
            let next = links[&begin].iter().copied().find(|k| Some(*k) != prev);
            match next {
                Some(k) if k != startk && links[&begin].len() == 2 => {
                    prev = Some(begin);
                    begin = k;
                }
                _ => break,
            }
        }
        let mut chain = vec![begin];
        visited.insert(begin);
        let mut cur = begin;
        let mut prev = None;
        while let Some(next) = links[&cur]
            .iter()
            .copied()
            .find(|k| Some(*k) != prev && !visited.contains(k))
        {
            visited.insert(next);
            chain.push(next);
            prev = Some(cur);
            cur = next;
        }
        let closed = chain.len() > 2 && links[&cur].contains(&begin);
        let mut poly: Vec<DVec3> = chain.iter().map(|(a, b)| point(*a, *b)).collect();
        if closed {
            poly.push(poly[0]);
        }
        loops.push(poly);
    }
    loops
}

/// Length of a polyline.
pub fn polyline_length(points: &[DVec3]) -> f64 {
    points.windows(2).map(|w| (w[1] - w[0]).length()).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pov::Pov;

    #[test]
    fn a_series_keeps_step_with_the_plane_and_spans_the_model() {
        // Cylinder 0..100 mm, plane at 50, depth 4: offsets -48 … 48, slabs -50 … 50.
        let t = series_offsets(-50.0, 50.0, 4.0).unwrap();
        assert_eq!(t.len(), 25);
        assert_eq!((t[0], t[12], t[24]), (-48.0, 0.0, 48.0));
        // Planes at the ends hold the ends in their slabs.
        assert_eq!(series_offsets(-8.0, 8.0, 4.0).unwrap().len(), 5);
        // A span between two planes is held by both of their slabs.
        assert_eq!(series_offsets(1.0, 3.0, 4.0).unwrap(), vec![0.0, 4.0]);
        // A slab that only touches an end is left out; a flat model on a border gets one.
        assert_eq!(series_offsets(-6.0, 2.0, 4.0).unwrap(), vec![-4.0, 0.0]);
        assert_eq!(series_offsets(2.0, 2.0, 4.0).unwrap(), vec![4.0]);
        assert_eq!(series_offsets(0.0, 1.0, 0.0), None);
        assert_eq!(series_offsets(0.0, 1.0, f64::NAN), None);
        assert_eq!(series_offsets(2.0, 1.0, 1.0), None);
        assert_eq!(series_offsets(0.0, 1e6, 1.0), None);
        assert_eq!(series_offsets(0.0, 999.0, 1.0).unwrap().len(), MAX_SERIES);
    }

    #[test]
    fn an_edge_crosses_a_level_where_the_function_takes_it() {
        let (a, b) = (DVec3::new(0.0, 0.0, 0.0), DVec3::new(10.0, 0.0, 20.0));
        let x = level_crossing(a, b, 0.0, 20.0, 5.0).unwrap();
        assert!((x - DVec3::new(2.5, 0.0, 5.0)).length() < 1e-12);
        // The same point from either end.
        assert_eq!(
            level_crossing(b, a, 20.0, 0.0, 5.0).map(|y| (y - x).length() < 1e-12),
            Some(true)
        );
        // Ends on one side, or on the level, give none.
        assert_eq!(level_crossing(a, b, 0.0, 20.0, 25.0), None);
        assert_eq!(level_crossing(a, b, 0.0, 20.0, 0.0), None);
    }

    fn area_of(loops: &[Vec<DVec2>], faces: &[Vec<(usize, usize)>]) -> f64 {
        faces
            .iter()
            .map(|f| {
                let p: Vec<DVec2> = f.iter().map(|&(l, i)| loops[l][i]).collect();
                assert!(signed_area2(&p) >= 0.0, "a cap face runs clockwise");
                signed_area2(&p) / 2.0
            })
            .sum()
    }

    fn square(x0: f64, y0: f64, s: f64, ccw: bool) -> Vec<DVec2> {
        let mut p = vec![
            DVec2::new(x0, y0),
            DVec2::new(x0 + s, y0),
            DVec2::new(x0 + s, y0 + s),
            DVec2::new(x0, y0 + s),
        ];
        if !ccw {
            p.reverse();
        }
        p
    }

    #[test]
    fn a_convex_outline_is_closed_by_one_face_and_holes_are_left_open() {
        let loops = vec![square(0.0, 0.0, 10.0, true)];
        assert_eq!(
            cap_faces(&loops),
            vec![vec![(0, 0), (0, 1), (0, 2), (0, 3)]]
        );
        // A frame: 10 × 10 with a 4 × 4 hole and a second, separate outline.
        let loops = vec![
            square(0.0, 0.0, 10.0, true),
            square(3.0, 3.0, 4.0, false),
            square(20.0, 0.0, 2.0, true),
        ];
        let faces = cap_faces(&loops);
        assert!((area_of(&loops, &faces) - (100.0 - 16.0 + 4.0)).abs() < 1e-9);
        // No face covers the hole's centre.
        let centre = DVec2::new(5.0, 5.0);
        for f in &faces {
            let p: Vec<DVec2> = f.iter().map(|&(l, i)| loops[l][i]).collect();
            assert!(!inside(&p, centre));
        }
        // An L-shaped (concave) outline is cut into two convex faces of the same area.
        let l = vec![vec![
            DVec2::new(0.0, 0.0),
            DVec2::new(10.0, 0.0),
            DVec2::new(10.0, 4.0),
            DVec2::new(4.0, 4.0),
            DVec2::new(4.0, 10.0),
            DVec2::new(0.0, 10.0),
        ]];
        let faces = cap_faces(&l);
        assert_eq!(faces.len(), 2);
        assert!((area_of(&l, &faces) - 64.0).abs() < 1e-9);
        for f in &faces {
            let p: Vec<DVec2> = f.iter().map(|&(l0, i)| l[l0][i]).collect();
            let n = p.len();
            assert!(
                (0..n).all(
                    |i| (p[(i + 1) % n] - p[i]).perp_dot(p[(i + 2) % n] - p[(i + 1) % n]) >= 0.0
                )
            );
        }
        // The frame's ring is closed by a few convex faces, not a fan of thin triangles.
        assert!(cap_faces(&loops).len() <= 6);
    }

    #[test]
    fn cylinder_cut_gives_two_circles_of_the_right_length() {
        let mesh = TriMesh::sample_cylinder();
        let slab = Slab::new(
            DVec3::new(0.0, 0.0, 50.0),
            Pov::FLOOR_PLAN,
            4.0,
            SlabMode::Centred,
        )
        .unwrap();
        let n = slab.frame.n;
        let o = slab.frame.origin;
        for offset in [n.dot(o) + 2.0, n.dot(o) - 2.0] {
            let loops = plane_section(&mesh, n, offset);
            assert_eq!(loops.len(), 1);
            let len = polyline_length(&loops[0]);
            let exact = 2.0 * 63.0 * 20.0 * (std::f64::consts::PI / 63.0).sin();
            assert!((len - exact).abs() < 1e-9, "{len} vs {exact}");
            assert!((len - 125.66).abs() / 125.66 < 0.005);
        }
    }

    #[test]
    fn clip_distances_sign() {
        let slab = Slab::new(DVec3::ZERO, Pov::FLOOR_PLAN, 4.0, SlabMode::Centred).unwrap();
        assert_eq!(clip_distances(&slab, DVec3::new(0.0, 0.0, 1.0)), (1.0, 3.0));
        assert!(clip_distances(&slab, DVec3::new(0.0, 0.0, 3.0)).0 < 0.0);
    }
}
