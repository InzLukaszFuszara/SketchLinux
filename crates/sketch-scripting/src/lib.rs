// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! JSON-RPC 2.0 host for Ruby scripts and BDD steps.
//!
//! Transport: one JSON object per line over stdio (`sketchlinux --headless --rpc=stdio`).
//! Every public method is listed in [`PUBLIC_METHODS`]; the host records which of them were
//! called so CI can fail on API methods that no scenario exercises (ROADMAP §6.1).

use std::collections::BTreeSet;
use std::io::{BufRead, Write};

use glam::{DQuat, DVec3};
use serde_json::{Value, json};
use sketch_core::camera::{slerp, view_transition_ms};
use sketch_core::section::{plane_section, polyline_length};
use sketch_core::units::{format_length, parse_length};
use sketch_core::{Camera, CubeView, OrbitMode, Pov, Slab, SlabMode, TriMesh, Unit};
use sketch_doc::{DocError, Document, SetActivePlanePov};
use sketch_render::{
    Element, ElementKind, OffscreenRenderer, Pick, Region, Scene, SectionMode, Theme,
};

/// Translates an English message id into the given locale (`"en"`, `"pl"`).
pub type Translator = Box<dyn Fn(&str, &str) -> String + Send>;

/// Public API methods (meta methods `rpc.*` are excluded from coverage).
pub const PUBLIC_METHODS: &[&str] = &[
    "version",
    "reset",
    "document.state_hash",
    "document.undo",
    "document.redo",
    "plane.active",
    "plane.set_pov",
    "plane.set_pov_text",
    "units.parse",
    "units.format",
    "i18n.translate",
    "scene.load_sample",
    "camera.state",
    "camera.set_view",
    "camera.set_mode",
    "camera.drag",
    "camera.orbit_step",
    "camera.zoom",
    "camera.project",
    "camera.cube_views",
    "view.set_section",
    "view.set_style",
    "view.pick",
    "view.select",
    "view.section_style",
    "view.section_outline",
    "view.screenshot",
];

/// JSON-RPC error code for domain errors (invalid geometry, nothing to undo, …).
pub const DOMAIN_ERROR: i64 = -32001;

/// The RPC host: one document, one locale.
pub struct Host {
    document: Document,
    view: View,
    locale: String,
    translate: Translator,
    called: BTreeSet<String>,
}

impl Host {
    /// Creates a host with a fresh document.
    pub fn new(locale: &str, translate: Translator) -> Self {
        Self {
            document: Document::new(),
            view: View::default(),
            locale: locale.into(),
            translate,
            called: BTreeSet::new(),
        }
    }

    /// Handles one request object and returns the response (or `None` for notifications).
    pub fn handle(&mut self, request: &Value) -> Option<Value> {
        let id = request.get("id").cloned();
        let method = request
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let params = request.get("params").cloned().unwrap_or(Value::Null);
        if PUBLIC_METHODS.contains(&method) {
            self.called.insert(method.to_owned());
        }
        let result = self.dispatch(method, &params);
        let id = id?;
        Some(match result {
            Ok(value) => json!({"jsonrpc": "2.0", "id": id, "result": value}),
            Err(error) => json!({"jsonrpc": "2.0", "id": id, "error": error}),
        })
    }

    /// Serves requests line by line until the input ends or `rpc.shutdown` is called.
    pub fn serve(&mut self, input: impl BufRead, mut output: impl Write) -> std::io::Result<()> {
        for line in input.lines() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            let response = match serde_json::from_str::<Value>(&line) {
                Ok(request) => {
                    let shutdown = request.get("method") == Some(&json!("rpc.shutdown"));
                    let response = self.handle(&request);
                    if shutdown {
                        if let Some(r) = response {
                            writeln!(output, "{r}")?;
                            output.flush()?;
                        }
                        return Ok(());
                    }
                    response
                }
                Err(e) => Some(json!({"jsonrpc": "2.0", "id": null,
                    "error": {"code": -32700, "message": format!("Parse error: {e}")}})),
            };
            if let Some(r) = response {
                writeln!(output, "{r}")?;
                output.flush()?;
            }
        }
        Ok(())
    }

    fn dispatch(&mut self, method: &str, params: &Value) -> Result<Value, Value> {
        match method {
            "version" => Ok(json!({"version": env!("CARGO_PKG_VERSION"), "protocol": 1})),
            "reset" => {
                if let Some(locale) = params.get("locale").and_then(Value::as_str) {
                    self.locale = locale.into();
                }
                self.document = Document::new();
                let renderer = self.view.renderer.take();
                self.view = View {
                    renderer,
                    ..View::default()
                };
                Ok(json!({"locale": self.locale}))
            }
            "document.state_hash" => Ok(json!(self.document.state_hash())),
            "document.undo" => self
                .document
                .undo()
                .map(|()| json!(true))
                .map_err(|e| self.domain(&e)),
            "document.redo" => self
                .document
                .redo()
                .map(|()| json!(true))
                .map_err(|e| self.domain(&e)),
            "plane.active" => Ok(self.active_plane_json()),
            "plane.set_pov" => {
                let pov = parse_pov(params)
                    .ok_or_else(|| invalid_params("expected {\"pov\": [x, y, z]}"))?;
                self.document
                    .execute(Box::new(SetActivePlanePov::new(pov)))
                    .map_err(|e| self.domain(&e))?;
                Ok(self.active_plane_json())
            }
            "plane.set_pov_text" => {
                let text = params
                    .get("text")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let pov = Pov::parse(text).map_err(|e| self.message_error(&e.to_string()))?;
                self.document
                    .execute(Box::new(SetActivePlanePov::new(pov)))
                    .map_err(|e| self.domain(&e))?;
                Ok(self.active_plane_json())
            }
            "units.parse" => {
                let text = params
                    .get("text")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let unit = unit_param(params)?;
                parse_length(text, unit)
                    .map(|mm| json!(mm))
                    .map_err(|e| self.message_error(&e.to_string()))
            }
            "units.format" => {
                let mm = params
                    .get("mm")
                    .and_then(Value::as_f64)
                    .ok_or_else(|| invalid_params("mm required"))?;
                let unit = unit_param(params)?;
                let decimals = params.get("decimals").and_then(Value::as_u64).unwrap_or(2) as usize;
                let comma = params
                    .get("locale")
                    .and_then(Value::as_str)
                    .map_or(self.locale == "pl", |l| l == "pl");
                Ok(json!(format_length(mm, unit, decimals, comma)))
            }
            "i18n.translate" => {
                let id = params
                    .get("message_id")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                Ok(json!((self.translate)(&self.locale, id)))
            }
            m if m.starts_with("scene.") || m.starts_with("camera.") || m.starts_with("view.") => {
                self.view.dispatch(m, params)
            }
            "rpc.methods" => Ok(json!(PUBLIC_METHODS)),
            "rpc.coverage" => {
                let uncalled: Vec<&str> = PUBLIC_METHODS
                    .iter()
                    .copied()
                    .filter(|m| !self.called.contains(*m))
                    .collect();
                Ok(json!({"called": self.called, "uncalled": uncalled}))
            }
            "rpc.shutdown" => Ok(json!(true)),
            _ => Err(json!({"code": -32601, "message": format!("Method not found: {method}")})),
        }
    }

    fn message_error(&self, id: &str) -> Value {
        json!({"code": DOMAIN_ERROR, "message": (self.translate)(&self.locale, id),
               "data": {"message_id": id}})
    }

    fn domain(&self, error: &DocError) -> Value {
        let id = error.message_id();
        json!({"code": DOMAIN_ERROR, "message": (self.translate)(&self.locale, id),
               "data": {"message_id": id}})
    }

    fn active_plane_json(&self) -> Value {
        let plane = self.document.active_plane();
        let frame = plane.frame();
        let tilt = plane.pov.tilt().expect("valid plane");
        json!({
            "name": plane.name,
            "origin": plane.origin.to_array(),
            "pov": [plane.pov.x, plane.pov.y, plane.pov.z],
            "normal": frame.n.to_array(),
            "u": frame.u.to_array(),
            "w": frame.w.to_array(),
            "tilt": {
                "angle_deg": tilt.angle_deg,
                "rising_towards": tilt.rising_towards.map(|d| d.to_array()),
            },
        })
    }
}

/// Camera, sample object and section display state of the 3D view (ROADMAP §3.14–3.15).
struct View {
    mesh: TriMesh,
    camera: Camera,
    mode: SectionMode,
    slab_height: f64,
    slab_depth: f64,
    theme: Theme,
    horizon: bool,
    /// The desktop asks for reduced motion: view changes jump instead of slerping.
    reduced_motion: bool,
    selected: Vec<Element>,
    revision: u64,
    renderer: Option<OffscreenRenderer>,
}

impl Default for View {
    fn default() -> Self {
        let mut v = Self {
            mesh: TriMesh::default(),
            camera: Camera::default(),
            mode: SectionMode::Off,
            slab_height: 0.0,
            slab_depth: 16.0,
            theme: Theme::Light,
            horizon: true,
            reduced_motion: false,
            selected: Vec::new(),
            revision: 0,
            renderer: None,
        };
        v.load(TriMesh::sample_vase());
        v
    }
}

fn unit_param(params: &Value) -> Result<Unit, Value> {
    match params.get("unit").and_then(Value::as_str) {
        None => Ok(Unit::Millimetre),
        Some(s) => {
            Unit::from_symbol(s).ok_or_else(|| invalid_params("unknown unit (mm, cm, m, in, ft)"))
        }
    }
}

fn vec(v: &Value) -> Option<Vec<f64>> {
    v.as_array()?.iter().map(Value::as_f64).collect()
}

fn quat_json(q: DQuat) -> Value {
    json!([q.w, q.x, q.y, q.z])
}

fn viewport_param(p: &Value) -> Vec<f64> {
    p.get("viewport")
        .and_then(vec)
        .filter(|v| v.len() == 2 && v[0] >= 1.0 && v[1] >= 1.0)
        .unwrap_or(vec![800.0, 600.0])
}

fn pick_json(pick: Option<Pick>) -> Value {
    match pick {
        None => Value::Null,
        Some(p) => json!({
            "kind": p.element.kind.name(),
            "index": p.element.index,
            "point": p.point.to_array(),
        }),
    }
}

impl View {
    fn load(&mut self, mesh: TriMesh) {
        let (lo, hi) = mesh.bounds();
        let (c, r) = mesh.bounding_sphere();
        self.slab_height = (lo.z + hi.z) / 2.0;
        self.mesh = mesh;
        // Process-wide, so that a reset document never reuses a revision the shared renderer
        // still has cached for an earlier mesh.
        static REVISIONS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        self.revision = REVISIONS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.selected.clear();
        self.camera.zoom_extents(c, r);
    }

    fn renderer(&mut self) -> Result<&mut OffscreenRenderer, Value> {
        if self.renderer.is_none() {
            self.renderer =
                Some(OffscreenRenderer::new().map_err(|e| render_error(&e.to_string()))?);
        }
        Ok(self.renderer.as_mut().expect("created above"))
    }

    fn scene(&self) -> Scene<'_> {
        let mut scene = Scene::new(&self.mesh, &self.camera);
        scene.slab = self.slab();
        scene.mode = self.mode;
        scene.theme = self.theme;
        scene.horizon = self.horizon;
        scene.selected = &self.selected;
        scene.revision = self.revision;
        scene
    }

    /// Picks at a pixel with the renderer (ID buffer).
    fn pick(&mut self, x: f64, y: f64, vp: &[f64], radius: u32) -> Result<Option<Pick>, Value> {
        self.renderer()?;
        let renderer = self.renderer.take().expect("created");
        let mut renderer = renderer;
        let result = {
            let scene = self.scene();
            renderer.pick(&scene, vp[0] as u32, vp[1] as u32, x, y, radius)
        };
        self.renderer = Some(renderer);
        result.map_err(|e| render_error(&e.to_string()))
    }

    fn slab(&self) -> Option<Slab> {
        Slab::new(
            DVec3::new(0.0, 0.0, self.slab_height),
            Pov::FLOOR_PLAN,
            self.slab_depth,
            SlabMode::Centred,
        )
        .ok()
    }

    fn state(&self) -> Value {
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

    fn dispatch(&mut self, method: &str, p: &Value) -> Result<Value, Value> {
        let bad = |m: &str| invalid_params(m);
        match method {
            "scene.load_sample" => {
                let name = p.get("name").and_then(Value::as_str).unwrap_or("vase");
                let mesh = match name {
                    "vase" => TriMesh::sample_vase(),
                    "torus" => TriMesh::torus(40.0, 14.0, 64, 28),
                    "cylinder" => TriMesh::sample_cylinder(),
                    _ => return Err(bad("unknown sample (vase, torus, cylinder)")),
                };
                self.load(mesh);
                let (lo, hi) = self.mesh.bounds();
                Ok(
                    json!({"min": lo.to_array(), "max": hi.to_array(), "triangles": self.mesh.triangles.len()}),
                )
            }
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
                let vp = p
                    .get("viewport")
                    .and_then(vec)
                    .filter(|v| v.len() == 2)
                    .unwrap_or(vec![800.0, 600.0]);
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
                let vp = p
                    .get("viewport")
                    .and_then(vec)
                    .filter(|v| v.len() == 2)
                    .unwrap_or(vec![800.0, 600.0]);
                let (x, y) =
                    self.camera
                        .project(DVec3::new(point[0], point[1], point[2]), vp[0], vp[1]);
                Ok(json!([x, y]))
            }
            "view.set_section" => {
                if let Some(m) = p.get("mode").and_then(Value::as_str) {
                    self.mode = SectionMode::parse(m).ok_or_else(|| bad("unknown section mode"))?;
                }
                if let Some(h) = p.get("height").and_then(Value::as_f64) {
                    self.slab_height = h;
                }
                if let Some(d) = p.get("depth").and_then(Value::as_f64) {
                    self.slab_depth = d.max(0.0);
                }
                Ok(
                    json!({"mode": self.mode.name(), "height": self.slab_height, "depth": self.slab_depth}),
                )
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
                Ok(json!({
                    "theme": if self.theme == Theme::Dark { "dark" } else { "light" },
                    "horizon": self.horizon,
                    "reduced_motion": self.reduced_motion,
                    "background": self.theme.background_rgb8(),
                }))
            }
            "view.pick" => {
                let at = p
                    .get("at")
                    .and_then(vec)
                    .filter(|v| v.len() == 2)
                    .ok_or_else(|| bad("at [x, y] required"))?;
                let vp = viewport_param(p);
                let radius = p.get("radius").and_then(Value::as_u64).unwrap_or(6).min(64) as u32;
                Ok(pick_json(self.pick(at[0], at[1], &vp, radius)?))
            }
            "view.select" => {
                if let Some(list) = p.get("elements").and_then(Value::as_array) {
                    let mut selected = Vec::new();
                    for e in list {
                        let kind = e
                            .get("kind")
                            .and_then(Value::as_str)
                            .and_then(ElementKind::parse)
                            .ok_or_else(|| bad("kind must be vertex, edge, face or curve"))?;
                        let index = e
                            .get("index")
                            .and_then(Value::as_u64)
                            .ok_or_else(|| bad("index required"))?
                            as u32;
                        let count = match kind {
                            ElementKind::Vertex => self.mesh.positions.len(),
                            ElementKind::Edge => self.mesh.edges.len(),
                            ElementKind::Face => self.mesh.triangles.len(),
                            ElementKind::Curve => 0,
                        };
                        if index as usize >= count {
                            return Err(bad("no such element"));
                        }
                        selected.push(Element { kind, index });
                    }
                    selected.sort();
                    selected.dedup();
                    self.selected = selected;
                }
                Ok(json!(
                    self.selected
                        .iter()
                        .map(|e| json!({"kind": e.kind.name(), "index": e.index}))
                        .collect::<Vec<_>>()
                ))
            }
            "view.section_style" => {
                let region = match p.get("region").and_then(Value::as_str) {
                    Some("above") => Region::Above,
                    Some("inside") => Region::Inside,
                    Some("below") => Region::Below,
                    _ => return Err(bad("region must be above, inside or below")),
                };
                Ok(json!(self.mode.style(region).name()))
            }
            "view.section_outline" => {
                if self.mode == SectionMode::Off {
                    return Ok(json!([]));
                }
                let slab = self.slab().ok_or_else(|| bad("invalid slab"))?;
                let n = slab.frame.n;
                let o = n.dot(slab.frame.origin);
                let loops: Vec<Value> = [o + slab.depth / 2.0, o - slab.depth / 2.0]
                    .into_iter()
                    .flat_map(|off| plane_section(&self.mesh, n, off))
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
                let result = renderer.render(&self.scene(), w, h);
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

fn render_error(message: &str) -> Value {
    json!({"code": DOMAIN_ERROR, "message": message, "data": {"message_id": "Rendering failed"}})
}

fn parse_pov(params: &Value) -> Option<Pov> {
    let a = params.get("pov")?.as_array()?;
    if a.len() != 3 {
        return None;
    }
    Some(Pov::new(a[0].as_f64()?, a[1].as_f64()?, a[2].as_f64()?))
}

fn invalid_params(message: &str) -> Value {
    json!({"code": -32602, "message": message})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host() -> Host {
        Host::new(
            "en",
            Box::new(|locale, id| {
                if locale == "pl" && id == "The vector has zero length" {
                    "Wektor ma zerową długość".into()
                } else {
                    id.into()
                }
            }),
        )
    }

    #[test]
    fn set_pov_and_undo() {
        let mut h = host();
        let r = h.handle(&json!({"jsonrpc":"2.0","id":1,"method":"plane.set_pov","params":{"pov":[0,0,100]}})).unwrap();
        let n = r["result"]["normal"].as_array().unwrap();
        assert!((n[0].as_f64().unwrap() + std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-12);
        let r = h
            .handle(&json!({"jsonrpc":"2.0","id":2,"method":"document.undo"}))
            .unwrap();
        assert_eq!(r["result"], json!(true));
    }

    #[test]
    fn a_reset_document_never_reuses_the_renderer_cache_of_another_mesh() {
        // Regression: the reset view restarted its revisions at 1, so the cached silhouette
        // adjacency of the cylinder was used for the torus (index out of bounds).
        let mut h = host();
        let call = |h: &mut Host, id: u64, method: &str, params: Value| {
            h.handle(&json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}))
                .unwrap()
        };
        let mut id = 0;
        for sample in ["cylinder", "torus", "vase"] {
            id += 1;
            call(&mut h, id, "reset", json!({}));
            id += 1;
            call(&mut h, id, "scene.load_sample", json!({"name": sample}));
            id += 1;
            let path = std::env::temp_dir().join(format!("sketchlinux-reset-{sample}.png"));
            let r = call(
                &mut h,
                id,
                "view.screenshot",
                json!({"path": path, "width": 64, "height": 48}),
            );
            let _ = std::fs::remove_file(&path);
            if r["error"]["data"]["message_id"] == json!("Rendering failed") {
                return; // no Vulkan device on this machine
            }
            assert!(r.get("result").is_some(), "{r}");
        }
    }

    #[test]
    fn degenerate_pov_gives_localised_domain_error() {
        let mut h = host();
        h.handle(&json!({"jsonrpc":"2.0","id":1,"method":"reset","params":{"locale":"pl"}}));
        let r = h.handle(&json!({"jsonrpc":"2.0","id":2,"method":"plane.set_pov","params":{"pov":[-100,0,0]}})).unwrap();
        assert_eq!(r["error"]["code"], json!(DOMAIN_ERROR));
        assert_eq!(r["error"]["message"], json!("Wektor ma zerową długość"));
        assert_eq!(
            r["error"]["data"]["message_id"],
            json!("The vector has zero length")
        );
    }

    #[test]
    fn serve_reads_lines_and_reports_coverage() {
        let mut h = host();
        let input = b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"version\"}\n{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"rpc.coverage\"}\n";
        let mut out = Vec::new();
        h.serve(&input[..], &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert_eq!(text.lines().count(), 2);
        assert!(text.contains("\"called\":[\"version\"]"));
    }
}
