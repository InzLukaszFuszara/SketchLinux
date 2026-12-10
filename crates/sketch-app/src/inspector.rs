// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Inspector sidebar (ROADMAP §5.3): properties of the selection, the object, the view and the
//! active plane. Values are selectable text so that they can be copied.

use std::rc::Rc;

use adw::prelude::*;
use sketch_core::units::{format_length, format_number};
use sketch_core::{CubeView, OrbitMode};
use sketch_doc::Kind;
use sketch_doc::scene::PickedKind;
use sketch_render::{Element, ElementKind};

use crate::physics::Physics;
use crate::viewport::ViewState;

type Tr = Rc<dyn Fn(&str) -> String>;

/// One inspector instance (the sidebar and the narrow-layout sheet each have their own).
#[derive(Clone)]
pub struct Inspector {
    pub widget: gtk::ScrolledWindow,
    selection: adw::PreferencesGroup,
    selection_rows: Rc<std::cell::RefCell<Vec<adw::ActionRow>>>,
    rows: Rc<Vec<adw::ActionRow>>,
    physics: Physics,
    tr: Tr,
    comma: bool,
}

/// Indices into `rows`.
const OBJECT: usize = 0;
const COUNTS: usize = 1;
const PROJECTION: usize = 2;
const ORBIT: usize = 3;
const DIRECTION: usize = 4;
const PIVOT: usize = 5;
const DISTANCE: usize = 6;
const ORIENTATION: usize = 7;
const PLANE: usize = 8;

fn row(title: &str) -> adw::ActionRow {
    let r = adw::ActionRow::builder()
        .title(title)
        .subtitle_selectable(true)
        .css_classes(["property"])
        .build();
    r.set_subtitle_lines(3);
    r
}

impl Inspector {
    /// `physics` adds the selected object's MuJoCo tags after the object and the simulation
    /// settings at the end.
    pub fn new(tr: Tr, comma: bool, physics: Physics) -> Self {
        let t = |s: &str| tr(s);
        let page = adw::PreferencesPage::new();
        let selection = adw::PreferencesGroup::builder()
            .title(t("Selection"))
            .description(t(
                "Click an element in the view; Shift adds, Ctrl toggles, Esc clears",
            ))
            .build();
        let object = adw::PreferencesGroup::builder().title(t("Object")).build();
        let view = adw::PreferencesGroup::builder().title(t("View")).build();
        let plane = adw::PreferencesGroup::builder().title(t("Plane")).build();
        let titles = [
            ("Name", &object),
            ("Vertices, edges, faces", &object),
            ("Projection", &view),
            ("Orbit", &view),
            ("Direction", &view),
            ("Pivot", &view),
            ("Distance", &view),
            ("Orientation (quaternion)", &view),
            ("Position", &plane),
        ];
        let rows: Vec<adw::ActionRow> = titles
            .iter()
            .map(|(title, group)| {
                let r = row(&t(title));
                group.add(&r);
                r
            })
            .collect();
        page.add(&selection);
        page.add(&object);
        page.add(&physics.object);
        page.add(&view);
        page.add(&plane);
        page.add(&physics.simulation);
        let widget = gtk::ScrolledWindow::builder()
            .child(&page)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .build();
        widget.update_property(&[gtk::accessible::Property::Label(&t("Inspector"))]);
        Self {
            widget,
            selection,
            selection_rows: Rc::default(),
            rows: Rc::new(rows),
            physics,
            tr,
            comma,
        }
    }

    /// Shows the current state.
    pub fn update(&self, st: &ViewState) {
        let t = |s: &str| (self.tr)(s);
        let len = |mm: f64| format_length(mm, st.unit, 2, self.comma);
        let num = |v: f64, d: usize| format_number(v, d, self.comma);
        let point = |p: glam::DVec3| format!("{}; {}; {}", len(p.x), len(p.y), len(p.z));
        let set = |i: usize, text: &str| {
            if self.rows[i].subtitle().as_deref() != Some(text) {
                self.rows[i].set_subtitle(text);
            }
        };

        // Selection: one row per selected element (at most 8), plus a summary.
        for r in self.selection_rows.borrow_mut().drain(..) {
            self.selection.remove(&r);
        }
        let mesh = &st.doc_scene.mesh;
        let describe = |e: &Element| -> (String, String) {
            let i = e.index as usize;
            match e.kind {
                ElementKind::Vertex => (
                    format!("{} {}", t("Vertex"), e.index),
                    mesh.positions.get(i).map(|p| point(*p)).unwrap_or_default(),
                ),
                ElementKind::Edge => {
                    let text = mesh
                        .edges
                        .get(i)
                        .map(|[a, b]| {
                            let (a, b) = (mesh.positions[*a as usize], mesh.positions[*b as usize]);
                            format!("{}: {}", t("Length"), len((b - a).length()))
                        })
                        .unwrap_or_default();
                    (format!("{} {}", t("Edge"), e.index), text)
                }
                ElementKind::Face => {
                    // A face is drawn as triangles; describe the whole face a person sees.
                    let triangles = st.doc_scene.face_triangles(i);
                    let corners = |k: usize| mesh.triangles[k].map(|v| mesh.positions[v as usize]);
                    let area: f64 = triangles
                        .iter()
                        .map(|k| {
                            let [a, b, c] = corners(*k);
                            (b - a).cross(c - a).length() / 2.0
                        })
                        .sum();
                    let text = triangles
                        .first()
                        .map(|k| {
                            let [a, b, c] = corners(*k);
                            let nn = (b - a).cross(c - a).normalize_or_zero();
                            let factor = st.unit.mm_per_unit();
                            format!(
                                "{}: {} {}²\n{}: {}; {}; {}",
                                t("Area"),
                                num(area / (factor * factor), 2),
                                st.unit.symbol(),
                                t("Normal"),
                                num(nn.x, 3),
                                num(nn.y, 3),
                                num(nn.z, 3)
                            )
                        })
                        .unwrap_or_default();
                    let number = match st.doc_scene.element_at(PickedKind::Face, i) {
                        Some((sketch_doc::ElementRef::Face { f, .. }, _)) => f,
                        _ => e.index,
                    };
                    (format!("{} {}", t("Face"), number), text)
                }
                ElementKind::Curve => (format!("{} {}", t("Curve"), e.index), String::new()),
            }
        };
        let mut new_rows = Vec::new();
        // Selected objects are named, not described by their drawn faces.
        let doc = st.doc.state();
        let objects: Vec<sketch_doc::Id> = st
            .doc
            .selection
            .items()
            .iter()
            .map(|e| match e {
                sketch_doc::ElementRef::Object(id) => Some(*id),
                _ => None,
            })
            .collect::<Option<_>>()
            .unwrap_or_default();
        if !objects.is_empty() {
            for id in objects.iter().take(8) {
                let Some(o) = doc.objects.get(id) else {
                    continue;
                };
                let r = row(&o.name);
                if let Some(m) = doc.mesh(*id) {
                    r.set_subtitle(&format!("{}: {}", t("Faces"), m.faces.len()));
                }
                new_rows.push(r);
            }
            if objects.len() > 8 {
                new_rows.push(row(&format!("… +{}", objects.len() - 8)));
            }
        } else if st.selected.is_empty() {
            new_rows.push(row(&t("Nothing selected")));
        } else {
            // The triangles of one face are listed once, as that face.
            let mut seen = std::collections::HashSet::new();
            let shown: Vec<&Element> = st
                .selected
                .iter()
                .filter(|e| {
                    e.kind != ElementKind::Face
                        || seen.insert(
                            st.doc_scene
                                .face_triangles(e.index as usize)
                                .first()
                                .copied(),
                        )
                })
                .collect();
            for e in shown.iter().take(8) {
                let (title, subtitle) = describe(e);
                let r = row(&title);
                r.set_subtitle(&subtitle);
                new_rows.push(r);
            }
            if shown.len() > 8 {
                new_rows.push(row(&format!("… +{}", shown.len() - 8)));
            }
        }
        if let Some(h) = st.hovered {
            let (title, subtitle) = describe(&h);
            let r = row(&format!("{}: {title}", t("Under the pointer")));
            r.set_subtitle(&subtitle);
            r.add_css_class("dim-label");
            new_rows.push(r);
        }
        for r in &new_rows {
            self.selection.add(r);
        }
        *self.selection_rows.borrow_mut() = new_rows;

        let name = if st.is_empty() {
            t("Empty document")
        } else if st.name.is_empty() {
            t("Untitled")
        } else {
            st.name.clone()
        };
        set(OBJECT, &name);
        set(
            COUNTS,
            &format!(
                "{}, {}, {}",
                mesh.positions.len(),
                mesh.edges.len(),
                st.doc_scene.face_count()
            ),
        );
        let cam = &st.camera;
        set(
            PROJECTION,
            &t(if cam.orthographic {
                "Parallel"
            } else {
                "Perspective"
            }),
        );
        set(
            ORBIT,
            &t(match cam.mode {
                OrbitMode::Trackball => "Free trackball",
                OrbitMode::Turntable => "Turntable",
            }),
        );
        let (_, _, back) = cam.axes();
        let direction = CubeView::all()
            .into_iter()
            .find(|v| v.back().dot(back) > 1.0 - 1e-9)
            .map(|v| v.parts().iter().map(|p| t(p)).collect::<Vec<_>>().join(" "))
            .unwrap_or_else(|| t("Custom"));
        set(DIRECTION, &direction);
        set(PIVOT, &point(cam.pivot));
        set(DISTANCE, &len(cam.distance));
        let q = cam.orientation;
        set(
            ORIENTATION,
            &format!(
                "w {}  x {}  y {}  z {}",
                num(q.w, 4),
                num(q.x, 4),
                num(q.y, 4),
                num(q.z, 4)
            ),
        );
        let plane = st.doc.active_plane();
        let (o, a) = (plane.origin, plane.angles);
        let deg = |v: f64| sketch_core::units::format_angle(v, st.angle_unit, 2, self.comma);
        set(
            PLANE,
            &format!(
                "{}; {}; {} · {}; {}; {}",
                len(o.x),
                len(o.y),
                len(o.z),
                deg(a.x),
                deg(a.y),
                deg(a.z)
            ),
        );
        self.physics.update();
    }
}

/// Short text for the status bar: counts per kind of the selection (ROADMAP §3.4).
pub fn selection_summary(
    st: &ViewState,
    tr: &dyn Fn(&str) -> String,
    trn: &dyn Fn(&str, &str, u64) -> String,
) -> String {
    let counts = st.doc.selection.count_by_kind(st.doc.state());
    if counts.is_empty() {
        return tr("Nothing selected");
    }
    let mut parts = Vec::new();
    for (kind, one, many) in [
        (Kind::Vertex, "vertex", "vertices"),
        (Kind::Edge, "edge", "edges"),
        (Kind::Face, "face", "faces"),
        (Kind::Body, "body", "bodies"),
        (Kind::Group, "group", "groups"),
        (Kind::Instance, "component instance", "component instances"),
    ] {
        if let Some(&n) = counts.get(&kind) {
            parts.push(format!("{n} {}", trn(one, many, n as u64)));
        }
    }
    format!("{}: {}", tr("Selected"), parts.join(", "))
}
