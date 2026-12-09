// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: LGPL-3.0-or-later

//! Section outlines and clip distances for section display modes (ROADMAP §3.15).

use std::collections::HashMap;

use glam::DVec3;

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
/// along it, `depth` apart and in step with the plane at offset 0 — `[MATH-15.3]`:
/// `t_k = k·D` for every whole `k` with `lo ≤ k·D ≤ hi` (a relative tolerance of 1e-9 keeps
/// planes that touch the ends). `None` when `depth` is not a positive finite length, the span
/// is not finite or the series would hold more than [`MAX_SERIES`] planes.
pub fn series_offsets(lo: f64, hi: f64, depth: f64) -> Option<Vec<f64>> {
    if !(depth > 0.0 && depth.is_finite() && lo.is_finite() && hi.is_finite()) || lo > hi {
        return None;
    }
    let eps = 1e-9;
    let first = (lo / depth - eps).ceil();
    let last = (hi / depth + eps).floor();
    if last < first {
        return Some(Vec::new());
    }
    if last - first + 1.0 > MAX_SERIES as f64 {
        return None;
    }
    Some(
        (first as i64..=last as i64)
            .map(|k| k as f64 * depth)
            .collect(),
    )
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
        // Cylinder 0..100 mm, plane at 50, depth 4: offsets -48 … 48.
        let t = series_offsets(-50.0, 50.0, 4.0).unwrap();
        assert_eq!(t.len(), 25);
        assert_eq!((t[0], t[12], t[24]), (-48.0, 0.0, 48.0));
        // Planes that touch the ends are kept.
        assert_eq!(series_offsets(-8.0, 8.0, 4.0).unwrap().len(), 5);
        // A span between two planes holds none.
        assert!(series_offsets(1.0, 3.0, 4.0).unwrap().is_empty());
        assert_eq!(series_offsets(0.0, 1.0, 0.0), None);
        assert_eq!(series_offsets(0.0, 1.0, f64::NAN), None);
        assert_eq!(series_offsets(2.0, 1.0, 1.0), None);
        assert_eq!(series_offsets(0.0, 1e6, 1.0), None);
        assert_eq!(series_offsets(0.0, 999.0, 1.0).unwrap().len(), MAX_SERIES);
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
