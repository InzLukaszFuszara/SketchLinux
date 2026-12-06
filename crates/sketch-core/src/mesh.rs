// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: LGPL-3.0-or-later

//! Triangle meshes and built-in sample objects for the viewport.

use glam::DVec3;

/// An indexed triangle mesh with optional "wire" edges (e.g. woven rows and rungs).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TriMesh {
    /// Vertex positions.
    pub positions: Vec<DVec3>,
    /// Counter-clockwise triangles (outward normals).
    pub triangles: Vec<[u32; 3]>,
    /// Edges drawn as lines.
    pub edges: Vec<[u32; 2]>,
}

impl TriMesh {
    /// Smooth vertex normals (area-weighted).
    pub fn vertex_normals(&self) -> Vec<DVec3> {
        let mut n = vec![DVec3::ZERO; self.positions.len()];
        for t in &self.triangles {
            let [a, b, c] = t.map(|i| self.positions[i as usize]);
            let face = (b - a).cross(c - a);
            for i in t {
                n[*i as usize] += face;
            }
        }
        n.into_iter().map(|v| v.normalize_or_zero()).collect()
    }

    /// Axis-aligned bounds `(min, max)`.
    pub fn bounds(&self) -> (DVec3, DVec3) {
        self.positions.iter().fold(
            (DVec3::splat(f64::MAX), DVec3::splat(f64::MIN)),
            |(lo, hi), p| (lo.min(*p), hi.max(*p)),
        )
    }

    /// Whether the mesh is closed: every edge, with coincident positions welded, belongs to
    /// exactly two triangles. Only closed meshes get section caps (ROADMAP §3.15).
    pub fn is_watertight(&self) -> bool {
        if self.triangles.is_empty() {
            return false;
        }
        // Weld by position, to 1 nm, so that flat-shaded copies of a vertex count as one.
        let mut ids = std::collections::HashMap::new();
        let welded: Vec<u32> = self
            .positions
            .iter()
            .map(|p| {
                let key = (p * 1e6).round().as_i64vec3().to_array();
                let next = ids.len() as u32;
                *ids.entry(key).or_insert(next)
            })
            .collect();
        let mut edges: std::collections::HashMap<(u32, u32), u32> =
            std::collections::HashMap::new();
        for t in &self.triangles {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                let (a, b) = (welded[a as usize], welded[b as usize]);
                if a == b {
                    continue;
                }
                *edges.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
        edges.values().all(|&n| n == 2)
    }

    /// Bounding sphere `(centre, radius)`.
    pub fn bounding_sphere(&self) -> (DVec3, f64) {
        let (lo, hi) = self.bounds();
        let c = (lo + hi) / 2.0;
        (
            c,
            self.positions
                .iter()
                .map(|p| (*p - c).length())
                .fold(0.0, f64::max),
        )
    }

    /// Torus around `Z` with major radius `big`, minor radius `small`.
    pub fn torus(big: f64, small: f64, rings: u32, sides: u32) -> Self {
        let mut m = Self::default();
        let tau = std::f64::consts::TAU;
        for i in 0..rings {
            let u = tau * f64::from(i) / f64::from(rings);
            for j in 0..sides {
                let v = tau * f64::from(j) / f64::from(sides);
                let r = big + small * v.cos();
                m.positions.push(DVec3::new(
                    r * u.cos(),
                    r * u.sin(),
                    small * v.sin() + small,
                ));
            }
        }
        let idx = |i: u32, j: u32| (i % rings) * sides + (j % sides);
        for i in 0..rings {
            for j in 0..sides {
                let (a, b, c, d) = (idx(i, j), idx(i + 1, j), idx(i + 1, j + 1), idx(i, j + 1));
                m.triangles.push([a, b, c]);
                m.triangles.push([a, c, d]);
                m.edges.push([a, b]);
                m.edges.push([a, d]);
            }
        }
        m
    }

    /// A closed "woven" surface of revolution: `rows` rings of `columns` points each, radius
    /// given by `profile(z)` for `z ∈ [0, height]`, joined ring to ring (quads as two
    /// triangles) and capped at both ends.
    pub fn woven_revolution(
        height: f64,
        rows: u32,
        columns: u32,
        profile: impl Fn(f64) -> f64,
    ) -> Self {
        let mut m = Self::default();
        let tau = std::f64::consts::TAU;
        for i in 0..rows {
            let z = height * f64::from(i) / f64::from(rows - 1);
            let r = profile(z);
            for j in 0..columns {
                let a = tau * f64::from(j) / f64::from(columns);
                m.positions.push(DVec3::new(r * a.cos(), r * a.sin(), z));
            }
        }
        let idx = |i: u32, j: u32| i * columns + (j % columns);
        for i in 0..rows - 1 {
            for j in 0..columns {
                let (a, b, c, d) = (idx(i, j), idx(i, j + 1), idx(i + 1, j + 1), idx(i + 1, j));
                m.triangles.push([a, b, c]);
                m.triangles.push([a, c, d]);
                m.edges.push([a, d]);
            }
        }
        for i in 0..rows {
            for j in 0..columns {
                m.edges.push([idx(i, j), idx(i, j + 1)]);
            }
        }
        for (ring, flip) in [(0, true), (rows - 1, false)] {
            let centre = m.positions.len() as u32;
            m.positions.push(DVec3::new(
                0.0,
                0.0,
                height * f64::from(ring) / f64::from(rows - 1),
            ));
            for j in 0..columns {
                let (a, b) = (idx(ring, j), idx(ring, j + 1));
                m.triangles
                    .push(if flip { [centre, b, a] } else { [centre, a, b] });
            }
        }
        m
    }

    /// Sample vase used on the welcome screen.
    pub fn sample_vase() -> Self {
        Self::woven_revolution(120.0, 25, 48, |z| {
            let t = z / 120.0;
            28.0 + 16.0 * (std::f64::consts::PI * t * 1.2).sin() - 8.0 * t
        })
    }

    /// Cylinder of the BDD scenarios (radius 20 mm, height 100 mm, about 2 mm density).
    pub fn sample_cylinder() -> Self {
        Self::woven_revolution(100.0, 51, 63, |_| 20.0)
    }
}

#[cfg(test)]
mod checks;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closed_and_open_meshes() {
        assert!(TriMesh::sample_cylinder().is_watertight());
        assert!(TriMesh::torus(40.0, 14.0, 32, 12).is_watertight());
        let mut open = TriMesh::sample_cylinder();
        open.triangles.pop();
        assert!(!open.is_watertight());
        assert!(!TriMesh::default().is_watertight());
    }
}
