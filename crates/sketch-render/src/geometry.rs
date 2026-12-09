// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! CPU-side geometry of the overlays: silhouettes, selection outlines, vertex markers and the
//! horizon line. Kept free of Vulkan so that it can be unit-tested.

use std::collections::HashMap;

use glam::{DVec3, DVec4};
use sketch_core::{Camera, Slab, TriMesh};

/// Mesh edges with their one or two adjacent triangles (`u32::MAX` = boundary).
#[derive(Debug, Clone, Default)]
pub struct Adjacency {
    /// `(a, b, t0, t1)` per undirected edge.
    pub edges: Vec<(u32, u32, u32, u32)>,
    /// Unnormalised face normals.
    pub normals: Vec<DVec3>,
}

impl Adjacency {
    /// Builds the edge–triangle adjacency of a mesh.
    pub fn new(mesh: &TriMesh) -> Self {
        let mut map: HashMap<(u32, u32), usize> = HashMap::with_capacity(mesh.triangles.len() * 2);
        let mut edges: Vec<(u32, u32, u32, u32)> = Vec::with_capacity(mesh.triangles.len() * 3 / 2);
        for (t, tri) in mesh.triangles.iter().enumerate() {
            for k in 0..3 {
                let (a, b) = (tri[k], tri[(k + 1) % 3]);
                let key = (a.min(b), a.max(b));
                match map.get(&key) {
                    Some(&i) if edges[i].3 == u32::MAX => edges[i].3 = t as u32,
                    _ => {
                        map.insert(key, edges.len());
                        edges.push((key.0, key.1, t as u32, u32::MAX));
                    }
                }
            }
        }
        let normals = mesh
            .triangles
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|i| mesh.positions[i as usize]);
                (b - a).cross(c - a)
            })
            .collect();
        Self { edges, normals }
    }

    /// Silhouette and boundary edges seen from the camera, as line-list points.
    pub fn silhouettes(&self, mesh: &TriMesh, camera: &Camera) -> Vec<DVec3> {
        let eye = camera.eye();
        let (_, _, back) = camera.axes();
        let facing = |t: u32| {
            let n = self.normals[t as usize];
            let p = mesh.positions[mesh.triangles[t as usize][0] as usize];
            let towards = if camera.orthographic { back } else { eye - p };
            n.dot(towards) > 0.0
        };
        let mut out = Vec::new();
        for &(a, b, t0, t1) in &self.edges {
            let silhouette = t1 == u32::MAX || facing(t0) != facing(t1);
            if silhouette {
                out.push(mesh.positions[a as usize]);
                out.push(mesh.positions[b as usize]);
            }
        }
        out
    }
}

/// Boundary edges of a set of triangles (edges used by exactly one of them), as line points.
pub fn outline_of_faces(mesh: &TriMesh, faces: &[u32]) -> Vec<DVec3> {
    let mut count: HashMap<(u32, u32), u32> = HashMap::new();
    for &f in faces {
        let Some(tri) = mesh.triangles.get(f as usize) else {
            continue;
        };
        for k in 0..3 {
            let (a, b) = (tri[k], tri[(k + 1) % 3]);
            *count.entry((a.min(b), a.max(b))).or_default() += 1;
        }
    }
    let mut keys: Vec<(u32, u32)> = count
        .into_iter()
        .filter(|(_, n)| *n == 1)
        .map(|(k, _)| k)
        .collect();
    keys.sort_unstable();
    keys.into_iter()
        .flat_map(|(a, b)| [mesh.positions[a as usize], mesh.positions[b as usize]])
        .collect()
}

/// Half-size of the floor grid for an object of bounding radius `radius` (axis length too).
pub fn grid_extent(radius: f64, spacing: f64) -> f64 {
    ((radius * 1.6 / spacing).ceil() * spacing).max(5.0 * spacing)
}

/// Half-size of the floor grid: half of `size` (the whole width, mm) rounded up to whole cells
/// when it is set (> 0), otherwise [`grid_extent`] of the object.
pub fn floor_extent(radius: f64, spacing: f64, size: f64) -> f64 {
    if size > 0.0 {
        ((size / 2.0 / spacing).ceil() * spacing).max(spacing)
    } else {
        grid_extent(radius, spacing)
    }
}

/// World size of one output pixel at point `p`.
pub fn world_per_pixel(camera: &Camera, p: DVec3, height: f64) -> f64 {
    let tan = (camera.fov_y_deg.to_radians() / 2.0).tan();
    let depth = if camera.orthographic {
        camera.distance
    } else {
        let (_, _, back) = camera.axes();
        (camera.eye() - p).dot(back).max(1e-6)
    };
    2.0 * depth * tan / height.max(1.0)
}

/// A screen-aligned square of `size_px` pixels around `p`, as line points.
pub fn marker(camera: &Camera, p: DVec3, height: f64, size_px: f64) -> Vec<DVec3> {
    let s = world_per_pixel(camera, p, height) * size_px / 2.0;
    let (right, up, _) = camera.axes();
    let c = [
        p + (-right - up) * s,
        p + (right - up) * s,
        p + (right + up) * s,
        p + (-right + up) * s,
    ];
    (0..4).flat_map(|i| [c[i], c[(i + 1) % 4]]).collect()
}

/// A diamond marker (a square turned by 45°) of `size_px` pixels at `p`, as line segments:
/// the "selected elsewhere" marker, told apart from vertex squares by its shape.
pub fn diamond(camera: &Camera, p: DVec3, height: f64, size_px: f64) -> Vec<DVec3> {
    let s = world_per_pixel(camera, p, height) * size_px / 2.0;
    let (right, up, _) = camera.axes();
    let c = [p + right * s, p + up * s, p - right * s, p - up * s];
    (0..4).flat_map(|i| [c[i], c[(i + 1) % 4]]).collect()
}

/// Dashes line segments (pairs of points): each is cut into `2·dashes` equal pieces and every
/// other piece is kept, starting with the first.
pub fn dashed(segments: &[DVec3], dashes: usize) -> Vec<DVec3> {
    let n = 2 * dashes.max(1);
    segments
        .chunks_exact(2)
        .flat_map(|w| {
            (0..n).step_by(2).flat_map(move |i| {
                let t0 = i as f64 / n as f64;
                let t1 = (i + 1) as f64 / n as f64;
                [w[0].lerp(w[1], t0), w[0].lerp(w[1], t1)]
            })
        })
        .collect()
}

/// The outline of a slab's two bounding planes: a square of half-size `r` about the point of
/// each plane nearest to `centre`, as line segments.
pub fn slab_outline(slab: &Slab, centre: DVec3, r: f64) -> Vec<DVec3> {
    let f = &slab.frame;
    let (lo, hi) = slab.range();
    let local = f.to_local(centre);
    [lo, hi]
        .into_iter()
        .flat_map(|offset| {
            let c = f.to_world(DVec3::new(local.x, local.y, offset));
            let corners = [
                c + (f.u + f.w) * r,
                c + (-f.u + f.w) * r,
                c + (-f.u - f.w) * r,
                c + (f.u - f.w) * r,
            ];
            (0..4).flat_map(move |i| [corners[i], corners[(i + 1) % 4]])
        })
        .collect()
}

/// The horizon for the background pass: `[a, b, c, kind]` with the line `a·x + b·y + c = 0`
/// in normalised device coordinates, positive on the sky side, `(a, b)` of unit length.
/// `kind`: 1 a visible line, 2 only ground (looking down), 3 only sky (looking up).
///
/// The horizon is the image of the horizontal plane through the eye; two points of that plane
/// in front of the camera fix the line (perspective and parallel projection alike).
pub fn horizon_line(camera: &Camera, aspect: f64) -> [f32; 4] {
    let (_, _, back) = camera.axes();
    let forward = -back;
    let flat = DVec3::new(forward.x, forward.y, 0.0);
    if flat.length() < 1e-6 {
        return if back.z > 0.0 {
            [0.0, 0.0, 0.0, 2.0]
        } else {
            [0.0, 0.0, 0.0, 3.0]
        };
    }
    let flat = flat.normalize();
    let side = flat.cross(DVec3::Z);
    let eye = camera.eye();
    let d = camera.distance;
    let m = camera.projection_matrix(aspect) * camera.view_matrix();
    let ndc = |p: DVec3| {
        let c: DVec4 = m * p.extend(1.0);
        (c.x / c.w, c.y / c.w)
    };
    let a = ndc(eye + flat * d + side * d);
    let b = ndc(eye + flat * d - side * d);
    let (mut la, mut lb) = (-(b.1 - a.1), b.0 - a.0);
    let len = (la * la + lb * lb).sqrt();
    if len < 1e-12 {
        return [0.0, 0.0, 0.0, if back.z > 0.0 { 2.0 } else { 3.0 }];
    }
    la /= len;
    lb /= len;
    let mut lc = -(la * a.0 + lb * a.1);
    // A point above the horizon: one step up from the horizon point straight ahead.
    let above = ndc(eye + flat * d + DVec3::Z * (d * 0.01));
    if la * above.0 + lb * above.1 + lc < 0.0 {
        la = -la;
        lb = -lb;
        lc = -lc;
    }
    [la as f32, lb as f32, lc as f32, 1.0]
}

#[cfg(test)]
mod tests {
    use super::*;
    use sketch_core::StandardView;

    #[test]
    fn the_floor_grid_is_sized_to_the_model_or_to_the_preference() {
        // Automatic: 1.6 × the radius in whole cells, at least five cells.
        assert_eq!(floor_extent(100.0, 10.0, 0.0), 160.0);
        assert_eq!(floor_extent(1.0, 10.0, 0.0), 50.0);
        // A set width: half of it, rounded up to whole cells, at least one cell.
        assert_eq!(floor_extent(100.0, 10.0, 2000.0), 1000.0);
        assert_eq!(floor_extent(100.0, 10.0, 25.0), 20.0);
        assert_eq!(floor_extent(100.0, 10.0, 1.0), 10.0);
    }

    #[test]
    fn front_view_horizon_is_horizontal_through_the_eye_level() {
        let cam = Camera {
            orientation: StandardView::Front.orientation(),
            ..Camera::default()
        };
        let [a, b, c, kind] = horizon_line(&cam, 1.5);
        assert_eq!(kind, 1.0);
        assert!(a.abs() < 1e-6 && (b + 1.0).abs() < 1e-6, "{a} {b}");
        assert!(c.abs() < 1e-6); // the eye looks horizontally: horizon through the centre
    }

    #[test]
    fn top_view_sees_only_ground() {
        let cam = Camera {
            orientation: StandardView::Top.orientation(),
            ..Camera::default()
        };
        assert_eq!(horizon_line(&cam, 1.0)[3], 2.0);
    }

    #[test]
    fn closed_torus_has_no_boundary_and_a_silhouette() {
        let mesh = TriMesh::torus(40.0, 14.0, 32, 16);
        let adj = Adjacency::new(&mesh);
        assert!(adj.edges.iter().all(|e| e.3 != u32::MAX));
        assert_eq!(adj.edges.len(), mesh.triangles.len() * 3 / 2);
        let sil = adj.silhouettes(&mesh, &Camera::default());
        assert!(!sil.is_empty() && sil.len() < adj.edges.len());
    }

    #[test]
    fn outline_of_two_adjacent_triangles_is_a_quad() {
        let mesh = TriMesh::torus(40.0, 14.0, 8, 6);
        assert_eq!(outline_of_faces(&mesh, &[0, 1]).len(), 8);
        assert_eq!(outline_of_faces(&mesh, &[0]).len(), 6);
    }

    #[test]
    fn dashes_keep_every_other_piece() {
        let seg = [DVec3::ZERO, DVec3::new(8.0, 0.0, 0.0)];
        let d = dashed(&seg, 2);
        assert_eq!(
            d,
            vec![
                DVec3::ZERO,
                DVec3::new(2.0, 0.0, 0.0),
                DVec3::new(4.0, 0.0, 0.0),
                DVec3::new(6.0, 0.0, 0.0)
            ]
        );
        assert_eq!(
            dashed(&seg, 0),
            vec![DVec3::ZERO, DVec3::new(4.0, 0.0, 0.0)]
        );
        assert_eq!(
            dashed(&[DVec3::ZERO, DVec3::X, DVec3::Y, DVec3::Z], 3).len(),
            12
        );
    }

    #[test]
    fn diamonds_point_along_the_screen_axes() {
        let cam = Camera::default();
        let (right, up, _) = cam.axes();
        let p = DVec3::new(1.0, 2.0, 3.0);
        let d = diamond(&cam, p, 600.0, 10.0);
        assert_eq!(d.len(), 8);
        let s = world_per_pixel(&cam, p, 600.0) * 5.0;
        assert!((d[0] - (p + right * s)).length() < 1e-9);
        assert!((d[1] - (p + up * s)).length() < 1e-9);
        assert_eq!(d[7], d[0]);
    }

    #[test]
    fn slab_outline_squares_on_both_planes() {
        let slab = Slab::new(
            DVec3::new(0.0, 0.0, 50.0),
            sketch_core::Pov::FLOOR_PLAN,
            4.0,
            sketch_core::SlabMode::Centred,
        )
        .unwrap();
        let o = slab_outline(&slab, DVec3::new(5.0, 6.0, 0.0), 10.0);
        assert_eq!(o.len(), 16);
        assert!(o[..8].iter().all(|p| (p.z - 48.0).abs() < 1e-12));
        assert!(o[8..].iter().all(|p| (p.z - 52.0).abs() < 1e-12));
        assert_eq!(o[0], DVec3::new(15.0, 16.0, 48.0));
        assert_eq!(o[2], DVec3::new(-5.0, 16.0, 48.0));
    }
}
