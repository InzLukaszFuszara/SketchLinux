// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Navigation cube in the corner of the viewport (ROADMAP §3.14): its 6 faces, 12 edges and
//! 8 corners slerp to the 26 views of [`CubeView`]; dragging it orbits like the trackball.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use glam::{DQuat, DVec3};
use gtk::glib;
use sketch_core::CubeView;
use sketch_core::camera::DragStart;
use sketch_render::Theme;

use crate::viewport::Viewport;

/// Size of the widget in logical pixels.
pub const SIZE: i32 = 116;
/// Where a face's centre cell ends (the outer 0.35 of each half are edge and corner cells).
const INNER: f64 = 0.55;

/// One face of the cube: outward normal and two in-face axes.
struct Face {
    normal: DVec3,
    a: DVec3,
    b: DVec3,
    label: &'static str,
}

fn faces() -> [Face; 6] {
    [
        Face {
            normal: DVec3::NEG_Y,
            a: DVec3::X,
            b: DVec3::Z,
            label: "Front",
        },
        Face {
            normal: DVec3::Y,
            a: DVec3::NEG_X,
            b: DVec3::Z,
            label: "Back",
        },
        Face {
            normal: DVec3::X,
            a: DVec3::Y,
            b: DVec3::Z,
            label: "Right",
        },
        Face {
            normal: DVec3::NEG_X,
            a: DVec3::NEG_Y,
            b: DVec3::Z,
            label: "Left",
        },
        Face {
            normal: DVec3::Z,
            a: DVec3::X,
            b: DVec3::Y,
            label: "Top",
        },
        Face {
            normal: DVec3::NEG_Z,
            a: DVec3::X,
            b: DVec3::NEG_Y,
            label: "Bottom",
        },
    ]
}

/// Cell bounds along one face axis for index −1, 0, 1.
fn span(i: i8) -> (f64, f64) {
    match i {
        -1 => (-1.0, -INNER),
        0 => (-INNER, INNER),
        _ => (INNER, 1.0),
    }
}

fn cube_view(face: &Face, i: i8, j: i8) -> Option<CubeView> {
    let d = face.normal + face.a * f64::from(i) + face.b * f64::from(j);
    CubeView::new(d.x as i8, d.y as i8, d.z as i8)
}

/// The cube widget.
#[derive(Clone)]
pub struct NavCube {
    pub area: gtk::DrawingArea,
    hovered: Rc<Cell<Option<CubeView>>>,
}

struct Geometry {
    centre: (f64, f64),
    scale: f64,
    rotation: DQuat,
}

impl Geometry {
    fn screen(&self, p: DVec3) -> (f64, f64) {
        let c = self.rotation * p;
        (
            self.centre.0 + c.x * self.scale,
            self.centre.1 - c.y * self.scale,
        )
    }

    /// Hit test: the visible face cell under the point.
    fn hit(&self, x: f64, y: f64) -> Option<CubeView> {
        let mut best: Option<(f64, CubeView)> = None;
        for f in faces() {
            let depth = (self.rotation * f.normal).z;
            if depth <= 0.02 {
                continue;
            }
            // Solve centre + a·A + b·B = (x, y) in screen space.
            let o = self.screen(f.normal);
            let pa = self.screen(f.normal + f.a);
            let pb = self.screen(f.normal + f.b);
            let (ax, ay) = (pa.0 - o.0, pa.1 - o.1);
            let (bx, by) = (pb.0 - o.0, pb.1 - o.1);
            let det = ax * by - ay * bx;
            if det.abs() < 1e-9 {
                continue;
            }
            let (dx, dy) = (x - o.0, y - o.1);
            let a = (dx * by - dy * bx) / det;
            let b = (ax * dy - ay * dx) / det;
            if a.abs() > 1.0 || b.abs() > 1.0 {
                continue;
            }
            let idx = |v: f64| {
                if v < -INNER {
                    -1
                } else if v > INNER {
                    1
                } else {
                    0
                }
            };
            if let Some(v) = cube_view(&f, idx(a), idx(b)) {
                if best.is_none_or(|(d, _)| depth > d) {
                    best = Some((depth, v));
                }
            }
        }
        best.map(|(_, v)| v)
    }
}

impl NavCube {
    pub fn new(viewport: &Viewport, tr: Rc<dyn Fn(&str) -> String>) -> Self {
        let area = gtk::DrawingArea::builder()
            .content_width(SIZE)
            .content_height(SIZE)
            .halign(gtk::Align::End)
            .valign(gtk::Align::Start)
            .margin_top(8)
            .margin_end(8)
            .tooltip_text(tr(
                "Navigation cube: click a face, edge or corner, drag to orbit",
            ))
            .build();
        area.update_property(&[gtk::accessible::Property::Label(&tr("Navigation cube"))]);
        let cube = Self {
            area,
            hovered: Rc::default(),
        };
        let geometry = {
            let vp = viewport.clone();
            move |w: f64, h: f64| Geometry {
                centre: (w / 2.0, h / 2.0),
                scale: w.min(h) * 0.30,
                rotation: vp.state.borrow().camera.orientation.inverse(),
            }
        };
        {
            let (vp, hovered, geometry, tr) = (
                viewport.clone(),
                cube.hovered.clone(),
                geometry.clone(),
                tr.clone(),
            );
            cube.area.set_draw_func(move |_, cr, w, h| {
                let g = geometry(f64::from(w), f64::from(h));
                let dark = vp.state.borrow().theme == Theme::Dark;
                draw(cr, &g, hovered.get(), dark, &*tr);
            });
        }
        let vp = viewport.clone();
        let area = cube.area.clone();
        viewport.connect_changed(move || area.queue_draw());

        let motion = gtk::EventControllerMotion::new();
        {
            let (hovered, area, geometry) =
                (cube.hovered.clone(), cube.area.clone(), geometry.clone());
            motion.connect_motion(move |_, x, y| {
                let g = geometry(f64::from(area.width()), f64::from(area.height()));
                let h = g.hit(x, y);
                if h != hovered.get() {
                    hovered.set(h);
                    area.queue_draw();
                }
            });
        }
        {
            let (hovered, area) = (cube.hovered.clone(), cube.area.clone());
            motion.connect_leave(move |_| {
                hovered.set(None);
                area.queue_draw();
            });
        }
        cube.area.add_controller(motion);

        let drag = gtk::GestureDrag::new();
        let start: Rc<RefCell<Option<(DragStart, bool)>>> = Rc::default();
        {
            let (start, vp) = (start.clone(), vp.clone());
            drag.connect_drag_begin(move |_, _, _| {
                *start.borrow_mut() = Some((vp.begin_orbit(), false));
            });
        }
        {
            let (start, vp) = (start.clone(), vp.clone());
            drag.connect_drag_update(move |_, dx, dy| {
                let mut s = start.borrow_mut();
                let Some((st, moving)) = s.as_mut() else {
                    return;
                };
                if !*moving && dx.hypot(dy) < 3.0 {
                    return;
                }
                *moving = true;
                let st = *st;
                drop(s);
                vp.update_orbit(&st, dx, dy);
            });
        }
        {
            let (start, vp, area, geometry) = (start, vp, cube.area.clone(), geometry);
            drag.connect_drag_end(move |g, dx, dy| {
                let Some((_, moving)) = start.borrow_mut().take() else {
                    return;
                };
                if moving {
                    return;
                }
                if let Some((x0, y0)) = g.start_point() {
                    let geo = geometry(f64::from(area.width()), f64::from(area.height()));
                    if let Some(view) = geo.hit(x0 + dx, y0 + dy) {
                        vp.go_to(view);
                    }
                }
            });
        }
        cube.area.add_controller(drag);
        let _ = glib::Propagation::Stop;
        cube
    }
}

fn draw(
    cr: &gtk::cairo::Context,
    g: &Geometry,
    hovered: Option<CubeView>,
    dark: bool,
    tr: &dyn Fn(&str) -> String,
) {
    let (fill, cell, edge, text, hover) = if dark {
        (
            (0.24, 0.24, 0.26, 0.92),
            (0.30, 0.30, 0.33, 0.92),
            (0.55, 0.56, 0.60, 1.0),
            (0.92, 0.92, 0.94),
            (0.21, 0.52, 0.89, 0.85),
        )
    } else {
        (
            (0.97, 0.97, 0.98, 0.92),
            (0.90, 0.91, 0.93, 0.92),
            (0.45, 0.47, 0.52, 1.0),
            (0.16, 0.17, 0.20),
            (0.21, 0.52, 0.89, 0.75),
        )
    };
    let mut visible: Vec<(f64, Face)> = faces()
        .into_iter()
        .map(|f| ((g.rotation * f.normal).z, f))
        .filter(|(d, _)| *d > 0.0)
        .collect();
    visible.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, f) in &visible {
        for i in [-1i8, 0, 1] {
            for j in [-1i8, 0, 1] {
                let (a0, a1) = span(i);
                let (b0, b1) = span(j);
                let corners = [(a0, b0), (a1, b0), (a1, b1), (a0, b1)];
                for (k, (a, b)) in corners.iter().enumerate() {
                    let (x, y) = g.screen(f.normal + f.a * *a + f.b * *b);
                    if k == 0 {
                        cr.move_to(x, y);
                    } else {
                        cr.line_to(x, y);
                    }
                }
                cr.close_path();
                let view = cube_view(f, i, j);
                let c = if view.is_some() && view == hovered {
                    hover
                } else if i == 0 && j == 0 {
                    fill
                } else {
                    cell
                };
                cr.set_source_rgba(c.0, c.1, c.2, c.3);
                let _ = cr.fill_preserve();
                cr.set_source_rgba(edge.0, edge.1, edge.2, 0.35);
                cr.set_line_width(0.6);
                let _ = cr.stroke();
            }
        }
        // Face outline.
        for (k, (a, b)) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .iter()
            .enumerate()
        {
            let (x, y) = g.screen(f.normal + f.a * *a + f.b * *b);
            if k == 0 {
                cr.move_to(x, y);
            } else {
                cr.line_to(x, y);
            }
        }
        cr.close_path();
        cr.set_source_rgba(edge.0, edge.1, edge.2, edge.3);
        cr.set_line_width(1.2);
        let _ = cr.stroke();
    }
    // Labels on faces that face the viewer enough to be readable.
    cr.select_font_face(
        "Sans",
        gtk::cairo::FontSlant::Normal,
        gtk::cairo::FontWeight::Bold,
    );
    cr.set_font_size(10.0);
    for (depth, f) in &visible {
        if *depth < 0.35 {
            continue;
        }
        let label = tr(f.label);
        let (x, y) = g.screen(f.normal);
        if let Ok(ext) = cr.text_extents(&label) {
            cr.set_source_rgba(text.0, text.1, text.2, depth.min(1.0));
            cr.move_to(
                x - ext.width() / 2.0 - ext.x_bearing(),
                y - ext.height() / 2.0 - ext.y_bearing(),
            );
            let _ = cr.show_text(&label);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_cell_maps_to_one_of_the_26_views() {
        let mut seen = std::collections::HashSet::new();
        for f in faces() {
            for i in [-1, 0, 1] {
                for j in [-1, 0, 1] {
                    seen.insert(cube_view(&f, i, j).expect("valid"));
                }
            }
        }
        assert_eq!(seen.len(), 26);
    }

    #[test]
    fn clicking_the_centre_of_the_front_face_seen_from_the_front_gives_front() {
        let g = Geometry {
            centre: (58.0, 58.0),
            scale: 35.0,
            rotation: CubeView::new(0, -1, 0).unwrap().orientation().inverse(),
        };
        assert_eq!(g.hit(58.0, 58.0), CubeView::new(0, -1, 0));
        // Top edge cell of the front face → Top Front.
        assert_eq!(g.hit(58.0, 58.0 - 32.0), CubeView::new(0, -1, 1));
        // Top-right corner → Top Front Right.
        assert_eq!(g.hit(58.0 + 32.0, 58.0 - 32.0), CubeView::new(1, -1, 1));
        assert_eq!(g.hit(2.0, 2.0), None);
    }
}
