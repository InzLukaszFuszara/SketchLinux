// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The outline where a section plane cuts the model (ROADMAP §7 M3.8): polylines in world
//! and in plane coordinates, and an SVG drawing of them.

use glam::{DVec2, DVec3};
use sketch_core::TriMesh;
use sketch_core::section::{plane_section, polyline_length};

use crate::model::SectionPlane;

/// One polyline of a section outline.
#[derive(Debug, Clone, PartialEq)]
pub struct OutlinePolyline {
    /// Points in world coordinates (mm); a closed loop repeats its first point at the end.
    pub points: Vec<DVec3>,
    /// The same points in the plane's `(u, w)` coordinates (mm).
    pub plane_points: Vec<DVec2>,
    /// Whether it is a closed loop.
    pub closed: bool,
    /// Its length (mm).
    pub length: f64,
}

/// The outline of `mesh` (world coordinates) on a section plane — `[MATH-15.1]`.
pub fn section_outline(plane: &SectionPlane, mesh: &TriMesh) -> Vec<OutlinePolyline> {
    let Some(frame) = plane.frame() else {
        return Vec::new();
    };
    plane_section(mesh, frame.n, frame.n.dot(frame.origin))
        .into_iter()
        .map(|points| {
            let plane_points = points
                .iter()
                .map(|p| frame.to_local(*p).truncate())
                .collect();
            let closed = is_closed(&points);
            let length = polyline_length(&points);
            OutlinePolyline {
                points,
                plane_points,
                closed,
                length,
            }
        })
        .collect()
}

/// A loop: at least a triangle, ending where it starts.
fn is_closed(points: &[DVec3]) -> bool {
    points.len() > 2 && points.first() == points.last()
}

/// An SVG drawing of an outline in plane coordinates, 1 user unit = 1 mm, `w` pointing up.
/// Closed loops become `<polygon>`s, open ones `<polyline>`s.
pub fn outline_svg(name: &str, polylines: &[OutlinePolyline]) -> String {
    let pts = polylines.iter().flat_map(|p| p.plane_points.iter());
    let (mut lo, mut hi) = (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY));
    for p in pts {
        lo = lo.min(*p);
        hi = hi.max(*p);
    }
    if !lo.is_finite() {
        (lo, hi) = (DVec2::ZERO, DVec2::ZERO);
    }
    let margin = 1.0;
    let (x0, y0) = (lo.x - margin, -hi.y - margin);
    let (w, h) = (hi.x - lo.x + margin + margin, hi.y - lo.y + margin + margin);
    let escape = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    };
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}mm\" height=\"{h}mm\" \
         viewBox=\"{x0} {y0} {w} {h}\">\n<title>{}</title>\n\
         <g fill=\"none\" stroke=\"black\" stroke-width=\"0.25\">\n",
        escape(name)
    );
    for p in polylines {
        let mut points: Vec<DVec2> = p.plane_points.clone();
        if p.closed {
            points.pop();
        }
        let coords: Vec<String> = points
            .iter()
            .map(|q| format!("{},{}", q.x + 0.0, 0.0 - q.y))
            .collect();
        let tag = if p.closed { "polygon" } else { "polyline" };
        out.push_str(&format!("<{tag} points=\"{}\"/>\n", coords.join(" ")));
    }
    out.push_str("</g>\n</svg>\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use sketch_core::Pov;

    fn plane(z: f64, pov: Pov) -> SectionPlane {
        SectionPlane {
            name: "S".into(),
            origin: DVec3::new(0.0, 0.0, z),
            pov,
            scale: 100.0,
            angles: DVec3::ZERO,
            size: None,
            depth: 4.0,
        }
    }

    #[test]
    fn a_cylinder_is_cut_into_one_closed_loop() {
        let mesh = TriMesh::sample_cylinder();
        let loops = section_outline(&plane(50.0, Pov::FLOOR_PLAN), &mesh);
        assert_eq!(loops.len(), 1);
        let l = &loops[0];
        assert!(l.closed);
        let circle = 2.0 * std::f64::consts::PI * 20.0;
        assert!((l.length - circle).abs() / circle < 0.005, "{}", l.length);
        for (p, q) in l.points.iter().zip(&l.plane_points) {
            assert!((p.z - 50.0).abs() < 1e-9);
            assert!((p.x - q.x).abs() < 1e-9 && (p.y - q.y).abs() < 1e-9);
        }
        assert!(section_outline(&plane(150.0, Pov::FLOOR_PLAN), &mesh).is_empty());
        let bad = plane(50.0, Pov::new(f64::NAN, 0.0, 0.0));
        assert!(section_outline(&bad, &mesh).is_empty());
    }

    #[test]
    fn only_returning_polylines_of_three_points_are_closed() {
        let (a, b, c) = (DVec3::X, DVec3::Y, DVec3::Z);
        assert!(is_closed(&[a, b, c, a]));
        assert!(is_closed(&[a, b, a]));
        assert!(!is_closed(&[a, a]));
        assert!(!is_closed(&[a, b, c]));
        assert!(!is_closed(&[]));
    }

    #[test]
    fn svg_bounds_away_from_the_origin() {
        let line = OutlinePolyline {
            points: Vec::new(),
            plane_points: vec![DVec2::new(10.0, 20.0), DVec2::new(13.0, 24.0)],
            closed: false,
            length: 5.0,
        };
        // Bounds x 10…13, y 20…24, with a 1 mm margin.
        let svg = outline_svg("L", &[line]);
        assert!(
            svg.contains("width=\"5mm\" height=\"6mm\" viewBox=\"9 -25 5 6\""),
            "{svg}"
        );
    }

    #[test]
    fn svg_of_a_square_and_an_open_line() {
        let sq = [(0.0, 0.0), (2.0, 0.0), (2.0, 3.0), (0.0, 0.0)];
        let closed = OutlinePolyline {
            points: Vec::new(),
            plane_points: sq.iter().map(|(x, y)| DVec2::new(*x, *y)).collect(),
            closed: true,
            length: 0.0,
        };
        let open = OutlinePolyline {
            plane_points: vec![DVec2::new(1.0, 1.0), DVec2::new(4.0, 1.0)],
            closed: false,
            ..closed.clone()
        };
        let svg = outline_svg("A & <B>", &[closed, open]);
        assert!(svg.contains("<title>A &amp; &lt;B&gt;</title>"));
        assert!(svg.contains("<polygon points=\"0,0 2,0 2,-3\"/>"));
        assert!(svg.contains("<polyline points=\"1,-1 4,-1\"/>"));
        // Bounds x 0…4, y 0…3, with a 1 mm margin; y points up.
        assert!(svg.contains("width=\"6mm\" height=\"5mm\" viewBox=\"-1 -4 6 5\""));
        let empty = outline_svg("\"q\"", &[]);
        assert!(empty.contains("viewBox=\"-1 -1 2 2\""));
        assert!(empty.contains("<title>&quot;q&quot;</title>"));
        assert!(!empty.contains("<poly"));
    }
}
