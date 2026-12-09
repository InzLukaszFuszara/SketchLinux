// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! JSON-RPC 2.0 host for Ruby scripts and BDD steps.
//!
//! Transport: one JSON object per line over stdio (`sketchlinux --headless --rpc=stdio`).
//! Every public method is listed in [`PUBLIC_METHODS`]; the host records which of them were
//! called so CI can fail on API methods that no scenario exercises (ROADMAP §6.1).
//!
//! Elements are addressed by stable ids (`docs/building.md`, *Element references*):
//! `{"face": {"body": 101, "f": 3}}`, `{"edge": {"body": 101, "a": 1, "b": 2}}`,
//! `{"vertex": {"body": 101, "v": 0}}`, `{"object": 101}`, `{"tag": 105}`, `{"set": 106}`.

mod view;

use std::collections::BTreeSet;
use std::io::{BufRead, Write};
use std::path::Path;
use std::sync::Arc;

use glam::{DAffine3, DVec3};
use serde_json::{Value, json};
use sketch_core::camera::look_at_plane_from;
use sketch_core::construction::{GizmoChange, GizmoHandle, gizmo_drag};
use sketch_core::units::{format_length, parse_length, parse_length_or_percent};
use sketch_core::{Pov, PovEntry, PovParseError, Unit};
use sketch_doc::file::{self, FileError};
use sketch_doc::{
    Construction, Distance, DocError, Document, DocumentState, EditReport, ElementRef, Filter,
    FrameSource, Id, Input, Kind, ObjectKind, Operation, Operator, PickMethod, PolyMesh, Section,
    SelectionError, SetRecipe, SoftSelection, ToolFrame,
};

use crate::view::{View, vec, viewport_param};

/// Translates an English message id into the given locale (`"en"`, `"pl"`).
pub type Translator = Box<dyn Fn(&str, &str) -> String + Send>;

/// Public API methods (meta methods `rpc.*` are excluded from coverage).
pub const PUBLIC_METHODS: &[&str] = &[
    "version",
    "reset",
    "document.state_hash",
    "document.info",
    "document.objects",
    "document.find",
    "document.query",
    "document.mesh",
    "editing.open",
    "editing.close",
    "editing.get",
    "mjcf.get",
    "mjcf.set",
    "mjcf.model",
    "mjcf.set_model",
    "mjcf.export",
    "document.undo",
    "document.redo",
    "document.undo_stack",
    "document.set_units",
    "document.set_pov_scale",
    "document.add_box",
    "document.move",
    "document.end_drag",
    "document.delete",
    "document.split_edge",
    "document.merge_vertices",
    "document.rename",
    "document.group",
    "document.ungroup",
    "document.save",
    "document.open",
    "document.migrate",
    "document.autosaves",
    "document.recover",
    "component.make",
    "component.place",
    "component.instances",
    "component.make_unique",
    "library.list",
    "library.folders",
    "library.add_folder",
    "library.remove_folder",
    "library.insert",
    "tag.create",
    "tag.list",
    "tag.assign",
    "tag.set_visible",
    "tag.set_locked",
    "timeline.features",
    "timeline.rollback_to",
    "timeline.suppress",
    "timeline.edit",
    "timeline.delete",
    "timeline.set_parametric",
    "selection.get",
    "selection.pick",
    "selection.region",
    "selection.query",
    "selection.slab",
    "selection.clear",
    "selection.set_filter",
    "selection.set_sticky",
    "selection.set_scope",
    "selection.history",
    "selection.undo_step",
    "selection.redo_step",
    "selection.edit_step",
    "selection.set_soft",
    "selection.soft",
    "selection.soft_weights",
    "selection.clear_soft",
    "set.create",
    "set.list",
    "set.elements",
    "set.apply",
    "set.delete",
    "plane.active",
    "plane.list",
    "plane.get",
    "plane.add",
    "plane.set_active",
    "plane.set_origin",
    "plane.set_scale",
    "plane.set_size",
    "plane.scale_presets",
    "plane.set_pov",
    "plane.set_angles",
    "plane.set_origin_percent",
    "plane.set_pov_text",
    "plane.pick_origin",
    "plane.save_as",
    "plane.drag_gizmo",
    "plane.nudge",
    "plane.construct",
    "plane.set_construction",
    "pov.parse",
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
    "camera.look_at_plane",
    "view.set_section",
    "view.slice_through",
    "view.slab",
    "view.set_style",
    "view.set_tool",
    "view.pick",
    "view.select",
    "view.section_style",
    "view.section_outline",
    "view.section_outline_length",
    "view.screenshot",
    "view.preview_move",
    "view.see_through",
    "section_plane.add",
    "section_plane.list",
    "section_plane.series",
    "section_plane.edit",
    "section_plane.set_active",
    "section_plane.remove",
    "section_plane.outline",
    "section_plane.export_svg",
    "tool_frame.get",
    "tool_frame.set",
    "tool_frame.input",
    "tool_frame.to_world",
    "tool_frame.to_local",
    "transform.move",
    "transform.rotate",
    "transform.scale",
    "transform.mirror",
    "transform.array",
    "transform.gizmo",
    "transform.drag_gizmo",
];

/// JSON-RPC error code for domain errors (invalid geometry, nothing to undo, …).
pub const DOMAIN_ERROR: i64 = -32001;

/// The RPC host: one document, one locale.
pub struct Host {
    document: Document,
    path: Option<String>,
    tool: String,
    autosave_key: String,
    autosave_every: u64,
    autosaved_at: u64,
    view: View,
    locale: String,
    translate: Translator,
    called: BTreeSet<String>,
    /// What the last clicked plane origin snapped to (vertex, face or plane).
    last_snap: &'static str,
    /// The user's component library folders (ROADMAP §7 M2).
    library_folders: Vec<std::path::PathBuf>,
}

pub(crate) fn invalid_params(message: &str) -> Value {
    json!({"code": -32602, "message": message})
}

fn param<T: serde::de::DeserializeOwned>(p: &Value, key: &str) -> Result<T, Value> {
    let v = p.get(key).cloned().unwrap_or(Value::Null);
    serde_json::from_value(v).map_err(|e| invalid_params(&format!("{key}: {e}")))
}

fn opt_param<T: serde::de::DeserializeOwned>(p: &Value, key: &str) -> Result<Option<T>, Value> {
    match p.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(_) => param(p, key).map(Some),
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

fn vec3(p: &Value, key: &str) -> Result<DVec3, Value> {
    p.get(key)
        .and_then(vec)
        .filter(|v| v.len() == 3)
        .map(|v| DVec3::new(v[0], v[1], v[2]))
        .ok_or_else(|| invalid_params(&format!("{key} [x, y, z] required")))
}

fn operator_param(p: &Value) -> Result<Option<Operator>, Value> {
    match p.get("operator").and_then(Value::as_str) {
        None => Ok(None),
        Some(s) => Operator::parse(s).map(Some).ok_or_else(|| {
            invalid_params("operator must be replace, add, subtract, toggle or intersect")
        }),
    }
}

fn vec3_param(params: &Value, key: &str) -> Option<DVec3> {
    let v = vec(params.get(key)?)?;
    (v.len() == 3).then(|| DVec3::new(v[0], v[1], v[2]))
}

/// A construction input: `[x, y, z]`, a text such as `"0; 0; 3 m"`, or an element
/// (`{"vertex": {"body": 101, "v": 3}}`, `{"face": …}`, `{"edge": …}`, `{"plane": 1}`).
fn construction_input(v: &Value, unit: Unit) -> Result<Input, Value> {
    if let Some(a) = vec(v).filter(|a| a.len() == 3) {
        return Ok(Input::Point(DVec3::new(a[0], a[1], a[2])));
    }
    if let Some(text) = v.as_str() {
        return sketch_core::pov::parse_point(text, unit)
            .map(Input::Point)
            .ok_or_else(|| invalid_params("a point needs three lengths, e.g. \"0; 0; 3 m\""));
    }
    serde_json::from_value(v.clone()).map_err(|e| invalid_params(&format!("input: {e}")))
}

/// A construction given as `{"kind": "three_points", "points": [...]}`, `{"kind": "tangent",
/// "face": …, "point": …}`, `{"kind": "angle_to_edge", "edge": …, "angle": 30}`,
/// `{"kind": "mid_plane", "a": …, "b": …}` or `{"kind": "offset", "base": …, "distance": 50 |
/// "50 %" | "2 m"}`.
fn construction_param(p: &Value, unit: Unit) -> Result<Construction, Value> {
    let c = p
        .get("construction")
        .ok_or_else(|| invalid_params("construction required"))?;
    let input = |key: &str| {
        construction_input(
            c.get(key)
                .ok_or_else(|| invalid_params(&format!("{key} required")))?,
            unit,
        )
    };
    let kind = c.get("kind").and_then(Value::as_str).unwrap_or_default();
    Ok(match kind {
        "three_points" => {
            let pts = c
                .get("points")
                .and_then(Value::as_array)
                .filter(|a| a.len() == 3)
                .ok_or_else(|| invalid_params("points: three inputs required"))?;
            Construction::ThreePoints {
                points: [
                    construction_input(&pts[0], unit)?,
                    construction_input(&pts[1], unit)?,
                    construction_input(&pts[2], unit)?,
                ],
            }
        }
        "tangent" => Construction::Tangent {
            face: input("face")?,
            point: input("point")?,
        },
        "angle_to_edge" => Construction::AngleToEdge {
            edge: input("edge")?,
            angle: c
                .get("angle")
                .and_then(Value::as_f64)
                .ok_or_else(|| invalid_params("angle (degrees) required"))?,
        },
        "mid_plane" => Construction::MidPlane {
            a: input("a")?,
            b: input("b")?,
        },
        "offset" => Construction::Offset {
            base: input("base")?,
            distance: match c.get("distance") {
                Some(Value::Number(n)) => Distance::Mm(n.as_f64().unwrap_or(f64::NAN)),
                Some(Value::String(t)) => distance_text(t, unit)?,
                _ => return Err(invalid_params("distance required")),
            },
        },
        _ => {
            return Err(invalid_params(
                "kind must be three_points, tangent, angle_to_edge, mid_plane or offset",
            ));
        }
    })
}

/// A distance typed as a length (`"2 m"`) or a percent of the scale of 100 % (`"50 %"`).
fn distance_text(text: &str, unit: Unit) -> Result<Distance, Value> {
    let t = text.trim();
    if let Some(q) = t.strip_suffix('%') {
        let q = q.trim().replace(',', ".");
        return q
            .parse::<f64>()
            .ok()
            .filter(|q| q.is_finite())
            .map(Distance::Percent)
            .ok_or_else(|| invalid_params("distance: e.g. 50 % or 2 m"));
    }
    parse_length(t, unit)
        .map(Distance::Mm)
        .map_err(|_| invalid_params("distance: e.g. 50 % or 2 m"))
}

fn parse_pov(params: &Value) -> Option<Pov> {
    let a = params.get("pov")?.as_array()?;
    if a.len() != 3 {
        return None;
    }
    Some(Pov::new(a[0].as_f64()?, a[1].as_f64()?, a[2].as_f64()?))
}

/// The tool frame as JSON: `source`, `origin`, `pov`, `scale`, `locked` and the axes `u`, `w`,
/// `n` (`null` for an unusable POV).
fn tool_frame_json(f: &ToolFrame) -> Value {
    let frame = f.frame();
    json!({
        "source": f.source.name(), "origin": f.origin.to_array(),
        "pov": [f.pov.x, f.pov.y, f.pov.z], "scale": f.scale, "locked": f.locked,
        "u": frame.map(|f| f.u.to_array()), "w": frame.map(|f| f.w.to_array()),
        "n": frame.map(|f| f.n.to_array()),
    })
}

/// A section as JSON: display mode, slab place and size, and the slab's reference point and
/// normal (ROADMAP §7 M3.5).
fn section_json(st: &sketch_doc::DocumentState) -> Value {
    let s = &st.section;
    let slab = st.section_slab();
    json!({
        "mode": s.mode, "depth": s.depth, "isolate": s.isolate,
        "reference": slab.map(|f| f.frame.origin.to_array()),
        "normal": slab.map(|f| f.frame.n.to_array()),
        // The slab's normal as a POV, as a slab pick records it.
        "pov": slab
            .and_then(|f| Pov::canonical_from_normal(f.frame.n).ok())
            .map(|p| [p.x, p.y, p.z]),
    })
}

/// Soft-selection settings as JSON (ROADMAP §3.8).
fn soft_json(st: &sketch_doc::DocumentState, s: &SoftSelection) -> Value {
    let profile = serde_json::to_value(s.profile)
        .ok()
        .and_then(|v| v.as_str().map(str::to_lowercase));
    // The falloff frame is the active plane's: its turn as angles and its axes.
    let plane = &st.planes[&st.active_plane];
    let f = plane.frame();
    // The drawn radius rings: through the centre, or while a section is shown where the
    // falloff cuts the active plane ([MATH-8.3]); each as its centre and radius in the
    // ellipsoid's units (null where the plane misses it).
    let shown = sketch_render::SectionMode::effective(&st.section.mode, st.section.isolate)
        != sketch_render::SectionMode::Off;
    let frame = s.frame_on(plane);
    let ring = |r: f64| {
        let points = if shown {
            sketch_core::soft_ring_in_plane(&frame, s.radii, r, plane.origin, 4)
        } else {
            Some(sketch_core::soft_ring(&frame, s.radii, r, 4))
        }?;
        let centre = points[..4].iter().copied().sum::<DVec3>() / 4.0;
        let a_u = if s.radii.x > 0.0 { s.radii.x } else { 1.0 };
        Some(json!({"centre": centre.to_array(), "radius": (points[0] - centre).length() / a_u}))
    };
    json!({
        "centre": s.centre.to_array(), "r_in": s.r_in, "r_out": s.r_out,
        "profile": profile, "radii": s.radii.to_array(), "angles": plane.angles.to_array(),
        "u": f.u.to_array(), "w": f.w.to_array(), "n": f.n.to_array(),
        "rings": [ring(s.r_in), ring(s.r_out)],
    })
}

/// A falloff profile by name.
fn profile_param(name: &str) -> Result<sketch_core::Falloff, Value> {
    use sketch_core::Falloff::*;
    Ok(match name {
        "smoothstep" => Smoothstep,
        "cosine" => Cosine,
        "gaussian" => Gaussian,
        "linear" => Linear,
        "constant" => Constant,
        _ => {
            return Err(invalid_params(
                "profile must be smoothstep, cosine, gaussian, linear or constant",
            ));
        }
    })
}

/// Turns the slab to `pov` about its reference point: the slab stays where it was and only
/// its direction changes.
impl Host {
    /// Creates a host with a fresh document.
    pub fn new(locale: &str, translate: Translator) -> Self {
        Self {
            document: Document::new(),
            path: None,
            tool: "select".into(),
            autosave_key: file::autosave_key(),
            // `SKETCHLINUX_AUTOSAVE_EDITS`: autosave after this many edits (default 50; 0 off).
            autosave_every: std::env::var("SKETCHLINUX_AUTOSAVE_EDITS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(50),
            autosaved_at: 0,
            view: View::default(),
            locale: locale.into(),
            translate,
            called: BTreeSet::new(),
            last_snap: "plane",
            library_folders: sketch_doc::library::default_folders(),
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
        self.autosave();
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

    /// Autosaves after every `autosave_every` model changes (ROADMAP §5.2).
    fn autosave(&mut self) {
        let rev = self.document.model_revision();
        if self.autosave_every == 0 || rev < self.autosaved_at + self.autosave_every {
            return;
        }
        self.autosaved_at = rev;
        if !self.document.is_dirty() {
            return;
        }
        match file::to_bytes(&self.document, None) {
            Ok(bytes) => {
                if let Err(e) = file::write_autosave(&bytes, &self.autosave_key) {
                    eprintln!("autosave failed: {e}");
                }
            }
            Err(e) => eprintln!("autosave failed: {e}"),
        }
    }

    fn message_error(&self, id: &str) -> Value {
        json!({"code": DOMAIN_ERROR, "message": (self.translate)(&self.locale, id),
               "data": {"message_id": id}})
    }

    fn domain(&self, error: &DocError) -> Value {
        self.message_error(error.message_id())
    }

    fn selection_error(&self, error: &SelectionError) -> Value {
        let mut v = self.message_error(error.message_id());
        if let SelectionError::Query(q) = error {
            v["data"]["column"] = json!(q.column);
        }
        v
    }

    fn file_error(&self, error: &FileError) -> Value {
        let mut v = self.message_error(error.message_id());
        v["data"]["detail"] = json!(error.to_string());
        v
    }

    fn report(&self, r: EditReport) -> Value {
        json!({"vanished": r.vanished, "revision": self.document.revision()})
    }

    /// Applies an operation; `at_ms` (a drag's clock) merges continuous edits.
    fn edit(&mut self, op: Operation, p: &Value) -> Result<EditReport, Value> {
        let at = p.get("at_ms").and_then(Value::as_u64);
        let r = match at {
            Some(t) => self.document.apply_merging(op, t),
            None => {
                self.document.end_merge();
                self.document.apply(op)
            }
        };
        r.map_err(|e| self.domain(&e))
    }

    /// The point a click at `(x, y)` gives for a plane origin (see
    /// `DocumentState::snap_point`).
    fn picked_point(&mut self, x: f64, y: f64, vp: &[f64], plane: Id) -> Result<DVec3, Value> {
        let hit = self.view.pick(x, y, vp, 6)?;
        let element = hit
            .as_ref()
            .and_then(|h| self.view.element_of(h))
            .map(|(e, _)| e);
        let ray = self.view.camera.ray(x, y, vp[0], vp[1]);
        let (p, snap) = self
            .st()
            .snap_point(element, hit.map(|h| h.point), ray, plane)
            .ok_or_else(|| self.message_error("Click a point in the model or on the plane"))?;
        self.last_snap = snap.name();
        Ok(p)
    }

    /// The user's library folders, as `library.folders` reports them.
    fn library_folders_json(&self) -> Value {
        json!(
            self.library_folders
                .iter()
                .map(|f| json!({"path": f.display().to_string(), "exists": f.is_dir()}))
                .collect::<Vec<_>>()
        )
    }

    fn st(&self) -> &DocumentState {
        self.document.state()
    }

    /// The open groups and instances (ROADMAP §7 M3.12): the path, outermost first, and the
    /// breadcrumbs as the context bar shows them (*Table › Leg*).
    fn editing_json(&self) -> Value {
        let path = self.document.editing();
        let names = sketch_doc::editing::names(self.st(), path);
        json!({
            "path": path.iter().map(|id| self.object_json(*id)).collect::<Vec<_>>(),
            "names": names,
            "breadcrumbs": names.join(" › "),
            "open": !path.is_empty(),
        })
    }

    fn object_json(&self, id: Id) -> Value {
        let st = self.st();
        let Some(o) = st.objects.get(&id) else {
            return Value::Null;
        };
        let (kind, extra) = match &o.kind {
            ObjectKind::Body(m) => (
                "body",
                json!({"vertices": m.vertices.len(), "faces": m.faces.len(), "edges": m.edges().len(),
                       "face_ids": m.faces.iter().map(|f| f.id).collect::<Vec<_>>(),
                       "vertex_ids": m.vertices.iter().map(|v| v.id).collect::<Vec<_>>()}),
            ),
            ObjectKind::Group => ("group", json!({"children": st.children(Some(id))})),
            ObjectKind::Instance { definition } => (
                "instance",
                json!({"definition": definition,
                       "definition_name": st.definitions.get(definition).map(|d| d.name.clone()),
                       "library": st.definitions.get(definition).and_then(|d| d.library.clone()),
                       "bounds": sketch_doc::library::world_bounds(st, id)
                           .map(|(lo, hi)| json!({"min": lo.to_array(), "max": hi.to_array()}))}),
            ),
        };
        let mut v = json!({
            "id": id, "name": o.name, "kind": kind, "parent": o.parent,
            "tags": o.tags, "translation": o.transform.translation.to_array(),
            "visible": st.is_visible(id), "locked": st.is_locked(id),
            "open": self.document.editing().contains(&id),
        });
        if let (Value::Object(m), Value::Object(e)) = (&mut v, extra) {
            m.extend(e);
        }
        v
    }

    /// Soft-selection settings from RPC parameters, on top of the current ones. Radii are
    /// millimetres, or texts with a unit or a percentage of the active plane's 100 %; the
    /// centre is a point, a text such as `"0; 0; 3 m"`, or `"selection"` (the mean of the
    /// selected vertices) — also the default the first time.
    fn soft_input(&self, p: &Value) -> Result<SoftSelection, Value> {
        let unit = self.st().unit;
        let scale = self.document.active_plane().scale;
        let first = self.st().soft.is_none();
        let mut soft = self.st().soft.clone().unwrap_or_default();
        let length = |key: &str| -> Result<Option<f64>, Value> {
            match p.get(key) {
                None | Some(Value::Null) => Ok(None),
                Some(Value::String(t)) => parse_length_or_percent(t, unit, scale)
                    .map(Some)
                    .map_err(|_| invalid_params(&format!("{key}: e.g. 20 mm, 2 cm or 50 %"))),
                Some(v) => v
                    .as_f64()
                    .map(Some)
                    .ok_or_else(|| invalid_params(&format!("{key}: a length"))),
            }
        };
        if let Some(r) = length("r_in")? {
            soft.r_in = r;
        }
        if let Some(r) = length("r_out")? {
            soft.r_out = r;
        }
        match p.get("centre") {
            Some(Value::String(t)) if t == "selection" => {
                soft.centre = self.selection_centre()?;
            }
            Some(v) => match construction_input(v, unit)? {
                Input::Point(c) => soft.centre = c,
                _ => return Err(invalid_params("centre: a point or \"selection\"")),
            },
            None if first => soft.centre = self.selection_centre().unwrap_or(DVec3::ZERO),
            None => {}
        }
        if let Some(name) = p.get("profile").and_then(Value::as_str) {
            soft.profile = profile_param(name)?;
        }
        if p.get("pov").is_some() {
            // Like the section slab, the falloff takes its axes from the active plane.
            return Err(invalid_params(
                "the soft selection's frame is the active plane's: turn the plane instead",
            ));
        }
        if p.get("radii").is_some() {
            soft.radii = vec3(p, "radii")?;
        }
        if !soft.is_valid() {
            return Err(self.message_error(
                "Soft selection needs 0 ≤ inner radius ≤ outer radius and positive axis factors",
            ));
        }
        Ok(soft)
    }

    fn selection_centre(&self) -> Result<DVec3, Value> {
        self.st()
            .centre_of(
                &self
                    .document
                    .selection
                    .items()
                    .iter()
                    .copied()
                    .collect::<Vec<_>>(),
            )
            .ok_or_else(|| self.message_error("Select something to centre the soft selection on"))
    }

    /// The tool frame described by `tool_frame.set` parameters: `source` (default: the current
    /// one), `pov`, `origin`, `scale` (number or text), `pick` (a face, an edge, two or three
    /// points or vertices) and `locked`; values not given are kept.
    fn tool_frame_input(&self, p: &Value) -> Result<ToolFrame, Value> {
        let st = self.st();
        let unit = st.unit;
        let current = st.tool_frame();
        // Without a source (or picked geometry) the frame keeps its values; a source recomputes it.
        let source = match p.get("source").and_then(Value::as_str) {
            None if p.get("pick").is_some() => Some(FrameSource::Picked),
            None => None,
            Some(name) => Some(FrameSource::parse(name).ok_or_else(|| {
                invalid_params("source must be plane, typed, picked, view or world")
            })?),
        };
        let mut frame = match source.unwrap_or(FrameSource::Typed) {
            _ if source.is_none() => current,
            source @ FrameSource::View => {
                let cam = &self.view.camera;
                current
                    .facing(source, cam.eye() - cam.pivot)
                    .map_err(|e| self.domain(&DocError::Pov(e)))?
            }
            FrameSource::Picked => {
                let items = p
                    .get("pick")
                    .and_then(Value::as_array)
                    .ok_or_else(|| invalid_params("pick: a face, an edge, two or three points"))?;
                let inputs = items
                    .iter()
                    .map(|v| construction_input(v, unit))
                    .collect::<Result<Vec<_>, _>>()?;
                sketch_doc::construct::picked_tool_frame(st, current, &inputs)
                    .map_err(|e| self.domain(&e))?
            }
            source => current.with_source(st, source),
        };
        if p.get("pov").is_some() {
            frame.pov = parse_pov(p).ok_or_else(|| invalid_params("pov [x, y, z]"))?;
        }
        if let Some(v) = p.get("origin").filter(|v| !v.is_null()) {
            frame.origin = match construction_input(v, unit)? {
                Input::Point(o) => o,
                _ => return Err(invalid_params("origin: a point")),
            };
        }
        match p.get("scale") {
            None | Some(Value::Null) => {}
            Some(Value::String(text)) => {
                frame.scale = sketch_core::units::parse_length(text, unit).map_err(|_| {
                    self.message_error(&sketch_core::PovParseError::Scale.to_string())
                })?;
            }
            Some(v) => {
                frame.scale = v
                    .as_f64()
                    .ok_or_else(|| invalid_params("scale: mm or a text"))?;
            }
        }
        if let Some(locked) = p.get("locked").and_then(Value::as_bool) {
            frame.locked = locked;
        }
        // A frame of the active plane with other values is a typed one.
        let plane = current.with_source(st, FrameSource::Plane);
        if frame.source == FrameSource::Plane
            && (frame.origin, frame.pov, frame.scale) != (plane.origin, plane.pov, plane.scale)
        {
            frame.source = FrameSource::Typed;
        }
        Ok(frame)
    }

    /// The frame of a transform: `frame` (`pov`, `origin`, `scale`, as for `tool_frame.set`)
    /// or the tool frame.
    fn transform_frame(&self, p: &Value) -> Result<ToolFrame, Value> {
        match p.get("frame") {
            None | Some(Value::Null) => Ok(self.st().tool_frame()),
            Some(f) => {
                let mut params = f.clone();
                if let Some(o) = params.as_object_mut() {
                    o.entry("source").or_insert(json!("typed"));
                }
                self.tool_frame_input(&params)
            }
        }
    }

    /// The transform gizmo's frame: the tool frame's axes at the centre of `elements` (default:
    /// the selection), and those elements.
    fn transform_gizmo(
        &self,
        frame: &ToolFrame,
        p: &Value,
    ) -> Result<(sketch_core::Frame, Vec<ElementRef>), Value> {
        let elements: Vec<ElementRef> = match p.get("elements") {
            Some(_) => param(p, "elements")?,
            None => self.document.selection.items().iter().copied().collect(),
        };
        let centre = self
            .document
            .gizmo_centre(&elements)
            .ok_or_else(|| self.message_error("Select something to transform"))?;
        let f = frame
            .frame()
            .ok_or_else(|| self.domain(&DocError::WrongKind))?;
        Ok((
            sketch_core::Frame {
                origin: centre,
                ..f
            },
            elements,
        ))
    }

    /// A length in mm: a number, or a text in any unit or in percent of the frame's scale.
    fn frame_length(&self, v: Option<&Value>, frame: &ToolFrame, what: &str) -> Result<f64, Value> {
        match v {
            Some(Value::String(text)) => {
                sketch_core::units::parse_length_or_percent(text, self.st().unit, frame.scale)
                    .map_err(|_| invalid_params(&format!("{what}: a length, e.g. 5 mm or 10 %")))
            }
            Some(v) => v
                .as_f64()
                .ok_or_else(|| invalid_params(&format!("{what}: mm or a text"))),
            None => Err(invalid_params(&format!("{what} required"))),
        }
    }

    /// What a `transform.*` call asks for.
    fn transform_kind(
        &self,
        method: &str,
        p: &Value,
        frame: &ToolFrame,
    ) -> Result<sketch_doc::TransformKind, Value> {
        use sketch_doc::TransformKind as K;
        let axis = |key: &str, default: Option<sketch_core::Axis>| match p
            .get(key)
            .and_then(Value::as_str)
        {
            Some(a) => sketch_core::Axis::parse(a)
                .ok_or_else(|| invalid_params(&format!("{key}: u, w or n"))),
            None => default.ok_or_else(|| invalid_params(&format!("{key} required"))),
        };
        let number = |key: &str| {
            p.get(key)
                .and_then(Value::as_f64)
                .ok_or_else(|| invalid_params(&format!("{key}: a number")))
        };
        // `text`: what the Measurements box would hold for the tool; `angle_unit` ("deg" or
        // "rad", default degrees) is the unit of a bare angle.
        if let Some(text) = p.get("text").and_then(Value::as_str) {
            let tool = method.trim_start_matches("transform.");
            let angles = match p.get("angle_unit").and_then(Value::as_str) {
                Some(u) => sketch_core::AngleUnit::from_symbol(u)
                    .ok_or_else(|| invalid_params("angle_unit: \"deg\" or \"rad\""))?,
                None => sketch_core::AngleUnit::Degree,
            };
            return K::parse(tool, text, self.st().unit, angles, frame)
                .map_err(|m| self.message_error(m));
        }
        Ok(match method {
            "transform.move" => {
                // `by`: [u, w, n] mm, a text such as "50 %; 0; 10 mm", or "pov" (the frame's
                // POV vector V, [MATH-1.3]); or `along` an axis by `distance`.
                let by = match p.get("by") {
                    Some(Value::String(t)) if t.trim().eq_ignore_ascii_case("pov") => {
                        let f = frame
                            .frame()
                            .ok_or_else(|| self.domain(&DocError::WrongKind))?;
                        let v = frame
                            .pov
                            .vector(frame.scale)
                            .map_err(|e| self.domain(&DocError::Pov(e)))?;
                        f.matrix().transpose() * v
                    }
                    Some(Value::String(t)) => {
                        match sketch_core::FrameEntry::parse(t, self.st().unit, frame.scale) {
                            Ok(sketch_core::FrameEntry::Coords(c)) => c,
                            _ => {
                                return Err(self.message_error(
                                    &sketch_core::PovParseError::Coords.to_string(),
                                ));
                            }
                        }
                    }
                    Some(v) => vec(v)
                        .filter(|a| a.len() == 3)
                        .map(|a| DVec3::new(a[0], a[1], a[2]))
                        .ok_or_else(|| invalid_params("by: [u, w, n], a text or \"pov\""))?,
                    None => {
                        let a = axis("along", None)?;
                        a.local() * self.frame_length(p.get("distance"), frame, "distance")?
                    }
                };
                K::Move { by }
            }
            // `snap`: a dragged angle is rounded to a multiple of this step (degrees).
            "transform.rotate" => K::Rotate {
                axis: axis("axis", Some(sketch_core::Axis::N))?,
                degrees: sketch_core::toolframe::snap_angle(
                    number("angle")?,
                    p.get("snap").and_then(Value::as_f64).unwrap_or(0.0),
                ),
            },
            "transform.scale" => {
                let factors = match p.get("factor") {
                    Some(v) => match vec(v).filter(|a| a.len() == 3) {
                        Some(a) => DVec3::new(a[0], a[1], a[2]),
                        None => DVec3::splat(
                            v.as_f64()
                                .ok_or_else(|| invalid_params("factor: a number or [u, w, n]"))?,
                        ),
                    },
                    None => return Err(invalid_params("factor required")),
                };
                K::Scale { factors }
            }
            "transform.mirror" => K::Mirror,
            _ => {
                let count = p
                    .get("count")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| invalid_params("count: a whole number"))?
                    as usize;
                match p.get("kind").and_then(Value::as_str).unwrap_or("linear") {
                    "linear" => K::LinearArray {
                        axis: axis("axis", Some(sketch_core::Axis::U))?,
                        count,
                        spacing: self.frame_length(p.get("spacing"), frame, "spacing")?,
                    },
                    "circular" => K::CircularArray {
                        count,
                        angle: p.get("angle").and_then(Value::as_f64).unwrap_or(360.0),
                    },
                    _ => return Err(invalid_params("kind: linear or circular")),
                }
            }
        })
    }

    /// Applies a transform to `elements` (default: the selection); the selection follows:
    /// the copies for a copy, the originals and the copies for an array (ROADMAP §3.4).
    fn transform(
        &mut self,
        frame: ToolFrame,
        kind: sketch_doc::TransformKind,
        p: &Value,
    ) -> Result<Value, Value> {
        let elements: Vec<ElementRef> = match p.get("elements") {
            Some(_) => param(p, "elements")?,
            None => self.document.selection.items().iter().copied().collect(),
        };
        if elements.is_empty() {
            return Err(self.message_error("Select something to transform"));
        }
        let copy = p.get("copy").and_then(Value::as_bool).unwrap_or(false);
        if p.get("at_ms").is_none() {
            // Not part of a drag: a cut in the section scope starts afresh.
            self.document.end_merge();
        }
        let (op, tops) = self
            .document
            .plan_transform(elements.clone(), frame, kind, copy)
            .map_err(|e| self.domain(&e))?;
        let r = self.edit(op, p)?;
        if !tops.is_empty() {
            let mut selected = if kind.is_array() {
                elements.clone()
            } else {
                Vec::new()
            };
            selected.extend(tops.iter().copied());
            self.pick(
                PickMethod::Elements {
                    elements: selected,
                    how: "transform".into(),
                },
                &json!({"operator": "replace"}),
            )?;
        }
        Ok(json!({
            "copies": tops,
            "selection": self.document.selection.items(),
            "revision": self.report(r)["revision"],
        }))
    }

    /// Stores the tool frame as one undo step, unless it is already in effect.
    fn set_tool_frame(&mut self, frame: ToolFrame, p: &Value) -> Result<(), Value> {
        let stored = (frame.source != FrameSource::Plane || frame.locked).then_some(frame);
        if stored != self.st().tool_frame {
            self.edit(Operation::SetToolFrame { frame: stored }, p)?;
        }
        Ok(())
    }

    fn section_plane_json(&self, id: Id) -> Value {
        let Some(sp) = self.st().section_planes.get(&id) else {
            return Value::Null;
        };
        json!({
            "id": id, "name": sp.name, "origin": sp.origin.to_array(),
            "pov": [sp.pov.x, sp.pov.y, sp.pov.z], "scale": sp.scale,
            "angles": sp.angles.to_array(), "size": sp.size.map(|s| s.to_array()),
            "depth": sp.depth,
            "normal": sp.frame().map(|f| f.n.to_array()),
            "active": self.st().active_section_plane == Some(id),
        })
    }

    /// What the see-through pass draws, as JSON.
    fn see_through_json(&self) -> Value {
        let st = &self.view.see_through;
        let ghosts: Vec<Value> = st
            .ghosts
            .iter()
            .map(|g| {
                let (lo, hi) = g.range();
                json!({"reference": g.frame.origin.to_array(), "normal": g.frame.n.to_array(),
                       "range": [lo, hi]})
            })
            .collect();
        json!({
            "selected": st.selected, "elsewhere": st.elsewhere, "affected": st.affected,
            "ghosts": ghosts,
            // The previewed transform: its translation, and its 3×3 part by columns.
            "preview": self.view.preview.map(|t| json!({
                "translation": t.translation.to_array(),
                "matrix": [t.matrix3.x_axis.to_array(), t.matrix3.y_axis.to_array(),
                           t.matrix3.z_axis.to_array()],
            })),
        })
    }

    fn selection_json(&self) -> Value {
        let counts: serde_json::Map<String, Value> = self
            .document
            .selection
            .count_by_kind(self.st())
            .into_iter()
            .map(|(k, n)| (k.name().to_owned(), json!(n)))
            .collect();
        json!({
            "items": self.document.selection.items(),
            "count": self.document.selection.items().len(),
            "count_by_kind": counts,
            "filter": self.document.selection.filter.0.iter().map(|k| k.name()).collect::<Vec<_>>(),
            "sticky": self.document.selection.sticky.map(|o| o.name()),
            "scope": self.document.selection.scope.name(),
        })
    }

    fn pick(&mut self, method: PickMethod, p: &Value) -> Result<Value, Value> {
        let operator = operator_param(p)?;
        // Kept to the open group or component (ROADMAP §7 M3.12).
        self.document
            .pick(method, operator)
            .map_err(|e| self.selection_error(&e))?;
        Ok(self.selection_json())
    }

    fn feature_json(&self) -> Value {
        let t = self.document.timeline();
        json!({
            "marker": t.marker,
            "parametric": self.document.parametric,
            "features": t.features.iter().enumerate().map(|(i, f)| json!({
                "id": f.id, "label": f.op.label(), "name": f.op.name(),
                "label_translated": (self.translate)(&self.locale, f.op.label()),
                "suppressed": f.suppressed, "error": f.error, "active": i < t.marker,
                "params": serde_json::to_value(&f.op).ok()
                    .and_then(|v| v.as_object().and_then(|m| m.values().next().cloned())),
            })).collect::<Vec<_>>(),
        })
    }

    fn sample(&mut self, name: &str) -> Result<Value, Value> {
        let doc = sketch_doc::samples::document(name)
            .ok_or_else(|| invalid_params("unknown sample (vase, torus, cylinder, box)"))?;
        self.document = doc;
        self.path = None;
        self.view.sync(&self.document);
        self.view.zoom_extents();
        let (lo, hi) = self.view.scene.mesh.bounds();
        Ok(json!({"min": lo.to_array(), "max": hi.to_array(),
                  "triangles": self.view.scene.mesh.triangles.len(),
                  "body": sketch_doc::samples::BODY}))
    }

    /// Angles in degrees: `{"angles": [x, y, z]}` or a text such as `"0; 45; 0"` or
    /// `"0°; 45°; 0°"` (decimal commas allowed).
    fn angles_param(&self, p: &Value) -> Result<DVec3, Value> {
        let bad = || invalid_params("angles: [x, y, z] in degrees, or a text such as \"0; 45; 0\"");
        match p.get("angles") {
            Some(Value::String(t)) => sketch_core::parse_angles(t)
                .ok_or_else(|| self.message_error(&sketch_core::PovParseError::Angles.to_string())),
            Some(_) => vec3_param(p, "angles")
                .filter(|a| a.is_finite())
                .ok_or_else(bad),
            None => Err(bad()),
        }
    }

    fn active_plane_json(&self) -> Value {
        self.plane_json(self.st().active_plane)
    }

    fn plane_json(&self, id: Id) -> Value {
        let Some(plane) = self.st().planes.get(&id) else {
            return Value::Null;
        };
        let frame = plane.frame();
        let pov = plane.pov();
        let tilt = pov.tilt().expect("valid plane");
        json!({
            "id": id,
            "name": plane.name,
            "active": self.st().active_plane == id,
            "origin": plane.origin.to_array(),
            "origin_percent": plane.origin_percent().to_array(),
            "angles": plane.angles.to_array(),
            "pov": [pov.x, pov.y, pov.z],
            "scale": plane.scale,
            "size": plane.size.map(|s| s.to_array()),
            "vector": plane.vector().to_array(),
            "vector_length": plane.vector().length(),
            "normal": frame.n.to_array(),
            "u": frame.u.to_array(),
            "w": frame.w.to_array(),
            "tilt": {
                "angle_deg": tilt.angle_deg,
                "rising_towards": tilt.rising_towards.map(|d| d.to_array()),
            },
            "construction": plane.construction.as_ref().map(|c| json!({
                "kind": c.kind(),
                "label": (self.translate)(&self.locale, c.label()),
                "params": serde_json::to_value(c).ok()
                    .and_then(|v| v.as_object().and_then(|m| m.values().next().cloned())),
            })),
            "broken": plane.broken.as_ref().map(|m| (self.translate)(&self.locale, m)),
        })
    }

    /// The `plane` parameter, or the active plane when it is missing.
    fn plane_param(&self, p: &Value) -> Result<Id, Value> {
        let id = opt_param(p, "plane")?.unwrap_or(self.st().active_plane);
        if self.st().planes.contains_key(&id) {
            Ok(id)
        } else {
            Err(self.domain(&DocError::NoSuchElement))
        }
    }

    /// The section after the changes in `p`: `mode`, `height` and `depth` (mm or text such as
    /// `"50 %"`), `origin` (`[x, y, z]` or text), `pov` (`[x, y, z]`) or `text` (as for planes;
    /// turns the slab about its reference point), `placement` (`centred`, `in_front`) and
    /// `isolate`.
    fn section_input(&self, p: &Value) -> Result<Section, Value> {
        let mut section = self.st().section.clone();
        if let Some(m) = p.get("mode").and_then(Value::as_str) {
            if sketch_render::SectionMode::parse(m).is_none() {
                return Err(invalid_params("unknown section mode"));
            }
            section.mode = m.into();
        }
        let length = |key: &str| -> Result<Option<f64>, Value> {
            match p.get(key) {
                None | Some(Value::Null) => Ok(None),
                Some(Value::String(t)) => {
                    let scale = self.document.active_plane().scale;
                    parse_length_or_percent(t, self.st().unit, scale)
                        .map(Some)
                        .map_err(|_| invalid_params("a length, e.g. 4 mm or 50 %"))
                }
                Some(v) => v
                    .as_f64()
                    .filter(|v| v.is_finite())
                    .map(Some)
                    .ok_or_else(|| invalid_params("a length, e.g. 4 mm or 50 %")),
            }
        };
        // The slab lies on the active plane (ROADMAP §3.4): it has no place of its own.
        if ["pov", "text", "origin", "height", "placement"]
            .iter()
            .any(|k| p.get(*k).is_some_and(|v| !v.is_null()))
        {
            return Err(invalid_params(
                "the section lies on the active plane: move or turn the plane instead",
            ));
        }
        if let Some(d) = length("depth")? {
            if d < 0.0 {
                return Err(self.message_error("The slab depth cannot be negative"));
            }
            section.depth = d;
        }
        if let Some(i) = p.get("isolate").and_then(Value::as_bool) {
            section.isolate = i;
        }
        Ok(section)
    }

    /// A POV given as `pov: [x, y, z]` or `text: "0; 0; 100"` (text may add the scale of
    /// 100 %: `0; 0; 100; 2 m`, or give only it: `100 % = 2 m`); `default` when both are missing.
    fn pov_input(&self, p: &Value, default: Option<Pov>) -> Result<PovEntry, Value> {
        if let Some(text) = p.get("text").and_then(Value::as_str) {
            return PovEntry::parse(text, self.st().unit)
                .map_err(|e| self.message_error(&e.to_string()));
        }
        let pov = match (p.get("pov"), default) {
            (None | Some(Value::Null), Some(d)) => d,
            _ => parse_pov(p).ok_or_else(|| invalid_params("expected {\"pov\": [x, y, z]}"))?,
        };
        Ok(PovEntry {
            pov: Some(pov),
            scale: None,
            origin: None,
            angles: None,
        })
    }

    /// A scale of 100 % given as `scale: mm` or `text: "2 m"` (bare numbers in the document's
    /// unit).
    fn scale_input(&self, p: &Value) -> Result<f64, Value> {
        if let Some(text) = p.get("text").and_then(Value::as_str) {
            let text = text.trim().trim_start_matches(['=', ':']).trim();
            return parse_length(text, self.st().unit)
                .map_err(|_| self.message_error(&PovParseError::Scale.to_string()));
        }
        p.get("scale")
            .and_then(Value::as_f64)
            .ok_or_else(|| invalid_params("expected {\"scale\": mm} or {\"text\": \"2 m\"}"))
    }

    fn dispatch(&mut self, method: &str, p: &Value) -> Result<Value, Value> {
        let doc_ns = [
            "document.",
            "component.",
            "tag.",
            "timeline.",
            "selection.",
            "set.",
            "library.",
            "editing.",
            "mjcf.",
        ];
        if doc_ns.iter().any(|ns| method.starts_with(ns)) {
            return self.dispatch_document(method, p);
        }
        match method {
            "version" => Ok(json!({"version": env!("CARGO_PKG_VERSION"), "protocol": 2})),
            "reset" => {
                if let Some(locale) = p.get("locale").and_then(Value::as_str) {
                    self.locale = locale.into();
                }
                // `unit` (a symbol such as "cm"): the new document's unit, mm by default.
                let unit = match p.get("unit").and_then(Value::as_str) {
                    Some(u) => sketch_core::Unit::from_symbol(u)
                        .ok_or_else(|| invalid_params("unit: a unit symbol, e.g. mm"))?,
                    None => sketch_core::Unit::default(),
                };
                self.document = Document::in_unit(unit);
                self.path = None;
                self.autosave_key = file::autosave_key();
                self.autosaved_at = 0;
                let renderer = self.view.renderer.take();
                self.view = View::default();
                self.view.renderer = renderer;
                self.library_folders = sketch_doc::library::default_folders();
                Ok(json!({"locale": self.locale}))
            }
            "plane.active" => Ok(self.active_plane_json()),
            "plane.list" => Ok(json!(
                self.st()
                    .planes
                    .keys()
                    .map(|&id| self.plane_json(id))
                    .collect::<Vec<_>>()
            )),
            "plane.get" => Ok(self.plane_json(self.plane_param(p)?)),
            "plane.add" => {
                let entry = self.pov_input(p, Some(Pov::FLOOR_PLAN))?;
                let pov = entry.pov.unwrap_or(Pov::FLOOR_PLAN);
                let scale = match p.get("scale") {
                    Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
                    _ => entry.scale.unwrap_or(self.st().pov_scale),
                };
                let origin = match p.get("origin") {
                    None | Some(Value::Null) => DVec3::ZERO,
                    Some(_) => vec3_param(p, "origin")
                        .ok_or_else(|| invalid_params("expected {\"origin\": [x, y, z]}"))?,
                };
                let name = p
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("Plane")
                    .to_owned();
                let angles = match p.get("angles") {
                    None | Some(Value::Null) => None,
                    Some(_) => Some(self.angles_param(p)?),
                };
                let id = self.document.fresh_id();
                self.edit(
                    Operation::AddPlane {
                        id,
                        name,
                        origin,
                        pov,
                        scale,
                        angles,
                    },
                    p,
                )?;
                Ok(self.plane_json(id))
            }
            "plane.set_active" => {
                let plane: Id = param(p, "plane")?;
                self.edit(Operation::SetActivePlane { plane }, p)?;
                Ok(self.plane_json(plane))
            }
            "plane.set_origin" => {
                let plane = self.plane_param(p)?;
                let origin = vec3_param(p, "origin")
                    .ok_or_else(|| invalid_params("expected {\"origin\": [x, y, z]}"))?;
                self.edit(Operation::SetPlaneOrigin { plane, origin }, p)?;
                Ok(self.plane_json(plane))
            }
            "plane.set_angles" => {
                let plane = self.plane_param(p)?;
                let angles = self.angles_param(p)?;
                self.edit(Operation::SetPlaneAngles { plane, angles }, p)?;
                Ok(self.plane_json(plane))
            }
            "plane.set_origin_percent" => {
                let plane = self.plane_param(p)?;
                let percent = vec3_param(p, "percent")
                    .ok_or_else(|| invalid_params("expected {\"percent\": [x, y, z]}"))?;
                let origin = percent * (self.st().planes[&plane].scale / 100.0);
                self.edit(Operation::SetPlaneOrigin { plane, origin }, p)?;
                Ok(self.plane_json(plane))
            }
            "plane.set_pov" | "plane.set_pov_text" => {
                let plane = self.plane_param(p)?;
                let entry = self.pov_input(p, None)?;
                if let Some(pov) = entry.pov {
                    self.edit(Operation::SetPlanePov { plane, pov }, p)?;
                }
                if let Some(scale) = entry.scale {
                    self.edit(Operation::SetPlaneScale { plane, scale }, p)?;
                }
                if let Some(origin) = entry.origin {
                    self.edit(Operation::SetPlaneOrigin { plane, origin }, p)?;
                }
                if let Some(angles) = entry.angles {
                    self.edit(Operation::SetPlaneAngles { plane, angles }, p)?;
                }
                Ok(self.plane_json(plane))
            }
            "plane.pick_origin" => {
                let plane = self.plane_param(p)?;
                let at = p
                    .get("at")
                    .and_then(vec)
                    .filter(|v| v.len() == 2)
                    .ok_or_else(|| invalid_params("at [x, y] required"))?;
                let vp = viewport_param(p);
                self.view.sync(&self.document);
                let origin = self.picked_point(at[0], at[1], &vp, plane)?;
                self.edit(Operation::SetPlaneOrigin { plane, origin }, p)?;
                let mut v = self.plane_json(plane);
                v["snapped"] = json!(self.last_snap);
                Ok(v)
            }
            "plane.save_as" => {
                let active = self.document.active_plane().clone();
                let name = p
                    .get("name")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
                    .ok_or_else(|| self.message_error("Enter a name for the plane"))?
                    .to_owned();
                let id = self.document.fresh_id();
                self.edit(
                    Operation::AddPlane {
                        id,
                        name,
                        origin: active.origin,
                        pov: active.pov(),
                        scale: active.scale,
                        angles: Some(active.angles),
                    },
                    p,
                )?;
                if p.get("activate").and_then(Value::as_bool).unwrap_or(true) {
                    self.edit(Operation::SetActivePlane { plane: id }, p)?;
                }
                Ok(self.plane_json(id))
            }
            "plane.drag_gizmo" => {
                let plane = self.plane_param(p)?;
                let handle = p
                    .get("handle")
                    .and_then(Value::as_str)
                    .and_then(GizmoHandle::parse)
                    .ok_or_else(|| invalid_params("handle must be u, w, n, tilt_u or tilt_w"))?;
                let vp = viewport_param(p);
                let points: Vec<Vec<f64>> = p
                    .get("path")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(vec).collect())
                    .unwrap_or_default();
                if points.len() < 2 || points.iter().any(|q| q.len() != 2) {
                    return Err(invalid_params("path must hold at least two [x, y] points"));
                }
                self.view.sync(&self.document);
                let cam = &self.view.camera;
                let press = cam.ray(points[0][0], points[0][1], vp[0], vp[1]);
                let frame = self.st().planes[&plane].frame();
                // Every step is one merged edit, as in the window: one undo step per drag.
                let t0 = p.get("at_ms").and_then(Value::as_u64).unwrap_or(1);
                for (k, q) in points[1..].iter().enumerate() {
                    let now = self.view.camera.ray(q[0], q[1], vp[0], vp[1]);
                    let Some(change) = gizmo_drag(&frame, handle, press, now) else {
                        continue;
                    };
                    let op = match change {
                        GizmoChange::Origin(origin) => Operation::SetPlaneOrigin { plane, origin },
                        // The plane turns with its U and W ([MATH-2.9]).
                        GizmoChange::Normal(n) => Operation::SetPlaneAngles {
                            plane,
                            angles: frame
                                .turned_to(n)
                                .map_err(|e| self.domain(&e.into()))?
                                .angles(),
                        },
                    };
                    self.edit(op, &json!({"at_ms": t0 + 16 * k as u64}))?;
                }
                self.document.end_merge();
                Ok(self.plane_json(plane))
            }
            "plane.nudge" => {
                let plane = self.plane_param(p)?;
                let frame = self.st().planes[&plane].frame();
                let dir = match p.get("direction").and_then(Value::as_str).unwrap_or("") {
                    "u" | "right" => frame.u,
                    "-u" | "left" => -frame.u,
                    "w" | "up" => frame.w,
                    "-w" | "down" => -frame.w,
                    "n" | "out" => frame.n,
                    "-n" | "in" => -frame.n,
                    _ => return Err(invalid_params("direction must be u, -u, w, -w, n or -n")),
                };
                let step = match p.get("step") {
                    Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
                    Some(Value::String(t)) => {
                        parse_length_or_percent(t, self.st().unit, self.st().planes[&plane].scale)
                            .map_err(|e| self.message_error(&e.to_string()))?
                    }
                    _ => sketch_core::nudge_step(self.st().planes[&plane].scale),
                };
                let origin = self.st().planes[&plane].origin + dir * step;
                self.edit(Operation::SetPlaneOrigin { plane, origin }, p)?;
                Ok(self.plane_json(plane))
            }
            "plane.construct" => {
                let construction = construction_param(p, self.st().unit)?;
                let scale = match p.get("scale") {
                    Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
                    _ => self.st().pov_scale,
                };
                let name = p
                    .get("name")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .unwrap_or_else(|| (self.translate)(&self.locale, construction.label()));
                let id = self.document.fresh_id();
                self.edit(
                    Operation::AddConstructionPlane {
                        id,
                        name,
                        construction,
                        scale,
                    },
                    p,
                )?;
                if p.get("activate").and_then(Value::as_bool).unwrap_or(false) {
                    self.edit(Operation::SetActivePlane { plane: id }, p)?;
                }
                Ok(self.plane_json(id))
            }
            "plane.set_construction" => {
                let plane = self.plane_param(p)?;
                let construction = construction_param(p, self.st().unit)?;
                self.edit(
                    Operation::SetConstruction {
                        plane,
                        construction,
                    },
                    p,
                )?;
                Ok(self.plane_json(plane))
            }
            "camera.look_at_plane" => {
                let plane = self.plane_param(p)?;
                let frame = self.st().planes[&plane].frame();
                let t = p
                    .get("progress")
                    .and_then(Value::as_f64)
                    .unwrap_or(1.0)
                    .clamp(0.0, 1.0);
                self.view.sync(&self.document);
                let back = self.view.camera.orientation * DVec3::Z;
                let mut state =
                    self.view
                        .look_at(look_at_plane_from(&frame, back), frame.origin, t);
                state["plane"] = json!(plane);
                Ok(state)
            }
            "plane.scale_presets" => Ok(json!(
                sketch_core::METRE_PRESETS
                    .iter()
                    .map(|&mm| json!({
                        "label": format_length(mm, Unit::Metre, 1, self.locale == "pl"),
                        "mm": mm,
                    }))
                    .collect::<Vec<_>>()
            )),
            "plane.set_scale" => {
                let plane = self.plane_param(p)?;
                let scale = self.scale_input(p)?;
                self.edit(Operation::SetPlaneScale { plane, scale }, p)?;
                Ok(self.plane_json(plane))
            }
            "plane.set_size" => {
                // {"size": [width, height]} in mm, {"size": null} to size it to the model, or
                // {"text": "2 m; 1 m"} (also "50 %; 50 %", "auto").
                let plane = self.plane_param(p)?;
                let size = match p.get("text").and_then(Value::as_str) {
                    Some(text) => {
                        let scale = self.st().planes.get(&plane).map_or(100.0, |pl| pl.scale);
                        sketch_doc::Plane::parse_size(text, self.st().unit, scale)
                            .map_err(|_| self.message_error(DocError::PlaneSize.message_id()))?
                    }
                    None => match p.get("size") {
                        Some(Value::Null) => None,
                        Some(v) => {
                            let [w, h]: [f64; 2] =
                                serde_json::from_value(v.clone()).map_err(|_| {
                                    invalid_params("size: [width, height] in mm or null")
                                })?;
                            Some(glam::DVec2::new(w, h))
                        }
                        None => {
                            return Err(invalid_params(
                                "expected {\"size\": [w, h]}, {\"size\": null} or {\"text\": \"2 m; 1 m\"}",
                            ));
                        }
                    },
                };
                self.edit(Operation::SetPlaneSize { plane, size }, p)?;
                Ok(self.plane_json(plane))
            }
            "pov.parse" => {
                let entry = self.pov_input(p, None)?;
                Ok(
                    json!({"pov": entry.pov.map(|v| [v.x, v.y, v.z]), "scale": entry.scale,
                          "origin": entry.origin.map(|o| o.to_array())}),
                )
            }
            "units.parse" => {
                let text = p.get("text").and_then(Value::as_str).unwrap_or_default();
                let unit = match p.get("unit") {
                    Some(_) => unit_param(p)?,
                    None => self.st().unit,
                };
                let scale = match p.get("scale").and_then(Value::as_f64) {
                    Some(s) => s,
                    None => self.document.active_plane().scale,
                };
                parse_length_or_percent(text, unit, scale)
                    .map(|mm| json!(mm))
                    .map_err(|e| self.message_error(&e.to_string()))
            }
            "units.format" => {
                let mm = p
                    .get("mm")
                    .and_then(Value::as_f64)
                    .ok_or_else(|| invalid_params("mm required"))?;
                let unit = match p.get("unit") {
                    Some(_) => unit_param(p)?,
                    None => self.st().unit,
                };
                let decimals = p.get("decimals").and_then(Value::as_u64).unwrap_or(2) as usize;
                let comma = p
                    .get("locale")
                    .and_then(Value::as_str)
                    .map_or(self.locale == "pl", |l| l == "pl");
                Ok(json!(format_length(mm, unit, decimals, comma)))
            }
            "i18n.translate" => {
                let id = p
                    .get("message_id")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                Ok(json!((self.translate)(&self.locale, id)))
            }
            "scene.load_sample" => {
                let name = p.get("name").and_then(Value::as_str).unwrap_or("vase");
                self.sample(name)
            }
            "view.set_section" => {
                let section = self.section_input(p)?;
                if p.get("follow_view").and_then(Value::as_bool) == Some(true) {
                    // Turns the active plane, and the section on it, to face the view.
                    let back = self.view.camera.axes().2;
                    let plane = self.st().active_plane;
                    let angles = self
                        .document
                        .active_plane()
                        .frame()
                        .turned_to(back)
                        .map_err(|e| self.domain(&e.into()))?
                        .angles();
                    self.edit(Operation::SetPlaneAngles { plane, angles }, p)?;
                }
                if section != self.st().section {
                    self.edit(Operation::SetSection { section }, p)?;
                }
                Ok(section_json(self.st()))
            }
            "view.slice_through" => {
                // Steps the active plane, and the slab on it, through the model by the slab's
                // depth (ROADMAP §7 M3.5).
                let steps = p.get("steps").and_then(Value::as_f64).unwrap_or(1.0);
                let depth = self.st().section.depth;
                if depth <= 0.0 {
                    return Err(self.message_error("The slab needs a positive depth"));
                }
                let plane = self.st().active_plane;
                let frame = self.document.active_plane().frame();
                let origin = frame.origin + frame.n * (steps * depth);
                self.edit(Operation::SetPlaneOrigin { plane, origin }, p)?;
                Ok(section_json(self.st()))
            }
            "view.slab" => Ok(section_json(self.st())),
            "view.pick" => {
                let at = p
                    .get("at")
                    .and_then(vec)
                    .filter(|v| v.len() == 2)
                    .ok_or_else(|| invalid_params("at [x, y] required"))?;
                let vp = viewport_param(p);
                let radius = p.get("radius").and_then(Value::as_u64).unwrap_or(6).min(64) as u32;
                self.view.sync(&self.document);
                let pick = self.view.pick(at[0], at[1], &vp, radius)?;
                Ok(match pick {
                    None => Value::Null,
                    Some(hit) => {
                        let (element, object) = self
                            .view
                            .element_of(&hit)
                            .map_or((Value::Null, Value::Null), |(e, o)| (json!(e), json!(o)));
                        // `inside`: within the open group or component; what a click there
                        // picks with the current filter (`null` outside, ROADMAP §7 M3.12).
                        let target = crate::view::picked_kind(hit.element.kind).and_then(|k| {
                            self.view.scene.click_target(
                                self.document.state(),
                                &self.document.selection.filter,
                                k,
                                hit.element.index as usize,
                            )
                        });
                        json!({"kind": hit.element.kind.name(), "element": element,
                               "object": object, "point": hit.point.to_array(),
                               "inside": self.view.is_inside(&hit), "target": target})
                    }
                })
            }
            "view.select" => {
                if p.get("elements").is_some() {
                    let elements: Vec<ElementRef> = param(p, "elements")?;
                    if let Some(e) = elements.iter().find(|e| !self.st().exists(e)) {
                        return Err(invalid_params(&format!("no such element: {}", json!(e))));
                    }
                    let method = PickMethod::Elements {
                        elements,
                        how: "click".into(),
                    };
                    self.pick(method, &json!({"operator": "replace"}))?;
                }
                Ok(json!(self.document.selection.items()))
            }
            "view.set_tool" => {
                // Tools arrive with M3+; switching never changes the selection (ROADMAP §3.4).
                const TOOLS: [&str; 8] = [
                    "select", "pen", "move", "rotate", "scale", "mirror", "array", "orbit",
                ];
                let tool = p.get("tool").and_then(Value::as_str).unwrap_or("select");
                if !TOOLS.contains(&tool) {
                    return Err(invalid_params(
                        "tool must be select, pen, move, rotate, scale, mirror, array or orbit",
                    ));
                }
                // An unlocked tool frame returns to the active plane when the tool changes
                // (ROADMAP §3.13); a locked one is kept with its scale.
                if tool != self.tool && self.st().tool_frame.is_some_and(|f| !f.locked) {
                    self.edit(Operation::SetToolFrame { frame: None }, p)?;
                }
                self.tool = tool.to_owned();
                Ok(json!({"tool": self.tool, "selected": self.document.selection.items().len()}))
            }
            "view.preview_move" => {
                self.view.sync(&self.document);
                // Starts (or updates) the preview of a move that is not applied yet; without
                // `along` it ends the preview (ROADMAP §3.15 *Rules*).
                self.view.preview = match p.get("along") {
                    None | Some(Value::Null) => None,
                    Some(along) => {
                        let frame = self
                            .st()
                            .soft_frame()
                            .or_else(|| self.st().tool_frame().frame())
                            .unwrap_or_else(|| self.document.active_plane().frame());
                        let dir = match along.as_str() {
                            Some("u") => frame.u,
                            Some("w") => frame.w,
                            Some("n") => frame.n,
                            _ => vec3(p, "along").map_err(|_| {
                                invalid_params("along must be u, w, n or [x, y, z]")
                            })?,
                        };
                        let unit = self.st().unit;
                        let scale = self.document.active_plane().scale;
                        let distance = match p.get("distance") {
                            None => 1.0,
                            Some(Value::String(t)) => parse_length_or_percent(t, unit, scale)
                                .map_err(|_| invalid_params("distance: e.g. 5 mm or 10 %"))?,
                            Some(v) => v
                                .as_f64()
                                .ok_or_else(|| invalid_params("distance: a length"))?,
                        };
                        let delta = dir * distance;
                        delta
                            .is_finite()
                            .then(|| glam::DAffine3::from_translation(delta))
                    }
                };
                self.view.sync(&self.document);
                Ok(self.see_through_json())
            }
            "section_plane.add" => {
                // A section plane through `origin` (default: the active plane's origin) with
                // the given vector (default: the active plane's); it becomes the active one.
                let unit = self.st().unit;
                let active = self.document.active_plane().clone();
                let origin = match p.get("origin") {
                    None | Some(Value::Null) => active.origin,
                    Some(v) => match construction_input(v, unit)? {
                        Input::Point(o) => o,
                        _ => return Err(invalid_params("origin: a point")),
                    },
                };
                // On the active plane it records that plane's turn and size; with a vector of
                // its own, the turn of the vector.
                let (pov, angles, size) = match p.get("pov") {
                    None => (active.pov(), Some(active.angles), active.size),
                    Some(_) => (
                        parse_pov(p).ok_or_else(|| invalid_params("pov [x, y, z]"))?,
                        None,
                        None,
                    ),
                };
                let n = self.st().section_planes.len() + 1;
                let name = p
                    .get("name")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
                    .map_or_else(
                        || format!("{} {n}", (self.translate)(&self.locale, "Section plane")),
                        str::to_owned,
                    );
                let id = self.document.fresh_id();
                let scale = self.st().pov_scale;
                self.edit(
                    Operation::AddSectionPlane {
                        id,
                        name,
                        origin,
                        pov,
                        scale,
                        angles,
                        size,
                        depth: None,
                    },
                    p,
                )?;
                Ok(self.section_plane_json(id))
            }
            "section_plane.series" => {
                // Section planes through the whole model, parallel to the active plane and
                // `depth` apart (mm or text; default: the section's depth), in one step.
                let unit = self.st().unit;
                let depth = match p.get("depth") {
                    None | Some(Value::Null) => None,
                    Some(Value::String(text)) => Some(
                        sketch_core::units::parse_length(text, unit)
                            .map_err(|_| invalid_params("depth: a length, e.g. 4 mm"))?,
                    ),
                    Some(v) => Some(v.as_f64().ok_or_else(|| invalid_params("depth: mm"))?),
                };
                let name = p
                    .get("name")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
                    .map_or_else(
                        || (self.translate)(&self.locale, "Section plane"),
                        str::to_owned,
                    );
                let op = self
                    .document
                    .plan_section_series(&name, depth)
                    .map_err(|e| self.domain(&e))?;
                let ids: Vec<Id> = match &op {
                    Operation::AddSectionPlanes { planes } => {
                        planes.iter().map(|(id, _)| *id).collect()
                    }
                    _ => Vec::new(),
                };
                if !ids.is_empty() {
                    self.edit(op, p)?;
                }
                Ok(json!(
                    ids.iter()
                        .map(|id| self.section_plane_json(*id))
                        .collect::<Vec<_>>()
                ))
            }
            "section_plane.list" => Ok(json!(
                self.st()
                    .section_planes
                    .keys()
                    .map(|id| self.section_plane_json(*id))
                    .collect::<Vec<_>>()
            )),
            "section_plane.edit" => {
                let plane: Id = param(p, "plane")?;
                let current = self
                    .st()
                    .section_planes
                    .get(&plane)
                    .cloned()
                    .ok_or_else(|| self.domain(&DocError::NoSuchElement))?;
                let unit = self.st().unit;
                let origin = match p.get("origin") {
                    None | Some(Value::Null) => current.origin,
                    Some(v) => match construction_input(v, unit)? {
                        Input::Point(o) => o,
                        _ => return Err(invalid_params("origin: a point")),
                    },
                };
                let pov = match p.get("pov") {
                    None => current.pov,
                    Some(_) => parse_pov(p).ok_or_else(|| invalid_params("pov [x, y, z]"))?,
                };
                self.edit(Operation::EditSectionPlane { plane, origin, pov }, p)?;
                Ok(self.section_plane_json(plane))
            }
            "section_plane.set_active" => {
                let plane: Option<Id> = opt_param(p, "plane")?;
                if plane != self.st().active_section_plane {
                    self.edit(Operation::SetActiveSectionPlane { plane }, p)?;
                }
                Ok(json!(self.st().active_section_plane))
            }
            "section_plane.remove" => {
                let plane: Id = param(p, "plane")?;
                self.edit(Operation::RemoveSectionPlane { plane }, p)?;
                Ok(json!(self.st().active_section_plane))
            }
            "section_plane.outline" | "section_plane.export_svg" => {
                let id: Id = match opt_param(p, "plane")? {
                    Some(id) => id,
                    None => self
                        .st()
                        .active_section_plane
                        .ok_or_else(|| self.message_error("No section plane is active"))?,
                };
                let plane = self
                    .st()
                    .section_planes
                    .get(&id)
                    .cloned()
                    .ok_or_else(|| self.domain(&DocError::NoSuchElement))?;
                self.view.sync(&self.document);
                let outline = sketch_doc::outline::section_outline(&plane, &self.view.scene.mesh);
                if method == "section_plane.export_svg" {
                    let path: String = param(p, "path")?;
                    std::fs::write(
                        &path,
                        sketch_doc::outline::outline_svg(&plane.name, &outline),
                    )
                    .map_err(|e| self.message_error(&e.to_string()))?;
                    return Ok(json!({"path": path, "polylines": outline.len()}));
                }
                Ok(json!(
                    outline
                        .iter()
                        .map(|l| json!({
                            "closed": l.closed, "length": l.length,
                            "points": l.points.iter().map(|q| q.to_array()).collect::<Vec<_>>(),
                            "plane_points": l.plane_points.iter().map(|q| q.to_array()).collect::<Vec<_>>(),
                        }))
                        .collect::<Vec<_>>()
                ))
            }
            "transform.move" | "transform.rotate" | "transform.scale" | "transform.mirror"
            | "transform.array" => {
                let frame = self.transform_frame(p)?;
                let kind = self.transform_kind(method, p, &frame)?;
                if p.get("preview").and_then(Value::as_bool).unwrap_or(false) {
                    // Shows the transform in the see-through pass without applying it; arrays
                    // show their first copy (ROADMAP §3.15 *Rules*).
                    self.view.sync(&self.document);
                    let f = frame
                        .frame()
                        .ok_or_else(|| self.domain(&DocError::WrongKind))?;
                    let t = kind
                        .transforms(&f)
                        .map_err(|e| self.domain(&DocError::Transform(e)))?;
                    self.view.preview = t.first().copied();
                    self.view.sync(&self.document);
                    return Ok(self.see_through_json());
                }
                self.transform(frame, kind, p)
            }
            "transform.gizmo" => {
                // Where the transform gizmo of the Modify tab sits: the centre of the selection
                // (or of `elements`), with the tool frame's axes, and its arrows' length.
                let frame = self.transform_frame(p)?;
                let (gizmo, _) = self.transform_gizmo(&frame, p)?;
                self.view.sync(&self.document);
                Ok(json!({
                    "origin": gizmo.origin.to_array(),
                    "u": gizmo.u.to_array(), "w": gizmo.w.to_array(), "n": gizmo.n.to_array(),
                    "size": sketch_core::construction::gizmo_size(self.view.camera.distance),
                }))
            }
            "transform.drag_gizmo" => {
                // A drag on the transform gizmo along `path` ([x, y] pixels in `viewport`), as
                // the window does with Move, Rotate or Scale chosen: one undo step.
                let tool = p
                    .get("tool")
                    .and_then(Value::as_str)
                    .unwrap_or("move")
                    .to_owned();
                let handle = p
                    .get("handle")
                    .and_then(Value::as_str)
                    .and_then(GizmoHandle::parse)
                    .ok_or_else(|| {
                        invalid_params("handle must be u, w, n, tilt_u, tilt_w or turn_n")
                    })?;
                let points: Vec<Vec<f64>> = p
                    .get("path")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(vec).collect())
                    .unwrap_or_default();
                if points.len() < 2 || points.iter().any(|q| q.len() != 2) {
                    return Err(invalid_params("path must hold at least two [x, y] points"));
                }
                let mut frame = self.transform_frame(p)?;
                let (gizmo, _) = self.transform_gizmo(&frame, p)?;
                frame.origin = gizmo.origin;
                let vp = viewport_param(p);
                self.view.sync(&self.document);
                let cam = &self.view.camera;
                let press = cam.ray(points[0][0], points[0][1], vp[0], vp[1]);
                let last = &points[points.len() - 1];
                let now = cam.ray(last[0], last[1], vp[0], vp[1]);
                let size = sketch_core::construction::gizmo_size(cam.distance);
                let kind = sketch_doc::TransformKind::from_gizmo(
                    &tool, &gizmo, size, handle, press, now,
                )
                .ok_or_else(|| {
                    invalid_params(
                        "tool must be move, rotate or scale, and the path must cross the handle",
                    )
                })?;
                let mut out = self.transform(frame, kind, p)?;
                let (after, _) = self.transform_gizmo(&self.transform_frame(p)?, &json!({}))?;
                out["gizmo"] = json!(after.origin.to_array());
                out["kind"] = serde_json::to_value(kind).unwrap_or(Value::Null);
                Ok(out)
            }
            "tool_frame.get" => Ok(tool_frame_json(&self.st().tool_frame())),
            "tool_frame.set" => {
                let frame = self.tool_frame_input(p)?;
                self.set_tool_frame(frame, p)?;
                Ok(tool_frame_json(&self.st().tool_frame()))
            }
            "tool_frame.input" => {
                // What the Measurements box holds for the tool frame (ROADMAP §3.13).
                let text: String = param(p, "text")?;
                let mut frame = self.st().tool_frame();
                let entry = sketch_core::FrameEntry::parse(&text, self.st().unit, frame.scale)
                    .map_err(|e| self.message_error(&e.to_string()))?;
                let mut point = Value::Null;
                match entry {
                    sketch_core::FrameEntry::Pov(pov) => {
                        frame.pov = pov;
                        frame.source = FrameSource::Typed;
                    }
                    sketch_core::FrameEntry::Scale(scale) => {
                        frame.scale = scale;
                        if frame.source == FrameSource::Plane {
                            frame.source = FrameSource::Typed;
                        }
                    }
                    sketch_core::FrameEntry::Origin(o) => {
                        frame.origin = o;
                        if frame.source == FrameSource::Plane {
                            frame.source = FrameSource::Typed;
                        }
                    }
                    sketch_core::FrameEntry::Coords(local) => {
                        let f = frame
                            .frame()
                            .ok_or_else(|| self.domain(&DocError::WrongKind))?;
                        let world = f.to_world(local);
                        point = json!({"local": local.to_array(), "world": world.to_array()});
                        // `origin: true` moves the frame there (the frame widget's use of it).
                        if p.get("origin").and_then(Value::as_bool).unwrap_or(false) {
                            frame.origin = world;
                            if frame.source == FrameSource::Plane {
                                frame.source = FrameSource::Typed;
                            }
                        }
                    }
                }
                self.set_tool_frame(frame, p)?;
                Ok(json!({"frame": tool_frame_json(&self.st().tool_frame()), "point": point}))
            }
            "tool_frame.to_world" | "tool_frame.to_local" => {
                let point = vec(p.get("point").unwrap_or(&Value::Null))
                    .filter(|a| a.len() == 3)
                    .ok_or_else(|| invalid_params("point [x, y, z]"))?;
                let point = DVec3::new(point[0], point[1], point[2]);
                let f = self
                    .st()
                    .tool_frame()
                    .frame()
                    .ok_or_else(|| self.domain(&DocError::WrongKind))?;
                let out = if method == "tool_frame.to_world" {
                    f.to_world(point)
                } else {
                    f.to_local(point)
                };
                Ok(json!(out.to_array()))
            }
            "view.see_through" => {
                self.view.sync(&self.document);
                Ok(self.see_through_json())
            }
            m if m.starts_with("camera.") || m.starts_with("view.") => {
                self.view.sync(&self.document);
                self.view.dispatch(m, p)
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

    fn dispatch_document(&mut self, method: &str, p: &Value) -> Result<Value, Value> {
        match method {
            "document.state_hash" => Ok(json!(self.document.state_hash())),
            "document.info" => Ok(json!({
                "units": self.st().unit.symbol(),
                "pov_scale": self.st().pov_scale,
                "objects": self.st().objects.len(),
                "revision": self.document.revision(),
                "dirty": self.document.is_dirty(),
                "path": self.path,
                "parametric": self.document.parametric,
                "title": self.path.as_deref().and_then(|p| Path::new(p).file_name())
                    .map_or_else(|| (self.translate)(&self.locale, "Untitled"), |n| n.to_string_lossy().into_owned()),
            })),
            "document.objects" => {
                let parent: Option<Id> = opt_param(p, "parent")?;
                let ids = if p.get("all").and_then(Value::as_bool) == Some(true) {
                    self.st().objects.keys().copied().collect()
                } else {
                    self.st().children(parent)
                };
                Ok(json!(ids.into_iter().map(|id| self.object_json(id)).collect::<Vec<_>>()))
            }
            "document.find" => {
                let id: Id = param(p, "id")?;
                let v = self.object_json(id);
                if v.is_null() {
                    return Err(self.domain(&DocError::NoSuchElement));
                }
                Ok(v)
            }
            "document.mesh" => {
                let id: Id = param(p, "id")?;
                let m = self
                    .st()
                    .mesh(id)
                    .ok_or_else(|| self.domain(&DocError::NoSuchElement))?;
                // Seen through the open instances, if any (ROADMAP §7 M3.12).
                let t = self.st().world_transform_via(id, self.document.editing());
                Ok(json!({
                    "vertices": m.vertices.iter().map(|v| json!({"id": v.id,
                        "position": t.transform_point3(v.pos).to_array()})).collect::<Vec<_>>(),
                    // A mirrored placement reverses the faces' order, so that they keep facing
                    // outwards in world coordinates.
                    "faces": m.faces.iter().map(|f| {
                        let mut verts = f.verts.clone();
                        if t.matrix3.determinant() < 0.0 {
                            verts.reverse();
                        }
                        json!({"id": f.id, "vertices": verts})
                    }).collect::<Vec<_>>(),
                }))
            }
            "editing.open" => {
                let id: Id = param(p, "id")?;
                self.document.open(id).map_err(|e| self.domain(&e))?;
                Ok(self.editing_json())
            }
            "editing.close" => {
                let all = p.get("all").and_then(Value::as_bool).unwrap_or(false);
                let closed = self.document.close(all);
                let mut v = self.editing_json();
                v["closed"] = json!(closed);
                Ok(v)
            }
            "editing.get" => Ok(self.editing_json()),
            // Physics tags for MuJoCo (MJCF).
            "mjcf.get" => {
                let id: Id = param(p, "id")?;
                let o = self
                    .st()
                    .objects
                    .get(&id)
                    .ok_or_else(|| self.domain(&DocError::NoSuchElement))?;
                Ok(json!(o.mjcf.as_deref().cloned().unwrap_or_default()))
            }
            "mjcf.set" => {
                let id: Id = param(p, "id")?;
                let tags: Option<sketch_doc::mjcf::Mjcf> = opt_param(p, "tags")?;
                self.edit(
                    Operation::SetMjcf {
                        object: id,
                        mjcf: tags,
                    },
                    p,
                )?;
                let o = &self.st().objects[&id];
                Ok(json!(o.mjcf.as_deref().cloned().unwrap_or_default()))
            }
            "mjcf.model" => Ok(json!(self.st().mjcf.clone().unwrap_or_default())),
            "mjcf.set_model" => {
                let model: Option<sketch_doc::mjcf::MjcfModel> = opt_param(p, "model")?;
                self.edit(Operation::SetMjcfModel { model }, p)?;
                Ok(json!(self.st().mjcf.clone().unwrap_or_default()))
            }
            "mjcf.export" => {
                // `path` is the model's .xml file; the meshes go into its `meshdir` next to it.
                let path: String = param(p, "path")?;
                let path = Path::new(&path);
                let out = sketch_doc::mjcf::export(self.st(), &sketch_doc::mjcf::model_name(path))
                    .map_err(|e| self.message_error(e.message_id()))?;
                let meshes = out.write(path).map_err(|e| {
                    let mut v = self.message_error("The file cannot be read or written");
                    v["data"]["detail"] = json!(e.to_string());
                    v
                })?;
                let meshes: Vec<String> =
                    meshes.iter().map(|m| m.to_string_lossy().into_owned()).collect();
                Ok(json!({"path": path.to_string_lossy(), "meshes": meshes, "xml": out.xml}))
            }
            "document.query" => {
                let text: String = param(p, "text")?;
                let filter = Filter::default();
                sketch_doc::query::select(self.st(), &text, &filter)
                    .map(|e| json!(e))
                    .map_err(|e| self.selection_error(&SelectionError::Query(e)))
            }
            "document.undo" | "document.redo" => {
                let label = if method == "document.undo" {
                    self.document.undo_labels().last().copied()
                } else {
                    self.document.redo_labels().first().copied()
                };
                let r = if method == "document.undo" {
                    self.document.undo()
                } else {
                    self.document.redo()
                }
                .map_err(|e| self.domain(&e))?;
                let mut v = self.report(r);
                v["label"] = json!(label.map(|l| (self.translate)(&self.locale, l)));
                Ok(v)
            }
            "document.undo_stack" => Ok(json!({
                "undo": self.document.undo_labels(),
                "redo": self.document.redo_labels(),
                "bytes": self.document.undo_bytes(),
            })),
            "document.set_units" => {
                let unit = unit_param(p)?;
                self.edit(Operation::SetUnits { unit }, p)?;
                Ok(json!(unit.symbol()))
            }
            "document.set_pov_scale" => {
                let scale = self.scale_input(p)?;
                self.edit(Operation::SetDefaultScale { scale }, p)?;
                Ok(json!(scale))
            }
            "document.add_box" => {
                let min = vec3(p, "min").unwrap_or(DVec3::ZERO);
                let size = vec3(p, "size")?;
                if size.min_element() <= 0.0 || !size.is_finite() {
                    return Err(invalid_params("size must be positive"));
                }
                let id = self.document.fresh_id();
                let name = p.get("name").and_then(Value::as_str).unwrap_or("Box").to_owned();
                let parent: Option<Id> = opt_param(p, "parent")?;
                self.edit(
                    Operation::AddBody {
                        id,
                        name,
                        mesh: Arc::new(PolyMesh::cuboid(min, size)),
                        parent,
                    },
                    p,
                )?;
                Ok(self.object_json(id))
            }
            "document.move" => {
                let elements: Vec<ElementRef> = match p.get("elements") {
                    Some(_) => param(p, "elements")?,
                    None => self.document.selection.items().iter().copied().collect(),
                };
                let delta = vec3(p, "delta")?;
                let r = self.edit(Operation::Move { elements, delta, via: Vec::new() }, p)?;
                Ok(self.report(r))
            }
            "document.end_drag" => {
                self.document.end_merge();
                Ok(json!(self.document.undo_labels().len()))
            }
            "document.delete" => {
                let elements: Vec<ElementRef> = match p.get("elements") {
                    Some(_) => param(p, "elements")?,
                    None => self.document.selection.items().iter().copied().collect(),
                };
                let r = self.edit(Operation::Delete { elements }, p)?;
                Ok(self.report(r))
            }
            "document.split_edge" => {
                let edge: ElementRef = param(p, "edge")?;
                let ElementRef::Edge { body, a, b } = edge else {
                    return Err(self.domain(&DocError::WrongKind));
                };
                let t = p.get("t").and_then(Value::as_f64).unwrap_or(0.5);
                let next = self.st().mesh(body).map(|m| m.next_vertex);
                let r = self.edit(Operation::SplitEdge { body, a, b, t }, p)?;
                let mut v = self.report(r);
                v["vertex"] = json!(next.map(|v| ElementRef::Vertex { body, v }));
                Ok(v)
            }
            "document.merge_vertices" => {
                let keep: ElementRef = param(p, "keep")?;
                let remove: ElementRef = param(p, "remove")?;
                let (
                    ElementRef::Vertex { body, v: keep },
                    ElementRef::Vertex {
                        body: b2,
                        v: remove,
                    },
                ) = (keep, remove)
                else {
                    return Err(self.domain(&DocError::WrongKind));
                };
                if body != b2 {
                    return Err(self.domain(&DocError::WrongKind));
                }
                let r = self.edit(Operation::MergeVertices { body, keep, remove }, p)?;
                Ok(self.report(r))
            }
            "document.rename" => {
                let element: ElementRef = param(p, "element")?;
                let name: String = param(p, "name")?;
                self.edit(Operation::Rename { element, name }, p)?;
                Ok(json!(true))
            }
            "document.group" => {
                let members: Vec<Id> = param(p, "members")?;
                let id = self.document.fresh_id();
                let name = p.get("name").and_then(Value::as_str).unwrap_or("Group").to_owned();
                self.edit(Operation::Group { id, name, members }, p)?;
                Ok(self.object_json(id))
            }
            "document.ungroup" => {
                let group: Id = param(p, "group")?;
                let r = self.edit(Operation::Ungroup { group }, p)?;
                Ok(self.report(r))
            }
            "document.save" => {
                let path: String = param(p, "path")?;
                file::save(&self.document, Path::new(&path), None)
                    .map_err(|e| self.file_error(&e))?;
                self.document.mark_saved();
                // The saved document's autosave goes; later edits autosave under a new key.
                file::remove_autosave(&self.autosave_key);
                self.autosave_key = file::autosave_key();
                self.path = Some(path.clone());
                Ok(json!({"path": path, "state_hash": self.document.state_hash()}))
            }
            "document.open" => {
                let path: String = param(p, "path")?;
                let doc = file::open(Path::new(&path)).map_err(|e| self.file_error(&e))?;
                self.document = doc;
                self.path = Some(path.clone());
                self.view.sync(&self.document);
                self.view.zoom_extents();
                Ok(json!({"path": path, "state_hash": self.document.state_hash()}))
            }
            "document.autosaves" => Ok(json!(
                // `state_dir`: look in another `$XDG_STATE_HOME` (another profile).
                opt_param::<String>(p, "state_dir")?
                    .map_or_else(file::autosaves, |d| {
                        file::autosaves_in(&Path::new(&d).join("sketchlinux").join("autosave"))
                    })
                    .into_iter()
                    .map(|a| json!({
                        "path": a.path,
                        "modified": a.modified.duration_since(std::time::UNIX_EPOCH)
                            .map_or(0, |d| d.as_secs()),
                    }))
                    .collect::<Vec<_>>()
            )),
            "document.recover" => {
                let path: String = param(p, "path")?;
                let doc = file::open(Path::new(&path)).map_err(|e| self.file_error(&e))?;
                self.document = doc;
                // A recovered document has unsaved changes and no file yet.
                self.document.mark_unsaved();
                self.path = None;
                let _ = std::fs::remove_file(&path);
                self.view.sync(&self.document);
                self.view.zoom_extents();
                Ok(json!({"state_hash": self.document.state_hash()}))
            }
            "document.migrate" => {
                let input: String = param(p, "input")?;
                let output: String = opt_param(p, "output")?.unwrap_or_else(|| input.clone());
                let from = file::migrate(Path::new(&input), Path::new(&output))
                    .map_err(|e| self.file_error(&e))?;
                Ok(json!({"from": from, "to": file::FORMAT_VERSION, "output": output}))
            }
            "component.make" => {
                let members: Vec<Id> = param(p, "members")?;
                let (definition, instance) = (self.document.fresh_id(), self.document.fresh_id());
                let name = p.get("name").and_then(Value::as_str).unwrap_or("Component").to_owned();
                self.edit(
                    Operation::MakeComponent {
                        definition,
                        instance,
                        name,
                        members,
                    },
                    p,
                )?;
                Ok(self.object_json(instance))
            }
            "component.place" => {
                let definition: Id = param(p, "definition")?;
                let t = vec3(p, "translation").unwrap_or(DVec3::ZERO);
                let id = self.document.fresh_id();
                self.edit(
                    Operation::PlaceInstance {
                        id,
                        definition,
                        transform: DAffine3::from_translation(t),
                    },
                    p,
                )?;
                Ok(self.object_json(id))
            }
            // The component library (ROADMAP §7 M2).
            "library.list" => {
                use sketch_doc::library;
                let items = library::items(&self.library_folders);
                let tr = |id: &str| (self.translate)(&self.locale, id);
                let query = p.get("query").and_then(Value::as_str).unwrap_or("");
                let category = p.get("category").and_then(Value::as_str);
                let found: Vec<Value> = library::search(&items, query, &tr)
                    .into_iter()
                    .filter(|i| category.is_none_or(|c| i.category == c))
                    .map(|i| {
                        let (source, path) = match &i.source {
                            library::Source::Bundled => ("bundled", None),
                            library::Source::File(p) => ("file", Some(p.display().to_string())),
                        };
                        json!({
                            "id": i.id, "name": i.name, "label": tr(&i.name),
                            "category": i.category,
                            "category_label": tr(&library::category_label(&i.category)),
                            "source": source, "path": path,
                        })
                    })
                    .collect();
                let categories: Vec<Value> = library::CATEGORIES
                    .iter()
                    .map(|(k, l)| json!({"key": k, "label": tr(l)}))
                    .collect();
                Ok(json!({"items": found, "categories": categories}))
            }
            "library.folders" => Ok(self.library_folders_json()),
            "library.add_folder" => {
                let path = std::path::PathBuf::from(param::<String>(p, "path")?);
                if !path.is_dir() {
                    return Err(self.message_error("The folder does not exist"));
                }
                if !self.library_folders.contains(&path) {
                    self.library_folders.push(path);
                }
                Ok(self.library_folders_json())
            }
            "library.remove_folder" => {
                let path = std::path::PathBuf::from(param::<String>(p, "path")?);
                self.library_folders.retain(|f| *f != path);
                Ok(self.library_folders_json())
            }
            "library.insert" => {
                use sketch_doc::library;
                // `item`: an id from library.list (or a path to a `.skl` file); `at`: a point,
                // default the active plane's origin; the part stands on the active plane.
                let id: String = param(p, "item")?;
                let items = library::items(&self.library_folders);
                let item = match library::find(&items, &id) {
                    Some(i) => i.clone(),
                    None if id.ends_with(".skl") && std::path::Path::new(&id).is_file() => {
                        library::LibraryItem {
                            id: id.clone(),
                            name: library::display_name(
                                &std::path::Path::new(&id)
                                    .file_stem()
                                    .unwrap_or_default()
                                    .to_string_lossy(),
                            ),
                            category: String::new(),
                            source: library::Source::File(id.clone().into()),
                        }
                    }
                    None => {
                        return Err(self.message_error(library::LibraryError::NoSuchItem.message_id()));
                    }
                };
                let part = library::load(&item).map_err(|e| self.message_error(e.message_id()))?;
                let plane = self.document.active_plane().clone();
                let frame = plane.frame();
                let at = match p.get("at") {
                    None | Some(Value::Null) => plane.origin,
                    Some(v) => match construction_input(v, self.st().unit)? {
                        Input::Point(x) => x,
                        _ => return Err(invalid_params("at: [x, y, z] or a text")),
                    },
                };
                let name = match p.get("name").and_then(Value::as_str) {
                    Some(n) => n.to_owned(),
                    None => (self.translate)(&self.locale, &item.name),
                };
                let (op, instance) = self.document.plan_library_insert(
                    &item,
                    &part,
                    &name,
                    library::placement(&frame, at),
                );
                let reused = matches!(op, Operation::PlaceInstance { .. });
                self.edit(op, p)?;
                self.pick(
                    PickMethod::Elements {
                        elements: vec![ElementRef::Object(instance)],
                        how: "library".into(),
                    },
                    &json!({"operator": "replace"}),
                )?;
                let definition = match self.st().objects.get(&instance).map(|o| &o.kind) {
                    Some(sketch_doc::ObjectKind::Instance { definition }) => *definition,
                    _ => Id(0),
                };
                let mut v = self.object_json(instance);
                v["definition"] = json!(definition);
                v["reused"] = json!(reused);
                v["size"] = json!(part.size.to_array());
                Ok(v)
            }
            "component.instances" => {
                let definition: Id = param(p, "definition")?;
                if !self.st().definitions.contains_key(&definition) {
                    return Err(self.domain(&DocError::NoSuchElement));
                }
                Ok(json!({
                    "definition": definition,
                    "name": self.st().definitions[&definition].name,
                    "instances": self.st().instances_of(definition),
                    "children": self.st().children(Some(definition))
                        .into_iter().map(|c| self.object_json(c)).collect::<Vec<_>>(),
                }))
            }
            "component.make_unique" => {
                let instance: Id = param(p, "instance")?;
                let Some(ObjectKind::Instance { definition: old }) =
                    self.st().objects.get(&instance).map(|o| o.kind.clone())
                else {
                    return Err(self.domain(&DocError::WrongKind));
                };
                let n = self.st().children(Some(old)).len();
                let definition = self.document.fresh_id();
                let copies = (0..n).map(|_| self.document.fresh_id()).collect();
                self.edit(
                    Operation::MakeUnique {
                        instance,
                        definition,
                        copies,
                    },
                    p,
                )?;
                Ok(self.object_json(instance))
            }
            "tag.create" => {
                let name: String = param(p, "name")?;
                let id = self.document.fresh_id();
                self.edit(Operation::CreateTag { id, name }, p)?;
                Ok(json!(id))
            }
            "tag.list" => Ok(json!(
                self.st()
                    .tags
                    .iter()
                    .map(|(id, t)| json!({"id": id, "name": t.name, "visible": t.visible, "locked": t.locked}))
                    .collect::<Vec<_>>()
            )),
            "tag.assign" => {
                let objects: Vec<Id> = param(p, "objects")?;
                let tags: Vec<Id> = param(p, "tags")?;
                self.edit(Operation::SetTags { objects, tags }, p)?;
                Ok(json!(true))
            }
            "tag.set_visible" => {
                let tag: Id = param(p, "tag")?;
                let visible: bool = param(p, "visible")?;
                let r = self.edit(Operation::SetTagVisible { tag, visible }, p)?;
                Ok(self.report(r))
            }
            "tag.set_locked" => {
                let tag: Id = param(p, "tag")?;
                let locked: bool = param(p, "locked")?;
                let r = self.edit(Operation::SetTagLocked { tag, locked }, p)?;
                Ok(self.report(r))
            }
            "timeline.features" => Ok(self.feature_json()),
            "timeline.rollback_to" => {
                let count: usize = param(p, "count")?;
                let r = self.document.rollback_to(count).map_err(|e| self.domain(&e))?;
                Ok(self.report(r))
            }
            "timeline.suppress" => {
                let feature: Id = param(p, "feature")?;
                let suppressed = p.get("suppressed").and_then(Value::as_bool).unwrap_or(true);
                let r = self
                    .document
                    .suppress(feature, suppressed)
                    .map_err(|e| self.domain(&e))?;
                Ok(self.report(r))
            }
            "timeline.edit" => {
                let feature: Id = param(p, "feature")?;
                let f = self
                    .document
                    .timeline()
                    .features
                    .iter()
                    .find(|f| f.id == feature)
                    .ok_or_else(|| self.domain(&DocError::NoSuchElement))?;
                let mut op = serde_json::to_value(&f.op).map_err(|e| invalid_params(&e.to_string()))?;
                let name = f.op.name();
                if let (Some(Value::Object(inner)), Some(Value::Object(changes))) =
                    (op.get_mut(&name), p.get("params"))
                {
                    for (k, v) in changes {
                        inner.insert(k.clone(), v.clone());
                    }
                }
                let op: Operation =
                    serde_json::from_value(op).map_err(|e| invalid_params(&e.to_string()))?;
                let r = self
                    .document
                    .edit_feature(feature, op)
                    .map_err(|e| self.domain(&e))?;
                Ok(self.report(r))
            }
            "timeline.delete" => {
                let feature: Id = param(p, "feature")?;
                let r = self
                    .document
                    .delete_feature(feature)
                    .map_err(|e| self.domain(&e))?;
                Ok(self.report(r))
            }
            "timeline.set_parametric" => {
                self.document.parametric = param(p, "parametric")?;
                Ok(json!(self.document.parametric))
            }
            "selection.get" => Ok(self.selection_json()),
            "selection.soft" => Ok(self.st().soft.as_ref().map_or(Value::Null, |s| soft_json(self.st(), s))),
            "selection.set_soft" => {
                let soft = self.soft_input(p)?;
                if Some(&soft) != self.st().soft.as_ref() {
                    self.edit(Operation::SetSoftSelection { soft }, p)?;
                }
                Ok(self.st().soft.as_ref().map_or(Value::Null, |s| soft_json(self.st(), s)))
            }
            "selection.clear_soft" => {
                if self.st().soft.is_some() {
                    self.edit(Operation::ClearSoftSelection, p)?;
                }
                Ok(Value::Null)
            }
            "selection.soft_weights" => {
                let all = p.get("all").and_then(Value::as_bool).unwrap_or(false);
                let items: Vec<ElementRef> = self.document.selection.items().iter().copied().collect();
                let bodies = (!all && !items.is_empty()).then(|| self.st().bodies_of(&items));
                Ok(json!(
                    self.st()
                        .soft_weights(bodies.as_ref())
                        .into_iter()
                        .map(|(e, w)| json!({"element": e, "weight": w}))
                        .collect::<Vec<_>>()
                ))
            }
            "selection.pick" => {
                let method = if p.get("elements").is_some() {
                    PickMethod::Elements {
                        elements: param(p, "elements")?,
                        how: p.get("how").and_then(Value::as_str).unwrap_or("script").into(),
                    }
                } else {
                    param(p, "method")?
                };
                self.pick(method, p)
            }
            "selection.region" => {
                let region: sketch_doc::Region = param(p, "region")?;
                let vp = viewport_param(p);
                self.view.sync(&self.document);
                let elements = sketch_doc::pick::region_pick(
                    self.st(),
                    &self.view.camera,
                    [vp[0], vp[1]],
                    &region,
                    &self.document.selection.filter,
                );
                let how = region.how().to_owned();
                self.pick(PickMethod::Elements { elements, how }, p)
            }
            "selection.query" => {
                let text: String = param(p, "text")?;
                self.pick(PickMethod::Query { text }, p)
            }
            "selection.slab" => {
                let slab = sketch_doc::pick::SlabPick::of_section(self.st())
                    .ok_or_else(|| self.message_error("The slab needs a valid plane vector"))?;
                let crossing = p.get("crossing").and_then(Value::as_bool).unwrap_or(false);
                self.pick(PickMethod::Slab { slab, crossing }, p)
            }
            "selection.clear" => {
                let st = self.document.state().clone();
                self.document.selection.clear(&st);
                self.document.selection_changed();
                Ok(self.selection_json())
            }
            "selection.set_filter" => {
                let names: Vec<String> = param(p, "kinds")?;
                let kinds = names
                    .iter()
                    .map(|n| Kind::parse(n).ok_or_else(|| invalid_params(&format!("unknown kind {n}"))))
                    .collect::<Result<Vec<_>, _>>()?;
                self.document.selection.filter = Filter::of(kinds);
                Ok(self.selection_json())
            }
            "selection.set_sticky" => {
                self.document.selection.sticky = operator_param(p)?;
                Ok(self.selection_json())
            }
            "selection.set_scope" => {
                // In the section scope the slab is shown (Highlight when no mode shows it), so
                // that what pointing can reach is visible.
                let text: String = param(p, "scope")?;
                let scope = sketch_doc::Scope::parse(&text)
                    .ok_or_else(|| invalid_params("scope: free or in_section"))?;
                if scope == sketch_doc::Scope::InSection
                    && sketch_render::SectionMode::effective(
                        &self.st().section.mode,
                        self.st().section.isolate,
                    ) == sketch_render::SectionMode::Off
                {
                    let mut section = self.st().section.clone();
                    section.mode = "highlight".into();
                    self.edit(Operation::SetSection { section }, p)?;
                }
                self.document.selection.scope = scope;
                Ok(self.selection_json())
            }
            "selection.history" => Ok(json!(
                self.document
                    .selection
                    .history()
                    .iter()
                    .map(|s| json!({
                        "method": s.method.name(), "operator": s.operator.name(),
                        "filter": s.filter.0.iter().map(|k| k.name()).collect::<Vec<_>>(),
                        "count": s.count, "enabled": s.enabled,
                        "slab": match &s.method {
                            PickMethod::Slab { slab, crossing } => json!({
                                "origin": slab.origin.to_array(),
                                "pov": [slab.pov.x, slab.pov.y, slab.pov.z],
                                "depth": slab.depth, "placement": slab.placement.name(),
                                "crossing": crossing,
                            }),
                            _ => Value::Null,
                        },
                    }))
                    .collect::<Vec<_>>()
            )),
            "selection.undo_step" | "selection.redo_step" => {
                let r = if method == "selection.undo_step" {
                    self.document.selection.undo_step()
                } else {
                    self.document.selection.redo_step()
                };
                r.map_err(|e| self.selection_error(&e))?;
                let st = self.document.state().clone();
                let vanished = self.document.selection.prune(&st);
                self.document.selection_changed();
                let mut v = self.selection_json();
                v["vanished"] = json!(vanished);
                Ok(v)
            }
            "selection.edit_step" => {
                let index: usize = param(p, "index")?;
                let st = self.document.state().clone();
                let mut vanished = Vec::new();
                if let Some(enabled) = p.get("enabled").and_then(Value::as_bool) {
                    vanished = self
                        .document
                        .selection
                        .set_step_enabled(&st, index, enabled)
                        .map_err(|e| self.selection_error(&e))?;
                }
                if let Some(op) = operator_param(p)? {
                    vanished.extend(
                        self.document
                            .selection
                            .set_step_operator(&st, index, op)
                            .map_err(|e| self.selection_error(&e))?,
                    );
                }
                self.document.selection_changed();
                let mut v = self.selection_json();
                v["vanished"] = json!(vanished);
                Ok(v)
            }
            "set.create" => {
                let name: String = param(p, "name")?;
                let live = p.get("live").and_then(Value::as_bool).unwrap_or(false);
                let recipe = match p.get("query").and_then(Value::as_str) {
                    Some(text) => SetRecipe::Query { text: text.into() },
                    None if live => SetRecipe::Steps {
                        steps: self.document.selection.history().to_vec(),
                    },
                    None => SetRecipe::Static {
                        elements: self.document.selection.items().iter().copied().collect(),
                    },
                };
                if let SetRecipe::Query { text } = &recipe {
                    sketch_doc::query::parse(text)
                        .map_err(|e| self.selection_error(&SelectionError::Query(e)))?;
                }
                let id = self.document.fresh_id();
                self.edit(Operation::CreateSet { id, name, recipe }, p)?;
                Ok(json!(id))
            }
            "set.list" => Ok(json!(
                self.st()
                    .sets
                    .iter()
                    .map(|(id, s)| json!({"id": id, "name": s.name, "live": s.recipe.is_live()}))
                    .collect::<Vec<_>>()
            )),
            "set.elements" => {
                let set: Id = param(p, "set")?;
                sketch_doc::selection::set_elements(self.st(), set)
                    .map(|e| json!(e))
                    .map_err(|e| self.selection_error(&e))
            }
            "set.apply" => {
                let set: Id = param(p, "set")?;
                self.pick(PickMethod::Set { set }, p)
            }
            "set.delete" => {
                let set: Id = param(p, "set")?;
                self.edit(Operation::DeleteSet { set }, p)?;
                Ok(json!(true))
            }
            _ => Err(json!({"code": -32601, "message": format!("Method not found: {method}")})),
        }
    }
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

    fn call(h: &mut Host, method: &str, params: Value) -> Value {
        h.handle(&json!({"jsonrpc":"2.0","id":1,"method":method,"params":params}))
            .unwrap()
    }

    #[test]
    fn set_pov_and_undo() {
        let mut h = host();
        let r = call(&mut h, "plane.set_pov", json!({"pov":[0,0,100]}));
        let n = r["result"]["normal"].as_array().unwrap();
        assert!((n[0].as_f64().unwrap() + std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-12);
        let r = call(&mut h, "document.undo", json!({}));
        assert_eq!(r["result"]["label"], json!("Change plane vector"));
    }

    #[test]
    fn named_planes_over_rpc() {
        let mut h = host();
        let r = call(
            &mut h,
            "plane.add",
            json!({"name": "Roof", "text": "0; 0; 100", "origin": [0, 0, 3000]}),
        );
        let id = r["result"]["id"].clone();
        assert_eq!(r["result"]["active"], json!(false));
        assert_eq!(r["result"]["pov"], json!([0.0, 0.0, 100.0]));
        let r = call(&mut h, "plane.set_active", json!({"plane": id}));
        assert_eq!(r["result"]["active"], json!(true));
        let r = call(&mut h, "plane.set_origin", json!({"origin": [1, 2, 3]}));
        assert_eq!(r["result"]["origin"], json!([1.0, 2.0, 3.0]));
        assert_eq!(
            call(&mut h, "plane.list", json!({}))["result"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        let r = call(
            &mut h,
            "document.delete",
            json!({"elements": [{"plane": 1}]}),
        );
        assert_eq!(
            r["error"]["message"],
            json!("The floor plan cannot be deleted")
        );
        call(
            &mut h,
            "document.delete",
            json!({"elements": [{"plane": id}]}),
        );
        assert_eq!(
            call(&mut h, "plane.active", json!({}))["result"]["id"],
            json!(1)
        );
        let r = call(&mut h, "plane.get", json!({"plane": 999}));
        assert!(r["error"].is_object());
        let r = call(&mut h, "plane.add", json!({"origin": "up"}));
        assert_eq!(r["error"]["code"], json!(-32602));
        let r = call(&mut h, "pov.parse", json!({"text": "12,5; 0; 0"}));
        assert_eq!(r["result"]["pov"], json!([12.5, 0.0, 0.0]));
    }

    #[test]
    fn scale_of_100_percent_over_rpc() {
        let mut h = host();
        let r = call(
            &mut h,
            "plane.set_pov_text",
            json!({"text": "0; 0; 100; 2 m"}),
        );
        assert_eq!(r["result"]["scale"], json!(2000.0));
        let v = r["result"]["vector"].as_array().unwrap();
        assert!((v[0].as_f64().unwrap() + 2000.0).abs() < 1e-9);
        let len = r["result"]["vector_length"].as_f64().unwrap();
        assert!((len - 2000.0 * std::f64::consts::SQRT_2).abs() < 1e-9);
        let r = call(&mut h, "units.parse", json!({"text": "50 %"}));
        assert_eq!(r["result"], json!(1000.0));
        let r = call(&mut h, "plane.set_scale", json!({"text": "0 m"}));
        assert_eq!(
            r["error"]["message"],
            json!("The scale of 100 % must be a positive length, e.g. 100 mm")
        );
        let r = call(&mut h, "plane.set_scale", json!({"scale": -1.0}));
        assert!(r["error"].is_object());
        let r = call(&mut h, "document.set_pov_scale", json!({"text": "1 m"}));
        assert_eq!(r["result"], json!(1000.0));
        let r = call(&mut h, "plane.add", json!({"name": "A"}));
        assert_eq!(r["result"]["scale"], json!(1000.0));
        assert_eq!(
            call(&mut h, "document.info", json!({}))["result"]["pov_scale"],
            json!(1000.0)
        );
        let r = call(&mut h, "pov.parse", json!({"text": "scale 2 m"}));
        assert_eq!(
            r["result"],
            json!({"pov": null, "scale": 2000.0, "origin": null})
        );
    }

    #[test]
    fn a_reset_document_never_reuses_the_renderer_cache_of_another_mesh() {
        // Regression: the reset view restarted its revisions at 1, so the cached silhouette
        // adjacency of the cylinder was used for the torus (index out of bounds).
        let mut h = host();
        for sample in ["cylinder", "torus", "vase"] {
            call(&mut h, "reset", json!({}));
            call(&mut h, "scene.load_sample", json!({"name": sample}));
            let path = std::env::temp_dir().join(format!("sketchlinux-reset-{sample}.png"));
            let r = call(
                &mut h,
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
        call(&mut h, "reset", json!({"locale":"pl"}));
        let r = call(&mut h, "plane.set_pov", json!({"pov":[-100,0,0]}));
        assert_eq!(r["error"]["code"], json!(DOMAIN_ERROR));
        assert_eq!(r["error"]["message"], json!("Wektor ma zerową długość"));
        assert_eq!(
            r["error"]["data"]["message_id"],
            json!("The vector has zero length")
        );
    }

    #[test]
    fn box_faces_move_and_selection_undo() {
        let mut h = host();
        let b = call(&mut h, "scene.load_sample", json!({"name": "box"}))["result"]["body"].clone();
        let top = json!({"face": {"body": b, "f": 5}});
        call(&mut h, "selection.pick", json!({"elements": [top]}));
        let r = call(&mut h, "document.move", json!({"delta": [0, 0, 10]}));
        assert!(r.get("result").is_some(), "{r}");
        call(
            &mut h,
            "selection.pick",
            json!({"elements": [{"face": {"body": b, "f": 4}}], "operator": "add"}),
        );
        assert_eq!(
            call(&mut h, "selection.get", json!({}))["result"]["count"],
            json!(2)
        );
        call(&mut h, "selection.undo_step", json!({}));
        assert_eq!(
            call(&mut h, "selection.get", json!({}))["result"]["items"],
            json!([top])
        );
        let f = call(&mut h, "timeline.features", json!({}));
        assert_eq!(f["result"]["features"][0]["name"], json!("move"));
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

    /// A temporary folder with one `.skl` part: a 10 × 20 × 30 mm box at (5, 5, 5).
    fn part_folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("skl-rpc-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("garden")).unwrap();
        let mut doc = Document::new();
        let id = doc.fresh_id();
        doc.apply(Operation::AddBody {
            id,
            name: "House".into(),
            mesh: Arc::new(sketch_doc::PolyMesh::cuboid(
                DVec3::splat(5.0),
                DVec3::new(10.0, 20.0, 30.0),
            )),
            parent: None,
        })
        .unwrap();
        file::save(&doc, &dir.join("garden/bird_house.skl"), None).unwrap();
        std::fs::write(dir.join("broken.skl"), "not a zip").unwrap();
        dir
    }

    #[test]
    fn library_lists_filters_and_translates() {
        let mut h = Host::new(
            "pl",
            Box::new(|_, id| match id {
                "Chair" => "Krzesło".into(),
                "Furniture" => "Meble".into(),
                other => other.into(),
            }),
        );
        let r = call(&mut h, "library.list", json!({}))["result"].clone();
        let bundled = r["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| i["source"] == json!("bundled"))
            .count();
        assert_eq!(bundled, 100);
        assert_eq!(r["categories"].as_array().unwrap().len(), 7);
        assert_eq!(
            r["categories"][0],
            json!({"key": "furniture", "label": "Meble"})
        );
        let r = call(&mut h, "library.list", json!({"query": "krzes"}))["result"].clone();
        assert_eq!(
            r["items"],
            json!([{"id": "furniture/chair", "name": "Chair", "label": "Krzesło",
                    "category": "furniture", "category_label": "Meble",
                    "source": "bundled", "path": null}])
        );
        let r = call(&mut h, "library.list", json!({"category": "vehicles"}))["result"].clone();
        assert_eq!(r["items"].as_array().unwrap().len(), 9);
        let r = call(
            &mut h,
            "library.list",
            json!({"query": "chair", "category": "food"}),
        );
        assert_eq!(r["result"]["items"], json!([]));
    }

    #[test]
    fn library_insert_places_selects_and_reuses() {
        let mut h = host();
        // At a typed point; the part stands on the floor plan.
        let r = call(
            &mut h,
            "library.insert",
            json!({"item": "furniture/chair", "at": "100; 50; 0"}),
        )["result"]
            .clone();
        assert_eq!(r["kind"], json!("instance"));
        assert_eq!(r["name"], json!("Chair"));
        assert_eq!(r["library"], json!("furniture/chair"));
        assert_eq!(r["reused"], json!(false));
        assert_eq!(r["translation"], json!([100.0, 50.0, 0.0]));
        let (min, max) = (&r["bounds"]["min"], &r["bounds"]["max"]);
        assert_eq!(min[2], json!(0.0));
        let size: Vec<f64> = (0..3)
            .map(|i| max[i].as_f64().unwrap() - min[i].as_f64().unwrap())
            .collect();
        assert_eq!(json!(size), r["size"]);
        let first = r["id"].clone();
        let definition = r["definition"].clone();
        assert_eq!(
            call(&mut h, "selection.get", json!({}))["result"]["items"],
            json!([{"object": first}])
        );
        // Again, at the plane's origin: the same definition. `name` names a new component
        // only; another instance carries the component's name, as with `component.place`.
        let r = call(
            &mut h,
            "library.insert",
            json!({"item": "furniture/chair", "name": "Second", "at": null}),
        )["result"]
            .clone();
        assert_eq!(r["reused"], json!(true));
        assert_eq!(r["definition"], definition);
        assert_eq!(r["name"], json!("Chair"));
        assert_eq!(r["translation"], json!([0.0, 0.0, 0.0]));
        let undo = call(&mut h, "document.undo", json!({}));
        assert_eq!(undo["result"]["label"], json!("Place instance"));
        let undo = call(&mut h, "document.undo", json!({}));
        assert_eq!(undo["result"]["label"], json!("Insert component"));
        assert_eq!(h.st().objects.len(), 0);
        assert!(h.st().definitions.is_empty());
    }

    #[test]
    fn library_insert_refuses_bad_items_and_points() {
        let mut h = host();
        let r = call(
            &mut h,
            "library.insert",
            json!({"item": "furniture/unicorn"}),
        );
        assert_eq!(
            r["error"]["message"],
            json!("There is no such part in the library")
        );
        let r = call(&mut h, "library.insert", json!({}));
        assert_eq!(r["error"]["code"], json!(-32602));
        let r = call(
            &mut h,
            "library.insert",
            json!({"item": "kitchen/mug", "at": {"x": 1}}),
        );
        assert_eq!(r["error"]["code"], json!(-32602));
        let r = call(
            &mut h,
            "library.insert",
            json!({"item": "/no/such/part.skl"}),
        );
        assert_eq!(
            r["error"]["message"],
            json!("There is no such part in the library")
        );
        assert!(h.st().objects.is_empty());
    }

    #[test]
    fn library_folders_add_insert_and_remove() {
        let dir = part_folder("folders");
        let mut h = host();
        let before = call(&mut h, "library.folders", json!({}))["result"]
            .as_array()
            .unwrap()
            .len();
        let r = call(
            &mut h,
            "library.add_folder",
            json!({"path": dir.join("missing").display().to_string()}),
        );
        assert_eq!(r["error"]["message"], json!("The folder does not exist"));
        let path = dir.display().to_string();
        let r = call(&mut h, "library.add_folder", json!({"path": path}));
        let folders = r["result"].as_array().unwrap();
        assert_eq!(folders.len(), before + 1);
        assert_eq!(folders[before], json!({"path": path, "exists": true}));
        // Adding it twice keeps one entry.
        let r = call(&mut h, "library.add_folder", json!({"path": path}));
        assert_eq!(r["result"].as_array().unwrap().len(), before + 1);
        let r = call(&mut h, "library.list", json!({"query": "bird"}))["result"].clone();
        let part = dir.join("garden/bird_house.skl").display().to_string();
        assert_eq!(r["items"][0]["source"], json!("file"));
        assert_eq!(r["items"][0]["path"], json!(part));
        assert_eq!(r["items"][0]["category_label"], json!("Garden and nature"));
        // A user part stands on its bottom centre, whatever the file holds.
        let r = call(&mut h, "library.insert", json!({"item": part}))["result"].clone();
        assert_eq!(r["name"], json!("Bird house"));
        assert_eq!(
            r["bounds"],
            json!({"min": [-5.0, -10.0, 0.0], "max": [5.0, 10.0, 30.0]})
        );
        let broken = dir.join("broken.skl").display().to_string();
        let r = call(&mut h, "library.insert", json!({"item": broken}));
        assert_eq!(
            r["error"]["message"],
            json!("The file is not a SketchLinux document")
        );
        let r = call(&mut h, "library.remove_folder", json!({"path": path}));
        assert_eq!(r["result"].as_array().unwrap().len(), before);
        let r = call(&mut h, "library.list", json!({"query": "bird"}));
        assert_eq!(r["result"]["items"], json!([]));
        // A path to a `.skl` file still inserts, outside any library folder.
        let r = call(&mut h, "library.insert", json!({"item": part}));
        assert_eq!(r["result"]["reused"], json!(true));
        // `reset` forgets the folders added.
        call(&mut h, "library.add_folder", json!({"path": path}));
        call(&mut h, "reset", json!({}));
        let r = call(&mut h, "library.folders", json!({}));
        assert_eq!(r["result"].as_array().unwrap().len(), before);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
