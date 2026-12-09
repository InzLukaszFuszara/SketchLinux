// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The 3D view of the RPC host: camera, look, renderer and the drawable scene of the
//! document (rebuilt when the model changes).

use glam::{DQuat, DVec3};
use serde_json::{Value, json};
use sketch_core::camera::{slerp, view_transition_ms};
use sketch_core::section::{plane_section, polyline_length};
use sketch_core::{Camera, CubeView, OrbitMode, Slab};
use sketch_doc::{Document, ElementRef, Section};
use sketch_render::{
    Element, ElementKind, OffscreenRenderer, Pick, Scene, SectionMode, SoftOverlay, Theme,
};

use crate::{DOMAIN_ERROR, invalid_params};

/// Camera, look and drawable scene of the 3D view (ROADMAP §3.14–3.15).
pub(crate) struct View {
    pub(crate) camera: Camera,
    theme: Theme,
    horizon: bool,
    /// The desktop asks for reduced motion: view changes jump instead of slerping.
    reduced_motion: bool,
    pub(crate) scene: sketch_doc::Scene,
    model_revision: Option<u64>,
    /// The editing path the scene was built for (ROADMAP §7 M3.12).
    editing: Vec<sketch_doc::Id>,
    /// Triangles outside the open context.
    dimmed: Vec<u32>,
    revision: u64,
    section: Section,
    /// The section slab, on the active plane.
    section_slab: Option<Slab>,
    /// The active section plane, which cuts the view while no section mode is on.
    section_plane: Option<sketch_doc::SectionPlane>,
    selected: Vec<Element>,
    /// The active sketch plane, drawn with its own grid.
    plane: Option<sketch_core::Frame>,
    /// Drawn size of the active plane (`None`: sized to the model).
    plane_size: Option<glam::DVec2>,
    plane_grid: bool,
    gizmo: bool,
    /// Soft selection of the document and the weighted points of the selection's bodies.
    soft: Option<sketch_doc::SoftSelection>,
    /// The soft selection's falloff frame (its centre, the active plane's axes).
    soft_frame: Option<sketch_core::Frame>,
    soft_points: Vec<(DVec3, f64)>,
    /// Draw the soft selection's heat map and radius rings.
    heat_map: bool,
    /// A previewed transform (world), not applied to the document.
    pub(crate) preview: Option<glam::DAffine3>,
    /// The see-through items of the last sync.
    pub(crate) see_through: sketch_doc::overlay::SeeThrough,
    elsewhere: Vec<DVec3>,
    moves: Vec<(DVec3, DVec3, f64)>,
    pub(crate) renderer: Option<OffscreenRenderer>,
}

impl Default for View {
    fn default() -> Self {
        Self {
            camera: Camera::default(),
            theme: Theme::Light,
            horizon: true,
            reduced_motion: false,
            scene: sketch_doc::Scene::default(),
            model_revision: None,
            editing: Vec::new(),
            dimmed: Vec::new(),
            revision: 0,
            section: Section::default(),
            section_slab: None,
            section_plane: None,
            selected: Vec::new(),
            plane: None,
            plane_size: None,
            plane_grid: true,
            gizmo: false,
            soft: None,
            soft_frame: None,
            soft_points: Vec::new(),
            heat_map: true,
            preview: None,
            see_through: sketch_doc::overlay::SeeThrough::default(),
            elsewhere: Vec::new(),
            moves: Vec::new(),
            renderer: None,
        }
    }
}

pub(crate) fn vec(v: &Value) -> Option<Vec<f64>> {
    v.as_array()?.iter().map(Value::as_f64).collect()
}

fn quat_json(q: DQuat) -> Value {
    json!([q.w, q.x, q.y, q.z])
}

pub(crate) fn viewport_param(p: &Value) -> Vec<f64> {
    p.get("viewport")
        .and_then(vec)
        .filter(|v| v.len() == 2 && v[0] >= 1.0 && v[1] >= 1.0)
        .unwrap_or(vec![800.0, 600.0])
}

pub(crate) fn render_error(message: &str) -> Value {
    json!({"code": DOMAIN_ERROR, "message": message, "data": {"message_id": "Rendering failed"}})
}

impl View {
    /// Rebuilds the scene after model changes and refreshes the highlight.
    pub(crate) fn sync(&mut self, doc: &Document) {
        if self.model_revision != Some(doc.model_revision()) || self.editing != doc.editing() {
            // A previewed move belongs to the model it was started on.
            self.preview = None;
            self.scene = sketch_doc::Scene::build(doc.state(), doc.editing());
            self.editing = doc.editing().to_vec();
            self.dimmed = self.scene.dimmed();
            self.model_revision = Some(doc.model_revision());
            // Process-wide, so that a reset document never reuses a revision the shared
            // renderer still has cached for an earlier mesh.
            static REVISIONS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
            self.revision = REVISIONS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        self.section = doc.state().section.clone();
        self.section_slab = doc.state().section_slab();
        let st = doc.state();
        self.section_plane = st
            .active_section_plane
            .and_then(|id| st.section_planes.get(&id))
            .cloned();
        self.plane = Some(doc.active_plane().frame());
        self.plane_size = doc.active_plane().size;
        self.soft = doc.state().soft.clone();
        self.soft_frame = doc.state().soft_frame();
        self.soft_points = if self.soft.is_some() {
            let items: Vec<_> = doc.selection.items().iter().copied().collect();
            let bodies = (!items.is_empty()).then(|| doc.state().bodies_of(&items));
            doc.state()
                .soft_points(bodies.as_ref())
                .into_iter()
                .map(|(_, p, w)| (p, w))
                .collect()
        } else {
            Vec::new()
        };
        let (tri, ver, edg) = self.scene.highlight(doc.selection.items());
        self.selected = tri
            .into_iter()
            .map(|index| Element {
                kind: ElementKind::Face,
                index,
            })
            .chain(ver.into_iter().map(|index| Element {
                kind: ElementKind::Vertex,
                index,
            }))
            .chain(edg.into_iter().map(|index| Element {
                kind: ElementKind::Edge,
                index,
            }))
            .collect();
        // See-through items (ROADMAP §3.15 *Rules*): while the slab is in use (a section is
        // shown or the selection was built with slab picks), selected vertices outside it get
        // the "selected elsewhere" marker instead of the plain one.
        let slab = sketch_doc::overlay::slab_in_use(doc.state(), &doc.selection);
        self.see_through = sketch_doc::overlay::see_through(
            doc.state(),
            &doc.selection,
            slab.as_ref(),
            self.preview,
        );
        if let Some(slab) = slab {
            let positions = &self.scene.mesh.positions;
            self.selected.retain(|e| {
                e.kind != ElementKind::Vertex
                    || positions
                        .get(e.index as usize)
                        .is_none_or(|p| slab.contains(*p))
            });
        }
        self.elsewhere = self.see_through.elsewhere.iter().map(|m| m.point).collect();
        self.moves = if self.preview.is_some() {
            self.see_through
                .affected
                .iter()
                .map(|m| (m.point, m.moved, m.weight))
                .collect()
        } else {
            Vec::new()
        };
    }

    /// Frames the whole scene.
    pub(crate) fn zoom_extents(&mut self) {
        if !self.scene.mesh.positions.is_empty() {
            let (c, r) = self.scene.mesh.bounding_sphere();
            self.camera.zoom_extents(c, r);
        }
    }

    pub(crate) fn renderer(&mut self) -> Result<&mut OffscreenRenderer, Value> {
        if self.renderer.is_none() {
            self.renderer =
                Some(OffscreenRenderer::new().map_err(|e| render_error(&e.to_string()))?);
        }
        Ok(self.renderer.as_mut().expect("created above"))
    }

    fn mode(&self) -> SectionMode {
        SectionMode::effective(&self.section.mode, self.section.isolate)
    }

    fn render_scene(&self) -> Scene<'_> {
        let mut scene = Scene::new(&self.scene.mesh, &self.camera);
        let (slab, mode) = self.cut();
        scene.slab = slab;
        scene.mode = mode;
        scene.theme = self.theme;
        scene.horizon = self.horizon;
        scene.selected = &self.selected;
        scene.dimmed = &self.dimmed;
        scene.revision = self.revision;
        scene.plane = self.plane;
        scene.plane_size = self.plane_size;
        scene.plane_grid = self.plane_grid;
        scene.gizmo = self.gizmo;
        scene.see_through = sketch_render::SeeThroughOverlay {
            elsewhere: &self.elsewhere,
            moves: &self.moves,
            ghosts: &self.see_through.ghosts,
        };
        scene.soft = self.soft.as_ref().filter(|_| self.heat_map).and_then(|s| {
            Some(SoftOverlay {
                points: &self.soft_points,
                frame: self.soft_frame?,
                radii: [s.r_in, s.r_out],
                axes: s.radii,
                section: (self.mode() != SectionMode::Off)
                    .then_some(self.plane)
                    .flatten()
                    .map(|plane| plane.origin),
            })
        });
        scene
    }

    /// Picks at a pixel with the renderer (ID buffer).
    pub(crate) fn pick(
        &mut self,
        x: f64,
        y: f64,
        vp: &[f64],
        radius: u32,
    ) -> Result<Option<Pick>, Value> {
        self.renderer()?;
        let mut renderer = self.renderer.take().expect("created");
        let result = {
            let scene = self.render_scene();
            renderer.pick(&scene, vp[0] as u32, vp[1] as u32, x, y, radius)
        };
        self.renderer = Some(renderer);
        result.map_err(|e| render_error(&e.to_string()))
    }

    /// The stable element and object of a GPU pick.
    pub(crate) fn element_of(&self, pick: &Pick) -> Option<(ElementRef, sketch_doc::Id)> {
        self.scene
            .element_at(picked_kind(pick.element.kind)?, pick.element.index as usize)
    }

    /// Whether a GPU pick lies inside the open group or component.
    pub(crate) fn is_inside(&self, pick: &Pick) -> bool {
        picked_kind(pick.element.kind)
            .is_some_and(|k| self.scene.is_inside(k, pick.element.index as usize))
    }

    fn slab(&self) -> Option<Slab> {
        self.section_slab
    }

    /// What cuts the view: the section display, or else the active section plane: the slab
    /// it was made with, both sides of it, with only its contents (*Cut* for a plane without
    /// a depth: everything in front of it is removed and the cut is capped).
    fn cut(&self) -> (Option<Slab>, SectionMode) {
        match (self.mode(), &self.section_plane) {
            (SectionMode::Off, Some(plane)) => match plane.view() {
                Some((slab, true)) => (Some(slab), SectionMode::Slab),
                view => (view.map(|v| v.0), SectionMode::Cut),
            },
            (mode, _) => (self.slab(), mode),
        }
    }

    pub(crate) fn state(&self) -> Value {
        let (right, up, back) = self.camera.axes();
        json!({
            "orientation": quat_json(self.camera.orientation),
            "pivot": self.camera.pivot.to_array(),
            "distance": self.camera.distance,
            "mode": match self.camera.mode { OrbitMode::Trackball => "trackball", OrbitMode::Turntable => "turntable" },
            "right": right.to_array(), "up": up.to_array(), "back": back.to_array(),
            "fov_y_deg": self.camera.fov_y_deg, "orthographic": self.camera.orthographic,
        })
    }

    /// Turns the camera towards `orientation` (at `progress` of the animation) and centres
    /// `pivot`; returns the state with the transition time.
    pub(crate) fn look_at(&mut self, orientation: DQuat, pivot: DVec3, progress: f64) -> Value {
        self.camera.orientation = slerp(self.camera.orientation, orientation, progress);
        self.camera.pivot = self.camera.pivot.lerp(pivot, progress);
        let mut state = self.state();
        state["transition_ms"] = json!(view_transition_ms(self.reduced_motion));
        state
    }

    pub(crate) fn dispatch(&mut self, method: &str, p: &Value) -> Result<Value, Value> {
        let bad = |m: &str| invalid_params(m);
        match method {
            "camera.state" => Ok(self.state()),
            "camera.set_view" => {
                let name = p.get("view").and_then(Value::as_str).unwrap_or_default();
                let view = CubeView::parse(name)
                    .ok_or_else(|| bad("unknown view (e.g. Front, Top, Iso, Top Front Right)"))?;
                // `progress` < 1 returns the animation state the UI shows at that moment.
                let t = p
                    .get("progress")
                    .and_then(Value::as_f64)
                    .unwrap_or(1.0)
                    .clamp(0.0, 1.0);
                self.camera.orientation = slerp(self.camera.orientation, view.orientation(), t);
                let mut state = self.state();
                state["transition_ms"] = json!(view_transition_ms(self.reduced_motion));
                Ok(state)
            }
            "camera.cube_views" => Ok(json!(
                CubeView::all()
                    .into_iter()
                    .map(|v| json!({"name": v.name(), "direction": [v.x, v.y, v.z]}))
                    .collect::<Vec<_>>()
            )),
            "camera.set_mode" => {
                self.camera.mode = match p.get("mode").and_then(Value::as_str) {
                    Some("turntable") => OrbitMode::Turntable,
                    Some("trackball") => OrbitMode::Trackball,
                    _ => return Err(bad("mode must be trackball or turntable")),
                };
                if self.camera.mode == OrbitMode::Turntable {
                    self.camera.level_horizon();
                }
                Ok(self.state())
            }
            "camera.drag" => {
                let vp = viewport_param(p);
                let points: Vec<Vec<f64>> = p
                    .get("path")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(vec).collect())
                    .unwrap_or_default();
                if points.len() < 2 || points.iter().any(|q| q.len() != 2) {
                    return Err(bad("path must hold at least two [x, y] points"));
                }
                // `about: "cursor"` orbits about the surface point under the press point
                // ([MATH-14.7]); elsewhere (background) about the pivot.
                let about_cursor = match p.get("about").and_then(Value::as_str) {
                    None | Some("pivot") => false,
                    Some("cursor") => true,
                    Some(_) => return Err(bad("about must be pivot or cursor")),
                };
                let (x0, y0) = (points[0][0], points[0][1]);
                let centre = if about_cursor {
                    self.pick(x0, y0, &vp, 0)?.map(|hit| hit.point)
                } else {
                    None
                };
                let start = match centre {
                    Some(c) => self.camera.begin_drag_about(x0, y0, vp[0], vp[1], c),
                    None => self.camera.begin_drag(x0, y0, vp[0], vp[1]),
                };
                for q in &points[1..] {
                    self.camera.update_drag(&start, q[0], q[1], vp[0], vp[1]);
                }
                let mut state = self.state();
                state["orbit_centre"] = centre.map_or(Value::Null, |c| json!(c.to_array()));
                Ok(state)
            }
            "camera.orbit_step" => {
                let horizontal = p.get("horizontal").and_then(Value::as_bool).unwrap_or(true);
                let degrees = p.get("degrees").and_then(Value::as_f64).unwrap_or(15.0);
                self.camera.orbit_step(horizontal, degrees);
                Ok(self.state())
            }
            "camera.zoom" => {
                let factor = p
                    .get("factor")
                    .and_then(Value::as_f64)
                    .ok_or_else(|| bad("factor required"))?;
                let vp = viewport_param(p);
                let at = p
                    .get("at")
                    .and_then(vec)
                    .filter(|v| v.len() == 2)
                    .unwrap_or(vec![vp[0] / 2.0, vp[1] / 2.0]);
                self.camera.zoom_at(factor, at[0], at[1], vp[0], vp[1]);
                Ok(self.state())
            }
            "camera.project" => {
                let point = p
                    .get("point")
                    .and_then(vec)
                    .filter(|v| v.len() == 3)
                    .ok_or_else(|| bad("point [x, y, z] required"))?;
                let vp = viewport_param(p);
                let (x, y) =
                    self.camera
                        .project(DVec3::new(point[0], point[1], point[2]), vp[0], vp[1]);
                Ok(json!([x, y]))
            }
            "view.set_style" => {
                match p.get("theme").and_then(Value::as_str) {
                    None => {}
                    Some("light") => self.theme = Theme::Light,
                    Some("dark") => self.theme = Theme::Dark,
                    Some(_) => return Err(bad("theme must be light or dark")),
                }
                if let Some(h) = p.get("horizon").and_then(Value::as_bool) {
                    self.horizon = h;
                }
                if let Some(r) = p.get("reduced_motion").and_then(Value::as_bool) {
                    self.reduced_motion = r;
                }
                if let Some(g) = p.get("plane_grid").and_then(Value::as_bool) {
                    self.plane_grid = g;
                }
                if let Some(g) = p.get("gizmo").and_then(Value::as_bool) {
                    self.gizmo = g;
                }
                if let Some(h) = p.get("heat_map").and_then(Value::as_bool) {
                    self.heat_map = h;
                }
                Ok(json!({
                    "theme": if self.theme == Theme::Dark { "dark" } else { "light" },
                    "horizon": self.horizon,
                    "reduced_motion": self.reduced_motion,
                    "plane_grid": self.plane_grid,
                    "gizmo": self.gizmo,
                    "heat_map": self.heat_map,
                    "background": self.theme.background_rgb8(),
                }))
            }
            "view.section_style" => {
                let region = match p.get("region").and_then(Value::as_str) {
                    Some("above") => sketch_render::Region::Above,
                    Some("inside") => sketch_render::Region::Inside,
                    Some("below") => sketch_render::Region::Below,
                    _ => return Err(bad("region must be above, inside or below")),
                };
                Ok(json!(self.cut().1.style(region).name()))
            }
            "view.section_outline_length" => {
                // Total outline length from the compute shader the renderer draws with and from
                // the CPU reference ([MATH-15.1]); they must agree within 0.5 %.
                let slab = self.slab().ok_or_else(|| bad("invalid slab"))?;
                let n = slab.frame.n;
                let o = n.dot(slab.frame.origin);
                let (lo, hi) = slab.range();
                let cpu: f64 = [o + hi, o + lo]
                    .into_iter()
                    .flat_map(|off| plane_section(&self.scene.mesh, n, off))
                    .map(|poly| polyline_length(&poly))
                    .sum();
                self.renderer()?;
                let revision = self.revision;
                let mesh = &self.scene.mesh;
                let renderer = self.renderer.as_mut().expect("created above");
                let segments = renderer
                    .section_outline(mesh, revision, &slab)
                    .map_err(|e| render_error(&e.to_string()))?;
                let gpu: f64 = segments.iter().map(|[a, b]| a.distance(*b)).sum();
                Ok(json!({"cpu": cpu, "gpu": gpu, "segments": segments.len()}))
            }
            "view.section_outline" => {
                if self.mode() == SectionMode::Off {
                    return Ok(json!([]));
                }
                let slab = self.slab().ok_or_else(|| bad("invalid slab"))?;
                let n = slab.frame.n;
                let o = n.dot(slab.frame.origin);
                let (lo, hi) = slab.range();
                let loops: Vec<Value> = [o + hi, o + lo]
                    .into_iter()
                    .flat_map(|off| plane_section(&self.scene.mesh, n, off))
                    .map(|poly| {
                        let closed = poly.len() > 2 && poly.first() == poly.last();
                        json!({"closed": closed, "length": polyline_length(&poly), "points": poly.len()})
                    })
                    .collect();
                Ok(json!(loops))
            }
            "view.screenshot" => {
                let path = p
                    .get("path")
                    .and_then(Value::as_str)
                    .ok_or_else(|| bad("path required"))?;
                let w = p.get("width").and_then(Value::as_u64).unwrap_or(800) as u32;
                let h = p.get("height").and_then(Value::as_u64).unwrap_or(600) as u32;
                self.renderer()?;
                let mut renderer = self.renderer.take().expect("created");
                let result = renderer.render(&self.render_scene(), w, h);
                let device = renderer.device_name.clone();
                self.renderer = Some(renderer);
                let img = result.map_err(|e| render_error(&e.to_string()))?;
                img.write_png(std::path::Path::new(path))
                    .map_err(|e| render_error(&e.to_string()))?;
                Ok(
                    json!({"path": path, "width": img.width, "height": img.height,
                          "coverage": img.coverage_not(self.theme.background_rgb8(), 6), "device": device}),
                )
            }
            _ => Err(json!({"code": -32601, "message": format!("Method not found: {method}")})),
        }
    }
}

/// The document's name for a renderer element kind (curves are not document elements yet).
pub(crate) fn picked_kind(kind: ElementKind) -> Option<sketch_doc::PickedKind> {
    match kind {
        ElementKind::Face => Some(sketch_doc::PickedKind::Face),
        ElementKind::Vertex => Some(sketch_doc::PickedKind::Vertex),
        ElementKind::Edge => Some(sketch_doc::PickedKind::Edge),
        ElementKind::Curve => None,
    }
}
