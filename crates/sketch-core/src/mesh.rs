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
