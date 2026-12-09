// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The 3D viewport: renders the object with Vulkan and shows it as a dma-buf texture (CPU copy
//! as the fallback), orbits with the quaternion trackball about the point under the cursor,
//! pans, zooms, animates views with slerp, pre-highlights what a click would pick and selects
//! it (ROADMAP §3.14–3.15, §5.3).

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use adw::prelude::*;
use glam::{DQuat, DVec3};
use gtk::{gdk, glib};
use sketch_core::camera::{DragStart, look_at_plane_from, slerp, view_transition_ms};
use sketch_core::construction::{
    GizmoChange, GizmoHandle, Ray, gizmo_drag, gizmo_handle_at, gizmo_shapes, gizmo_size,
    transform_gizmo_shapes,
};
use sketch_core::{Camera, CubeView, Frame, OrbitMode, Pov, Slab, Unit};
use sketch_doc::{
    DocError, Document, EditReport, ElementRef, FrameSource, Operation, Operator, PickMethod,
    Section, SelectionError, SoftSelection, ToolFrame, TransformKind,
};
use sketch_render::{
    Element, ElementKind, FrameOutput, OffscreenRenderer, Scene, SectionMode, SoftOverlay, Theme,
    Transfer, grid_extent,
};

/// Pointer movement (pixels) before a press becomes a drag rather than a click.
const DRAG_THRESHOLD: f64 = 3.0;
/// Pick radius for hover and clicks (pixels).
const PICK_RADIUS: u32 = 6;

/// A drag on the transform gizmo (Modify tab): the handle, the gizmo's frame and the pointer
/// ray at the press, what is transformed, and whether a step is applied for the preview.
#[derive(Debug, Clone)]
struct TransformDrag {
    handle: GizmoHandle,
    frame: Frame,
    press: Ray,
    elements: Vec<ElementRef>,
    applied: bool,
    copies: Vec<ElementRef>,
}

/// An active pointer drag.
#[derive(Clone, Copy)]
struct DragState {
    start: DragStart,
    x0: f64,
    y0: f64,
    pan: bool,
    moving: bool,
    last: (f64, f64),
    modifiers: gdk::ModifierType,
    /// Rubber-band selection instead of orbiting.
    band: bool,
}

/// Milliseconds since the program started (clock for merging continuous edits).
pub fn now_ms() -> u64 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// The operator of a click or drag from its modifier keys (ROADMAP §3.4): Shift adds,
/// Ctrl toggles, Ctrl+Shift subtracts, Alt intersects; none uses the sticky operator.
pub fn operator_of(modifiers: gdk::ModifierType) -> Option<Operator> {
    let ctrl = modifiers.contains(gdk::ModifierType::CONTROL_MASK);
    let shift = modifiers.contains(gdk::ModifierType::SHIFT_MASK);
    let alt = modifiers.contains(gdk::ModifierType::ALT_MASK);
    match (ctrl, shift, alt) {
        (_, _, true) => Some(Operator::Intersect),
        (true, true, _) => Some(Operator::Subtract),
        (true, false, _) => Some(Operator::Toggle),
        (false, true, _) => Some(Operator::Add),
        _ => None,
    }
}

/// Everything the viewport draws and how it is looked at.
pub struct ViewState {
    /// The open document.
    pub doc: Document,
    /// Its drawable scene with the maps to stable ids.
    pub doc_scene: sketch_doc::Scene,
    model_revision: Option<u64>,
    /// The editing path the scene was built for (ROADMAP §7 M3.12).
    editing: Vec<sketch_doc::Id>,
    /// Triangles outside the open group or component, drawn dimmed.
    dimmed: Vec<u32>,
    /// Display name of the document (file name or sample name; empty when untitled).
    pub name: String,
    /// Its file, once saved or opened.
    pub path: Option<std::path::PathBuf>,
    pub revision: u64,
    pub camera: Camera,
    pub mode: SectionMode,
    pub slab_depth: f64,
    /// Angles of the active sketch plane about the world axes (degrees; zero = floor plan).
    pub plane_angles: DVec3,
    /// Scale of 100 % of the active plane (mm).
    pub plane_scale: f64,
    /// Origin of the active plane (mm).
    pub plane_origin: DVec3,
    /// Draw the grid of the active plane.
    pub plane_grid: bool,
    /// Show the plane gizmo (while the Plane tab is open).
    pub gizmo: bool,
    /// The gizmo moves and turns the section slab instead of the plane (Section tab).
    pub slab_gizmo: bool,
    /// The gizmo moves and turns the tool frame instead of the plane (Modify tab).
    pub frame_gizmo: bool,
    /// The active modelling tool ("select" when none).
    pub tool: String,
    /// The next click in the view sets the origin of the active plane.
    pub pick_origin: bool,
    /// The gizmo handle being dragged, with the plane's frame and the pointer ray at the press.
    gizmo_drag: Option<(GizmoHandle, Frame, Ray)>,
    /// A drag on the transform gizmo, previewed by applying it (and undoing the previous step).
    transform_drag: Option<TransformDrag>,
    /// The gizmo handle under the pointer, drawn highlighted.
    pub gizmo_hover: Option<GizmoHandle>,
    /// Transforms keep the original and change a copy (the Copy toggle of the Modify tab).
    pub copy: bool,
    /// Weighted points of the soft selection (world position, weight).
    pub soft_points: Vec<(DVec3, f64)>,
    /// Draw the soft selection's heat map and radius rings.
    pub heat_map: bool,
    /// "Selected elsewhere" points and ghosts of earlier slab positions (ROADMAP §3.15).
    pub see_through: sketch_doc::overlay::SeeThrough,
    elsewhere: Vec<DVec3>,
    /// The radius ring being dragged: 0 inner, 1 outer.
    ring_drag: Option<usize>,
    /// Display and input unit.
    pub unit: Unit,
    /// The unit angles are typed and shown in (stored in degrees).
    pub angle_unit: sketch_core::AngleUnit,
    /// UI language (for accessible descriptions).
    pub locale: String,
    /// The 3D view's accessible description (the plane and its gizmo).
    pub description: String,
    pub theme: Theme,
    pub horizon: bool,
    pub silhouettes: bool,
    pub grid: bool,
    pub orbit_about_cursor: bool,
    /// Left drag draws a rubber band (B) instead of orbiting.
    pub box_select: bool,
    /// The rubber band being drawn (logical pixels).
    pub band: Option<((f64, f64), (f64, f64))>,
    /// Highlighted buffer elements of the selection.
    pub selected: Vec<Element>,
    pub hovered: Option<Element>,
    renderer: Option<OffscreenRenderer>,
    pointer: (f64, f64),
    drag: Option<DragState>,
    /// Logical size of the widget.
    size: (i32, i32),
    scale: f64,
    pub device: String,
    pub renderer_error: Option<String>,
    pub last_frame_ms: f64,
    pub transfer: Option<Transfer>,
}

impl ViewState {
    fn slab(&self) -> Option<Slab> {
        self.doc.state().section_slab()
    }

    /// The cut drawn: the section slab and mode, or the active section plane in Cut mode while
    /// no section mode is on (ROADMAP §7 M3.8).
    fn cut(&self) -> (Option<Slab>, SectionMode) {
        let st = self.doc.state();
        match (
            self.mode,
            st.active_section_plane
                .and_then(|id| st.section_planes.get(&id)),
        ) {
            (SectionMode::Off, Some(plane)) => (plane.slab(), SectionMode::Cut),
            (mode, _) => (self.slab(), mode),
        }
    }

    /// Frames the whole object (or the grid of an empty document).
    pub fn zoom_extents(&mut self) {
        let (c, r) = self.bounds();
        self.camera.zoom_extents(c, r);
    }

    /// Bounding sphere of the object, or of a default work area when empty.
    pub fn bounds(&self) -> (DVec3, f64) {
        if self.doc_scene.mesh.positions.is_empty() {
            (DVec3::ZERO, 50.0)
        } else {
            self.doc_scene.mesh.bounding_sphere()
        }
    }

    /// Whether the document has no objects.
    pub fn is_empty(&self) -> bool {
        self.doc.state().objects.is_empty()
    }

    /// Replaces the document and frames it.
    pub fn set_document(&mut self, doc: Document, name: &str, path: Option<std::path::PathBuf>) {
        self.doc = doc;
        self.name = name.to_owned();
        self.path = path;
        self.model_revision = None;
        self.hovered = None;
        self.sync();
        self.zoom_extents();
    }

    /// Brings the drawable scene, the highlight and the mirrored settings up to date with
    /// the document.
    pub fn sync(&mut self) {
        if self.model_revision != Some(self.doc.model_revision())
            || self.editing != self.doc.editing()
        {
            self.doc_scene = sketch_doc::Scene::build(self.doc.state(), self.doc.editing());
            self.editing = self.doc.editing().to_vec();
            self.dimmed = self.doc_scene.dimmed();
            self.model_revision = Some(self.doc.model_revision());
            // Process-wide, so that the renderer never reuses a cache of another mesh.
            static REVISIONS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
            self.revision = REVISIONS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            self.hovered = None;
        }
        let st = self.doc.state();
        self.plane_angles = self.doc.active_plane().angles;
        self.plane_scale = self.doc.active_plane().scale;
        self.plane_origin = self.doc.active_plane().origin;
        self.unit = st.unit;
        self.mode = SectionMode::effective(&st.section.mode, st.section.isolate);
        self.slab_depth = st.section.depth;
        self.soft_points = if st.soft.is_some() {
            let items: Vec<ElementRef> = self.doc.selection.items().iter().copied().collect();
            let bodies = (!items.is_empty()).then(|| st.bodies_of(&items));
            st.soft_points(bodies.as_ref())
                .into_iter()
                .map(|(_, p, w)| (p, w))
                .collect()
        } else {
            Vec::new()
        };
        let (tri, ver, edg) = self.doc_scene.highlight(self.doc.selection.items());
        let el = |kind, index| Element { kind, index };
        self.selected = tri
            .into_iter()
            .map(|i| el(ElementKind::Face, i))
            .chain(ver.into_iter().map(|i| el(ElementKind::Vertex, i)))
            .chain(edg.into_iter().map(|i| el(ElementKind::Edge, i)))
            .collect();
        // While the slab is shown, selected vertices outside it get the "selected elsewhere"
        // marker instead of the plain one. A hidden slab marks nothing: diamonds about an
        // invisible slab read as stray copies of the model.
        let slab =
            sketch_doc::overlay::slab_in_use(self.doc.state(), &self.doc.selection).filter(|_| {
                SectionMode::parse(&self.doc.state().section.mode)
                    .is_some_and(|m| m != SectionMode::Off)
            });
        self.see_through = sketch_doc::overlay::see_through(
            self.doc.state(),
            &self.doc.selection,
            slab.as_ref(),
            None,
        );
        if let Some(slab) = slab {
            let positions = &self.doc_scene.mesh.positions;
            self.selected.retain(|e| {
                e.kind != ElementKind::Vertex
                    || positions
                        .get(e.index as usize)
                        .is_none_or(|p| slab.contains(*p))
            });
        }
        self.elsewhere = self.see_through.elsewhere.iter().map(|m| m.point).collect();
    }

    /// Applies an edit (a new undo step and timeline feature).
    pub fn edit(&mut self, op: Operation) -> Result<EditReport, DocError> {
        self.doc.end_merge();
        let r = self.doc.apply(op);
        self.sync();
        r
    }

    /// Adds a section plane and makes it the active one (ROADMAP §7 M3.8): on the slab's
    /// reference plane while a slab is shown, otherwise on the active plane — the one chosen on
    /// the Plane tab. `name` is given the plane's number.
    pub fn add_section_plane(&mut self, name: &str) -> Result<EditReport, DocError> {
        let st = self.doc.state();
        let plane = self.doc.active_plane();
        // The slab lies on the active plane, so both give the same cut.
        let (origin, pov, scale) = (plane.origin, plane.pov(), plane.scale);
        // It records the plane's turn and size, and the section depth.
        let (angles, size) = (Some(plane.angles), plane.size);
        let name = format!("{name} {}", st.section_planes.len() + 1);
        let id = self.doc.fresh_id();
        self.edit(Operation::AddSectionPlane {
            id,
            name,
            origin,
            pov,
            scale,
            angles,
            size,
            depth: None,
        })
    }

    /// Adds section planes through the whole model, parallel to the active plane and one
    /// section depth apart, in one step (ROADMAP §3.15 *Section plane series*). Returns how
    /// many were added.
    pub fn add_section_series(&mut self, name: &str) -> Result<usize, DocError> {
        let op = self.doc.plan_section_series(name, None)?;
        let n = match &op {
            Operation::AddSectionPlanes { planes } => planes.len(),
            _ => 0,
        };
        if n > 0 {
            self.edit(op)?;
        }
        Ok(n)
    }

    /// Applies a continuous edit (slider, typing, drag): merges into the previous undo step
    /// within 500 ms.
    pub fn edit_merging(&mut self, op: Operation) -> Result<EditReport, DocError> {
        let r = self.doc.apply_merging(op, now_ms());
        self.sync();
        r
    }

    /// Turns the active plane: its angles about the world axes (degrees) `[MATH-2.9]`.
    pub fn set_plane_angles(&mut self, angles: DVec3) -> Result<(), DocError> {
        if angles == self.plane_angles {
            return Ok(());
        }
        let plane = self.doc.state().active_plane;
        self.edit(Operation::SetPlaneAngles { plane, angles })
            .map(|_| ())
    }

    /// Moves the origin of the active plane to percentages of its scale of 100 % along the
    /// world axes: `(0, 0, 100)` is 100 mm above the world origin when 100 % = 100 mm.
    pub fn set_plane_origin_percent(&mut self, percent: DVec3) -> Result<(), DocError> {
        if !percent.is_finite() {
            return Err(DocError::NotFinite);
        }
        let origin = percent * (self.plane_scale / 100.0);
        if origin == self.plane_origin {
            return Ok(());
        }
        self.set_plane_origin(origin, false)
    }

    /// Changes the scale of 100 % of the active plane (mm).
    pub fn set_plane_scale(&mut self, scale: f64) -> Result<(), DocError> {
        if scale == self.plane_scale {
            return Ok(());
        }
        let plane = self.doc.state().active_plane;
        self.edit(Operation::SetPlaneScale { plane, scale })
            .map(|_| ())
    }

    /// Sets the size of the active plane from typed text (`Plane::parse_size`): `2 m; 1 m`,
    /// `50 %; 50 %`, one length for a square, or empty / `auto` to size it to the model.
    pub fn set_plane_size_text(&mut self, text: &str) -> Result<(), DocError> {
        let plane = self.doc.active_plane();
        let size = sketch_doc::Plane::parse_size(text, self.unit, plane.scale)
            .map_err(|_| DocError::PlaneSize)?;
        if size == plane.size {
            return Ok(());
        }
        let plane = self.doc.state().active_plane;
        self.edit(Operation::SetPlaneSize { plane, size })
            .map(|_| ())
    }

    /// Applies what was typed for the plane: three percentages place its origin (of the scale
    /// of 100 %, which a fourth value sets first), `origin …` places it in lengths, `angles …`
    /// turns it, `100 % = …` sets the scale.
    pub fn set_plane_entry(&mut self, entry: sketch_core::PovEntry) -> Result<(), DocError> {
        if let Some(scale) = entry.scale {
            sketch_core::check_scale(scale)?;
        }
        if let Some(p) = entry.pov
            && !DVec3::new(p.x, p.y, p.z).is_finite()
        {
            return Err(DocError::NotFinite);
        }
        if let Some(scale) = entry.scale {
            self.set_plane_scale(scale)?;
        }
        if let Some(p) = entry.pov {
            self.set_plane_origin_percent(DVec3::new(p.x, p.y, p.z))?;
        }
        if let Some(origin) = entry.origin {
            self.set_plane_origin(origin, false)?;
        }
        if let Some(angles) = entry.angles {
            self.set_plane_angles(angles)?;
        }
        Ok(())
    }

    /// Moves the origin of the active plane; `merge` for drags.
    pub fn set_plane_origin(&mut self, origin: DVec3, merge: bool) -> Result<(), DocError> {
        let plane = self.doc.state().active_plane;
        let op = Operation::SetPlaneOrigin { plane, origin };
        if merge {
            self.edit_merging(op)
        } else {
            self.edit(op)
        }
        .map(|_| ())
    }

    /// Moves the gizmo's target (the active plane, or the slab on the Section tab) one step
    /// along one of its axes, as `Shift+arrows` on the gizmo do: 10 % of the plane's scale of
    /// 100 %, or the slab's depth along its normal.
    pub fn nudge_origin(&mut self, axis: GizmoHandle, sign: f64) -> Result<(), DocError> {
        let frame = self.gizmo_frame();
        let dir = match axis {
            GizmoHandle::U => frame.u,
            GizmoHandle::W => frame.w,
            _ => frame.n,
        };
        let step = sketch_core::nudge_step(self.plane_scale);
        if self.transform_gizmo().is_some() {
            // The gizmo sits on the selection: the keys move the selection along its axes.
            let step = sketch_core::nudge_step(self.doc.state().tool_frame().scale);
            let along = match axis {
                GizmoHandle::U => DVec3::X,
                GizmoHandle::W => DVec3::Y,
                _ => DVec3::Z,
            };
            let kind = TransformKind::Move {
                by: along * step * sign,
            };
            return self.gizmo_value_kind(kind);
        }
        if self.frame_gizmo {
            let step = sketch_core::nudge_step(self.doc.state().tool_frame().scale);
            let origin = frame.origin + dir * step * sign;
            return self.edit_tool_frame(|f| f.origin = origin, false);
        }
        if self.slab_gizmo {
            let step = if axis == GizmoHandle::N && self.slab_depth > 0.0 {
                self.slab_depth
            } else {
                step
            };
            // The slab lies on the active plane: the plane moves, by the slab's depth along N.
            return self.set_plane_origin(frame.origin + dir * step * sign, false);
        }
        self.set_plane_origin(frame.origin + dir * step * sign, false)
    }

    /// Changes the tool frame (a recorded step; `merge` joins a drag into one step). A frame
    /// that followed the active plane becomes a typed one once its values change.
    pub fn edit_tool_frame(
        &mut self,
        f: impl FnOnce(&mut ToolFrame),
        merge: bool,
    ) -> Result<(), DocError> {
        let current = self.doc.state().tool_frame();
        let mut frame = current;
        f(&mut frame);
        if frame.source == FrameSource::Plane
            && (frame.origin, frame.pov, frame.scale)
                != (current.origin, current.pov, current.scale)
        {
            frame.source = FrameSource::Typed;
        }
        self.store_tool_frame(frame, merge)
    }

    /// Stores a tool frame as one step, unless nothing changes; an unlocked frame of the
    /// active plane is stored as "follow the plane".
    pub fn store_tool_frame(&mut self, frame: ToolFrame, merge: bool) -> Result<(), DocError> {
        let stored = (frame.source != FrameSource::Plane || frame.locked).then_some(frame);
        if stored == self.doc.state().tool_frame {
            return Ok(());
        }
        let op = Operation::SetToolFrame { frame: stored };
        if merge {
            self.edit_merging(op)
        } else {
            self.edit(op)
        }
        .map(|_| ())
    }

    /// Switches the modelling tool; an unlocked tool frame returns to the active plane
    /// (ROADMAP §3.13), a locked one is kept with its scale.
    pub fn set_tool(&mut self, tool: &str) -> Result<(), DocError> {
        if tool != self.tool && self.doc.state().tool_frame.is_some_and(|f| !f.locked) {
            self.edit(Operation::SetToolFrame { frame: None })?;
        }
        self.tool = tool.to_owned();
        Ok(())
    }

    /// Moves, turns, scales, mirrors or arrays the selection in the tool frame as one timeline
    /// feature; copies become the selection (an array keeps the originals selected too).
    pub fn transform(&mut self, kind: TransformKind, copy: bool) -> Result<(), String> {
        let elements: Vec<ElementRef> = self.doc.selection.items().iter().copied().collect();
        if elements.is_empty() {
            return Err("Select something to transform".into());
        }
        let frame = self.doc.state().tool_frame();
        self.name_slices();
        let (op, tops) = self
            .doc
            .plan_transform(elements.clone(), frame, kind, copy)
            .map_err(|e| e.message_id().to_owned())?;
        self.edit(op).map_err(|e| e.message_id().to_owned())?;
        if !tops.is_empty() {
            let mut selected = if kind.is_array() {
                elements
            } else {
                Vec::new()
            };
            selected.extend(tops);
            self.select(
                PickMethod::Elements {
                    elements: selected,
                    how: "transform".into(),
                },
                Some(Operator::Replace),
            );
        }
        Ok(())
    }

    /// Names slices cut out in the section scope in the window's language ("Block slice").
    fn name_slices(&mut self) {
        self.doc.slice_name = crate::i18n::tr(&self.locale, "{} slice");
    }

    /// The transform gizmo (ROADMAP §3.13): on the Modify tab with something selected, the gizmo
    /// sits at the centre of the selection (in the section scope, of what lies in the slab),
    /// with the tool frame's axes, and follows the selection: it is placed anew whenever the
    /// selection changes, and stays at its centre while a drag changes it. Dragging it
    /// transforms the selection. With nothing selected there is no gizmo on the Modify tab.
    pub fn transform_gizmo(&self) -> Option<Frame> {
        if !self.frame_gizmo {
            return None;
        }
        let items: Vec<ElementRef> = self.doc.selection.items().iter().copied().collect();
        let centre = self.doc.gizmo_centre(&items);
        if let Some(d) = &self.transform_drag {
            return Some(match centre {
                Some(c) => Frame {
                    origin: c,
                    ..d.frame
                },
                None => d.frame,
            });
        }
        let frame = self.doc.state().tool_frame().frame()?;
        Some(Frame {
            origin: centre?,
            ..frame
        })
    }

    /// What a drag on the transform gizmo does: the chosen Move, Rotate or Scale; with another
    /// tool (or none) arrows move and rings rotate the selection.
    fn gizmo_tool(&self) -> &str {
        match self.tool.as_str() {
            t @ ("move" | "rotate" | "scale") => t,
            _ => "move",
        }
    }

    /// Previews a drag on the transform gizmo: the previous preview step is undone and `kind`
    /// applied to what was selected at the press, in the tool frame moved to the gizmo.
    fn preview_transform(&mut self, kind: Option<TransformKind>) -> Result<(), DocError> {
        let Some(mut d) = self.transform_drag.take() else {
            return Ok(());
        };
        if d.applied {
            self.doc.undo()?;
            d.applied = false;
            d.copies.clear();
        }
        let mut r = Ok(());
        if let Some(kind) = kind {
            let mut frame = self.doc.state().tool_frame();
            frame.origin = d.frame.origin;
            self.name_slices();
            r = self
                .doc
                .plan_transform(d.elements.clone(), frame, kind, self.copy)
                .and_then(|(op, copies)| {
                    self.doc.apply(op)?;
                    d.applied = true;
                    if !self.copy && !copies.is_empty() {
                        // Slices cut out in the section scope: the gizmo follows them.
                        self.doc.selection.show(copies.iter().copied());
                    }
                    d.copies = copies;
                    Ok(())
                });
        }
        self.transform_drag = Some(d);
        self.sync();
        r
    }

    /// Ends a drag on the transform gizmo: copies become the selection.
    fn finish_transform(&mut self) {
        if let Some(d) = self.transform_drag.take()
            && d.applied
            && !d.copies.is_empty()
        {
            self.select(
                PickMethod::Elements {
                    elements: d.copies,
                    how: "transform".into(),
                },
                Some(Operator::Replace),
            );
        }
    }

    /// Applies `kind` to the selection in the tool frame moved to the transform gizmo, as one
    /// undo step; copies and slices become the selection.
    fn gizmo_value_kind(&mut self, kind: TransformKind) -> Result<(), DocError> {
        let Some(gizmo) = self.transform_gizmo() else {
            return Ok(());
        };
        let elements: Vec<ElementRef> = self.doc.selection.items().iter().copied().collect();
        let mut frame = self.doc.state().tool_frame();
        frame.origin = gizmo.origin;
        self.name_slices();
        let (op, copies) = self.doc.plan_transform(elements, frame, kind, self.copy)?;
        self.edit(op)?;
        if !copies.is_empty() {
            self.select(
                PickMethod::Elements {
                    elements: copies,
                    how: "transform".into(),
                },
                Some(Operator::Replace),
            );
        }
        Ok(())
    }

    /// Applies a value typed on a gizmo handle (right click): with the transform gizmo a length
    /// to move, a factor to scale or an angle to rotate the selection; otherwise a length to
    /// move the plane (or the tool frame) along an arrow, or an angle to tilt it about a ring.
    pub fn gizmo_value(&mut self, handle: GizmoHandle, value: f64) -> Result<(), DocError> {
        if !value.is_finite() {
            return Err(DocError::NotFinite);
        }
        if self.transform_gizmo().is_some() {
            let Some(kind) = TransformKind::from_gizmo_value(self.gizmo_tool(), handle, value)
            else {
                return Err(DocError::NotFinite);
            };
            return self.gizmo_value_kind(kind);
        }
        let frame = self.gizmo_frame();
        let axis = handle.axis(&frame);
        let change = if handle.is_ring() {
            GizmoChange::Normal(sketch_core::construction::tilt_normal(frame.n, axis, value))
        } else {
            GizmoChange::Origin(frame.origin + axis * value)
        };
        if self.frame_gizmo {
            return match change {
                GizmoChange::Origin(o) => self.edit_tool_frame(|f| f.origin = o, false),
                GizmoChange::Normal(n) => {
                    let pov = Pov::canonical_from_normal(n)?;
                    self.edit_tool_frame(|f| f.pov = pov, false)
                }
            };
        }
        match change {
            GizmoChange::Origin(origin) => self.set_plane_origin(origin, false),
            GizmoChange::Normal(n) => {
                let angles = frame.turned_to(n)?.angles();
                self.set_plane_angles(angles)
            }
        }
    }

    /// Whether the gizmo is drawn: on the Modify tab only while something is selected.
    pub fn gizmo_shown(&self) -> bool {
        self.gizmo && (!self.frame_gizmo || self.transform_gizmo().is_some())
    }

    /// The frame the gizmo shows and changes.
    pub fn gizmo_frame(&self) -> Frame {
        if let Some(f) = self.transform_gizmo() {
            return f;
        }
        if self.frame_gizmo
            && let Some(f) = self.doc.state().tool_frame().frame()
        {
            return f;
        }
        self.doc.active_plane().frame()
    }

    /// Changes the section (a recorded step; `merge` joins a drag into one step).
    pub fn edit_section(
        &mut self,
        f: impl FnOnce(&mut Section),
        merge: bool,
    ) -> Result<(), DocError> {
        let mut section: Section = self.doc.state().section.clone();
        f(&mut section);
        if section == self.doc.state().section {
            return Ok(());
        }
        let op = Operation::SetSection { section };
        if merge {
            self.edit_merging(op)
        } else {
            self.edit(op)
        }
        .map(|_| ())
    }

    /// Changes the soft selection (a recorded step; `merge` joins a drag into one step).
    pub fn edit_soft(
        &mut self,
        f: impl FnOnce(&mut SoftSelection),
        merge: bool,
    ) -> Result<(), DocError> {
        let first = self.doc.state().soft.is_none();
        let mut soft = self.doc.state().soft.clone().unwrap_or_default();
        if first && let Some(c) = self.selection_centre() {
            soft.centre = c;
        }
        f(&mut soft);
        if Some(&soft) == self.doc.state().soft.as_ref() {
            return Ok(());
        }
        let op = Operation::SetSoftSelection { soft };
        if merge {
            self.edit_merging(op)
        } else {
            self.edit(op)
        }
        .map(|_| ())
    }

    /// Mean world position of the selected vertices.
    pub fn selection_centre(&self) -> Option<DVec3> {
        let items: Vec<ElementRef> = self.doc.selection.items().iter().copied().collect();
        self.doc.state().centre_of(&items)
    }

    /// The section plane the soft selection's rings lie on while a section is shown: the
    /// active plane's origin (`None` without a section).
    fn soft_section_point(&self) -> Option<DVec3> {
        (self.mode != SectionMode::Off).then(|| self.doc.active_plane().origin)
    }

    /// The radius rings of the soft selection (0 inner, 1 outer) in world coordinates: through
    /// its centre, or while a section is shown where its falloff cuts the active plane
    /// (`[MATH-8.3]`; a ring the plane misses is left out).
    fn soft_rings(&self) -> Vec<(usize, Vec<DVec3>)> {
        let st = self.doc.state();
        let (Some(soft), Some(frame)) =
            (st.soft.as_ref().filter(|_| self.heat_map), st.soft_frame())
        else {
            return Vec::new();
        };
        let section = self.soft_section_point();
        [soft.r_in, soft.r_out]
            .iter()
            .enumerate()
            .filter_map(|(k, r)| {
                let ring = match section {
                    Some(p) => sketch_core::soft_ring_in_plane(&frame, soft.radii, *r, p, 96)?,
                    None => sketch_core::soft_ring(&frame, soft.radii, *r, 96),
                };
                Some((k, ring))
            })
            .collect()
    }

    /// The radius ring under a logical pointer position (0 inner, 1 outer).
    fn ring_at(&self, x: f64, y: f64) -> Option<usize> {
        let (w, h) = (f64::from(self.size.0), f64::from(self.size.1));
        let shapes: Vec<(GizmoHandle, Vec<DVec3>)> = self
            .soft_rings()
            .into_iter()
            .map(|(k, ring)| {
                (
                    if k == 0 {
                        GizmoHandle::U
                    } else {
                        GizmoHandle::W
                    },
                    ring,
                )
            })
            .collect();
        gizmo_handle_at(
            &shapes,
            |p| self.camera.project(p, w, h),
            x,
            y,
            f64::from(PICK_RADIUS),
        )
        .map(|tag| usize::from(tag == GizmoHandle::W))
    }

    /// Drags a radius ring to the pointer: the inner radius stays within the outer one.
    fn drag_ring(&mut self, ring: usize, x: f64, y: f64) -> Result<(), DocError> {
        let Some(soft) = self.doc.state().soft.clone() else {
            return Ok(());
        };
        let (Some(frame), ray) = (self.doc.state().soft_frame(), self.ray_at(x, y)) else {
            return Ok(());
        };
        let r = match self.soft_section_point() {
            Some(p) => {
                sketch_core::ring_radius_in_plane(&frame, soft.radii, p, ray.origin, ray.dir)
            }
            None => sketch_core::ring_radius_on_ray(&frame, soft.radii, ray.origin, ray.dir),
        };
        let Some(r) = r else {
            return Ok(());
        };
        self.edit_soft(
            |s| {
                if ring == 0 {
                    s.r_in = r.min(s.r_out);
                } else {
                    s.r_out = r.max(s.r_in);
                }
            },
            true,
        )
    }

    /// Chooses where clicks and region picks reach; the section scope shows the slab.
    pub fn set_scope(&mut self, scope: sketch_doc::Scope) -> Result<(), DocError> {
        if scope == sketch_doc::Scope::InSection {
            self.edit_section(show_slab, false)?;
        }
        self.doc.selection.scope = scope;
        self.sync();
        Ok(())
    }

    /// Steps the active plane, and the slab on it, through the model by the slab's depth
    /// (`steps` may be negative).
    pub fn slice_through(&mut self, steps: f64) -> Result<(), DocError> {
        self.edit_section(show_slab, false)?;
        let frame = self.doc.active_plane().frame();
        let depth = self.doc.state().section.depth;
        self.set_plane_origin(frame.origin + frame.n * (steps * depth), false)
    }

    /// Turns the active plane, and the slab on it, about its origin to face the camera.
    pub fn slab_follow_view(&mut self) -> Result<(), DocError> {
        self.edit_section(show_slab, false)?;
        let plane = self.doc.state().active_plane;
        let angles = self
            .doc
            .active_plane()
            .frame()
            .turned_to(self.camera.axes().2)?
            .angles();
        self.edit(Operation::SetPlaneAngles { plane, angles })
            .map(|_| ())
    }

    /// Picks every element inside the slab with the selection filter; without an operator the
    /// slab adds to the selection.
    pub fn select_in_slab(&mut self, operator: Option<Operator>) -> Result<(), SelectionError> {
        let Some(slab) = sketch_doc::pick::SlabPick::of_section(self.doc.state()) else {
            return Err(SelectionError::BadSeed);
        };
        // The slab is shown, so the picked elements and the ones left outside can be told apart.
        if self.mode == SectionMode::Off {
            let _ = self.edit_section(show_slab, false);
        }
        let st = self.doc.state().clone();
        self.doc.selection.pick(
            &st,
            PickMethod::Slab {
                slab,
                crossing: false,
            },
            operator,
        )?;
        self.doc.selection_changed();
        self.sync();
        Ok(())
    }

    /// Activates a plane (a recorded step).
    pub fn activate_plane(&mut self, plane: sketch_doc::Id) -> Result<(), DocError> {
        if plane == self.doc.state().active_plane {
            return Ok(());
        }
        self.edit(Operation::SetActivePlane { plane }).map(|_| ())
    }

    /// Saves the active plane under a new name and makes the copy active.
    pub fn save_plane_as(&mut self, name: &str) -> Result<sketch_doc::Id, DocError> {
        let p = self.doc.active_plane().clone();
        let id = self.doc.fresh_id();
        self.edit(Operation::AddPlane {
            id,
            name: name.to_owned(),
            origin: p.origin,
            pov: p.pov(),
            scale: p.scale,
            angles: Some(p.angles),
        })?;
        if p.size.is_some() {
            self.edit(Operation::SetPlaneSize {
                plane: id,
                size: p.size,
            })?;
        }
        self.edit(Operation::SetActivePlane { plane: id })?;
        Ok(id)
    }

    /// Deletes the active named plane; the floor plan becomes the active plane again. The
    /// floor plan itself cannot be deleted.
    pub fn delete_active_plane(&mut self) -> Result<EditReport, DocError> {
        let plane = self.doc.state().active_plane;
        self.edit(Operation::Delete {
            elements: vec![ElementRef::Plane(plane)],
        })
    }

    /// The pointer ray at a logical position.
    fn ray_at(&self, x: f64, y: f64) -> Ray {
        let (w, h) = (f64::from(self.size.0), f64::from(self.size.1));
        self.camera.ray(x, y, w, h)
    }

    /// The gizmo's shapes at the active plane, sized for the view.
    fn gizmo_shapes(&self) -> Vec<(GizmoHandle, Vec<DVec3>)> {
        let size = gizmo_size(self.camera.distance);
        match self.transform_gizmo() {
            Some(frame) => transform_gizmo_shapes(&frame, size),
            None => gizmo_shapes(&self.gizmo_frame(), size),
        }
    }

    /// The gizmo handle under a logical pointer position.
    fn gizmo_handle_at(&self, x: f64, y: f64) -> Option<GizmoHandle> {
        if !self.gizmo_shown() {
            return None;
        }
        let (w, h) = (f64::from(self.size.0), f64::from(self.size.1));
        gizmo_handle_at(
            &self.gizmo_shapes(),
            |p| self.camera.project(p, w, h),
            x,
            y,
            f64::from(PICK_RADIUS),
        )
    }

    /// The point under a logical pointer position: a vertex or face it snaps to, otherwise
    /// where the pointer ray meets the active plane.
    pub fn point_at(&mut self, x: f64, y: f64) -> Option<DVec3> {
        let hit = self.pick(x, y);
        let element = hit
            .as_ref()
            .and_then(|h| {
                self.doc_scene
                    .element_at(picked_kind(h.element.kind)?, h.element.index as usize)
            })
            .map(|(e, _)| e);
        let ray = self.ray_at(x, y);
        let plane = self.doc.state().active_plane;
        self.doc
            .state()
            .snap_point(element, hit.map(|h| h.point), ray, plane)
            .map(|(p, _)| p)
    }

    /// Inserts a part of the component library standing on the active plane at `at` (default:
    /// the plane's origin), named `name`, and selects the new instance (ROADMAP §7 M2).
    pub fn insert_library(
        &mut self,
        item: &sketch_doc::LibraryItem,
        at: Option<DVec3>,
        name: &str,
    ) -> Result<sketch_doc::Id, &'static str> {
        use sketch_doc::library;
        let part = library::load(item).map_err(|e| e.message_id())?;
        let plane = self.doc.active_plane().clone();
        let at = at.unwrap_or(plane.origin);
        let (op, instance) =
            self.doc
                .plan_library_insert(item, &part, name, library::placement(&plane.frame(), at));
        self.edit(op).map_err(|e| e.message_id())?;
        self.select(
            PickMethod::Elements {
                elements: vec![ElementRef::Object(instance)],
                how: "library".into(),
            },
            Some(Operator::Replace),
        );
        Ok(instance)
    }

    /// Sets the active plane's origin from a click (snapping to vertices and faces).
    fn pick_plane_origin(&mut self, x: f64, y: f64) -> Result<(), DocError> {
        let hit = self.pick(x, y);
        let element = hit
            .as_ref()
            .and_then(|h| {
                self.doc_scene
                    .element_at(picked_kind(h.element.kind)?, h.element.index as usize)
            })
            .map(|(e, _)| e);
        let ray = self.ray_at(x, y);
        let plane = self.doc.state().active_plane;
        let (origin, _) = self
            .doc
            .state()
            .snap_point(element, hit.map(|h| h.point), ray, plane)
            .ok_or(DocError::NotFinite)?;
        self.set_plane_origin(origin, false)
    }

    /// Changes the section display; `merge` for continuous input.
    pub fn set_section(
        &mut self,
        mode: Option<SectionMode>,
        depth: Option<f64>,
        merge: bool,
    ) -> Result<(), DocError> {
        self.edit_section(
            |section| {
                if let Some(m) = mode {
                    section.mode = m.name().to_lowercase();
                }
                if let Some(d) = depth {
                    section.depth = d;
                }
            },
            merge,
        )
    }

    /// Changes the document's units.
    pub fn set_unit(&mut self, unit: Unit) -> Result<(), DocError> {
        if unit == self.doc.state().unit {
            return Ok(());
        }
        self.edit(Operation::SetUnits { unit }).map(|_| ())
    }

    /// Picks with a selection method and operator (`None`: sticky or replace).
    pub fn select(&mut self, method: PickMethod, operator: Option<Operator>) {
        // Kept to the open group or component (ROADMAP §7 M3.12).
        if let Err(e) = self.doc.pick(method, operator) {
            eprintln!("selection failed: {}", e.message_id());
        }
        self.sync();
    }

    /// Opens a group or instance to edit it in place (ROADMAP §7 M3.12).
    pub fn open_editing(&mut self, id: sketch_doc::Id) -> Result<(), DocError> {
        let r = self.doc.open(id);
        self.sync();
        r
    }

    /// Closes the innermost open group or instance (or all of them) and selects it.
    pub fn close_editing(&mut self, all: bool) -> Option<sketch_doc::Id> {
        let closed = self.doc.close(all);
        self.sync();
        closed
    }

    /// The group or instance a double-click at a logical position opens: the object under
    /// the pointer inside the open context, if it can be opened.
    pub fn openable_at(&mut self, x: f64, y: f64) -> Option<sketch_doc::Id> {
        let hit = self.pick(x, y)?;
        let object = self.object_of(&hit)?;
        self.doc.state().container_of(object).map(|_| object)
    }

    /// Whether a click at a logical position lands outside the open group or component (on
    /// dimmed geometry or the background); always false while nothing is open.
    pub fn click_is_outside(&mut self, x: f64, y: f64) -> bool {
        if self.doc.editing().is_empty() {
            return false;
        }
        match self.pick(x, y) {
            None => true,
            Some(hit) => self.object_of(&hit).is_none(),
        }
    }

    /// What a click on a GPU pick selects (see `Scene::click_target`): an element whose kind
    /// the filter excludes stands for its object, a closed instance for its contents, and
    /// nothing outside an open group or component is picked (ROADMAP §7 M3.12).
    pub fn element_of(&self, pick: &sketch_render::Pick, x: f64, y: f64) -> Option<ElementRef> {
        let (kind, index) = self.snapped(pick, x, y)?;
        self.doc_scene
            .click_target(self.doc.state(), &self.doc.selection.filter, kind, index)
    }

    /// The buffer element a GPU pick at a logical position stands for with the selection
    /// filter: the nearest vertex, edge or face of an allowed kind (`Scene::snap_to_filter`),
    /// else the pick itself.
    fn snapped(
        &self,
        pick: &sketch_render::Pick,
        x: f64,
        y: f64,
    ) -> Option<(sketch_doc::PickedKind, usize)> {
        let kind = picked_kind(pick.element.kind)?;
        let index = pick.element.index as usize;
        let (w, h) = (f64::from(self.size.0), f64::from(self.size.1));
        let project = |p: DVec3| {
            let (px, py) = self.camera.project(p, w, h);
            [px, py]
        };
        Some(
            self.doc_scene
                .snap_to_filter(
                    self.doc.state(),
                    &self.doc.selection.filter,
                    kind,
                    index,
                    [x, y],
                    &project,
                )
                .unwrap_or((kind, index)),
        )
    }

    /// The renderer element to pre-highlight under the pointer (see `snapped`).
    fn hover_element(&self, pick: &sketch_render::Pick, x: f64, y: f64) -> sketch_render::Element {
        let Some((kind, index)) = self.snapped(pick, x, y) else {
            return pick.element;
        };
        sketch_render::Element {
            kind: match kind {
                sketch_doc::PickedKind::Face => ElementKind::Face,
                sketch_doc::PickedKind::Vertex => ElementKind::Vertex,
                sketch_doc::PickedKind::Edge => ElementKind::Edge,
            },
            index: index as u32,
        }
    }

    /// The object (in the open context) under a GPU pick, whatever the filter, if it lies
    /// inside the open group or component.
    fn object_of(&self, pick: &sketch_render::Pick) -> Option<sketch_doc::Id> {
        let kind = picked_kind(pick.element.kind)?;
        let index = pick.element.index as usize;
        self.doc_scene
            .is_inside(kind, index)
            .then(|| self.doc_scene.element_at(kind, index).map(|(_, o)| o))
            .flatten()
    }

    /// Diagnostics of the renderer, if Vulkan is available.
    pub fn diagnostics(&self) -> Option<sketch_render::Diagnostics> {
        self.renderer.as_ref().map(|r| r.diagnostics().clone())
    }

    /// Physical (device) pixel size.
    fn physical(&self) -> (u32, u32) {
        (
            (f64::from(self.size.0.max(1)) * self.scale).round() as u32,
            (f64::from(self.size.1.max(1)) * self.scale).round() as u32,
        )
    }

    fn scene(&self) -> Scene<'_> {
        let mut scene = Scene::new(&self.doc_scene.mesh, &self.camera);
        (scene.slab, scene.mode) = self.cut();
        scene.grid = self.grid;
        scene.grid_spacing = self.unit.grid_spacing_mm();
        scene.plane = Some(self.doc.active_plane().frame());
        scene.plane_grid = self.plane_grid;
        scene.plane_size = self.doc.active_plane().size;
        scene.gizmo = self.gizmo_shown();
        scene.gizmo_frame = (self.slab_gizmo || self.frame_gizmo).then(|| self.gizmo_frame());
        scene.gizmo_turn = self.transform_gizmo().is_some();
        scene.gizmo_hover = self.gizmo_hover;
        scene.selected = &self.selected;
        scene.dimmed = &self.dimmed;
        scene.hovered = self.hovered;
        scene.theme = self.theme;
        scene.horizon = self.horizon;
        scene.silhouettes = self.silhouettes;
        scene.revision = self.revision;
        scene.see_through = sketch_render::SeeThroughOverlay {
            elsewhere: &self.elsewhere,
            moves: &[],
            ghosts: &self.see_through.ghosts,
        };
        scene.soft = self
            .doc
            .state()
            .soft
            .as_ref()
            .filter(|_| self.heat_map)
            .and_then(|s| {
                Some(SoftOverlay {
                    points: &self.soft_points,
                    frame: self.doc.state().soft_frame()?,
                    radii: [s.r_in, s.r_out],
                    axes: s.radii,
                    section: self.soft_section_point(),
                })
            });
        scene
    }

    /// Picks at a logical pointer position.
    fn pick(&mut self, x: f64, y: f64) -> Option<sketch_render::Pick> {
        let (w, h) = self.physical();
        let scale = self.scale;
        let mut renderer = self.renderer.take()?;
        let result = renderer.pick(
            &self.scene(),
            w,
            h,
            x * scale,
            y * scale,
            (f64::from(PICK_RADIUS) * scale).round() as u32,
        );
        self.renderer = Some(renderer);
        result.map_err(|e| eprintln!("picking failed: {e}")).ok()?
    }
}

/// Callback run after each redraw.
type Callback = Box<dyn Fn()>;

/// The viewport widget and its shared state.
#[derive(Clone)]
pub struct Viewport {
    /// Root widget (picture with the overlays on top).
    pub widget: gtk::Overlay,
    picture: gtk::Picture,
    overlay: gtk::DrawingArea,
    pub state: Rc<RefCell<ViewState>>,
    on_change: Rc<RefCell<Vec<Callback>>>,
    on_document: Rc<RefCell<Vec<Callback>>>,
    hover_pending: Rc<Cell<bool>>,
    /// Set by a double-click that opened a group or instance, so its release does not also
    /// select what lies under the pointer.
    opened_by_click: Rc<Cell<bool>>,
    animation: Rc<Cell<Option<gtk::TickCallbackId>>>,
}

impl Viewport {
    /// Creates an empty viewport.
    pub fn new() -> Self {
        let renderer = OffscreenRenderer::new();
        let (renderer, renderer_error) = match renderer {
            Ok(r) => (Some(r), None),
            Err(e) => {
                eprintln!("Vulkan unavailable: {e}");
                (None, Some(e.to_string()))
            }
        };
        let device = renderer
            .as_ref()
            .map(|r| r.device_name.clone())
            .unwrap_or_default();
        let mut state = ViewState {
            doc: Document::new(),
            doc_scene: sketch_doc::Scene::default(),
            model_revision: None,
            editing: Vec::new(),
            dimmed: Vec::new(),
            name: String::new(),
            path: None,
            revision: 0,
            camera: Camera::default(),
            mode: SectionMode::Off,
            slab_depth: 16.0,
            plane_angles: DVec3::ZERO,
            plane_scale: sketch_core::default_scale(Unit::default()),
            plane_origin: DVec3::ZERO,
            plane_grid: true,
            gizmo: false,
            slab_gizmo: false,
            frame_gizmo: false,
            tool: "select".into(),
            pick_origin: false,
            gizmo_drag: None,
            transform_drag: None,
            gizmo_hover: None,
            copy: false,
            soft_points: Vec::new(),
            heat_map: true,
            see_through: sketch_doc::overlay::SeeThrough::default(),
            elsewhere: Vec::new(),
            ring_drag: None,
            unit: Unit::Millimetre,
            angle_unit: sketch_core::AngleUnit::Degree,
            locale: "en".into(),
            description: String::new(),
            theme: Theme::Light,
            horizon: true,
            silhouettes: true,
            grid: true,
            orbit_about_cursor: true,
            box_select: false,
            band: None,
            selected: Vec::new(),
            hovered: None,
            renderer,
            pointer: (0.0, 0.0),
            drag: None,
            size: (1, 1),
            scale: 1.0,
            device,
            renderer_error,
            last_frame_ms: 0.0,
            transfer: None,
        };
        state.set_document(Document::new(), "", None);
        let picture = gtk::Picture::builder()
            .hexpand(true)
            .vexpand(true)
            .can_shrink(true)
            .content_fit(gtk::ContentFit::Fill)
            .build();
        let overlay = gtk::DrawingArea::builder()
            .hexpand(true)
            .vexpand(true)
            .can_target(false)
            .build();
        let widget = gtk::Overlay::builder()
            .child(&picture)
            .focusable(true)
            .hexpand(true)
            .vexpand(true)
            .build();
        widget.add_overlay(&overlay);
        widget.add_css_class("viewport");
        let vp = Self {
            widget,
            picture,
            overlay,
            state: Rc::new(RefCell::new(state)),
            on_change: Rc::default(),
            on_document: Rc::default(),
            hover_pending: Rc::default(),
            opened_by_click: Rc::default(),
            animation: Rc::default(),
        };
        vp.connect();
        vp
    }

    /// Registers a callback run after every redraw (status texts, inspector, cube).
    pub fn connect_changed(&self, f: impl Fn() + 'static) {
        self.on_change.borrow_mut().push(Box::new(f));
    }

    /// Registers a callback run after the document or its selection changed (panels, title,
    /// autosave).
    pub fn connect_document(&self, f: impl Fn() + 'static) {
        self.on_document.borrow_mut().push(Box::new(f));
    }

    /// Describes the active plane and the gizmo to screen readers (the 3D view's accessible
    /// description) after the plane moved or the camera turned to it.
    pub fn announce_plane(&self) {
        let st = self.state.borrow();
        let locale = st.locale.clone();
        let t = |id: &str| crate::i18n::tr(&locale, id);
        let comma = locale == "pl";
        let p = st.doc.active_plane();
        let len = |v: f64| sketch_core::units::format_length(v, st.unit, 1, comma);
        let mut text = format!(
            "{}: {} — {} {}; {}; {} — {} {}°; {}°; {}°",
            t("Sketch plane"),
            t(&p.name),
            t("origin"),
            len(p.origin.x),
            len(p.origin.y),
            len(p.origin.z),
            t("angles"),
            sketch_core::units::format_number(p.angles.x, 2, comma),
            sketch_core::units::format_number(p.angles.y, 2, comma),
            sketch_core::units::format_number(p.angles.z, 2, comma),
        );
        if st.gizmo {
            text.push_str(". ");
            text.push_str(&t(
                "Plane gizmo: Shift+arrows move the origin along U and W, Shift+Page Up and Page Down along the normal",
            ));
            for h in GizmoHandle::ALL {
                text.push_str("; ");
                text.push_str(&t(h.label()));
            }
        }
        drop(st);
        self.widget
            .update_property(&[gtk::accessible::Property::Description(&text)]);
        self.state.borrow_mut().description = text;
    }

    /// Describes the section display and the slab to screen readers (ROADMAP §7 M3.5, M3.6):
    /// the mode, the slab's height, depth and vector, and the keys that move it.
    pub fn announce_slab(&self) {
        let st = self.state.borrow();
        let text = slab_description(&st.locale, st.doc.state(), st.mode, st.unit, st.slab_gizmo);
        drop(st);
        self.widget
            .update_property(&[gtk::accessible::Property::Description(&text)]);
        self.state.borrow_mut().description = text;
    }

    /// Tells the panels that the document or its selection changed.
    pub fn notify_document(&self) {
        for f in self.on_document.borrow().iter() {
            f();
        }
    }

    /// Re-renders and repaints.
    pub fn refresh(&self) {
        self.render();
        self.overlay.queue_draw();
        for f in self.on_change.borrow().iter() {
            f();
        }
    }

    fn render(&self) {
        let mut st = self.state.borrow_mut();
        let (w, h) = st.physical();
        let Some(mut renderer) = st.renderer.take() else {
            return;
        };
        let started = Instant::now();
        let result = renderer.render_frame(&st.scene(), w, h);
        let texture = match result {
            Ok(FrameOutput::Dmabuf(frame)) => {
                match dmabuf_texture(&self.picture, &frame) {
                    Ok(t) => Some(t),
                    Err(e) => {
                        // The toolkit cannot import it: use the CPU copy from now on.
                        eprintln!("dma-buf import failed, using the CPU copy: {e}");
                        frame.release()();
                        renderer.set_dmabuf(false);
                        renderer
                            .render_frame(&st.scene(), w, h)
                            .ok()
                            .and_then(|f| match f {
                                FrameOutput::Pixels(img) => Some(memory_texture(&img)),
                                FrameOutput::Dmabuf(_) => None,
                            })
                    }
                }
            }
            Ok(FrameOutput::Pixels(img)) => Some(memory_texture(&img)),
            Err(e) => {
                eprintln!("render failed: {e}");
                None
            }
        };
        st.transfer = Some(renderer.transfer());
        st.renderer = Some(renderer);
        st.last_frame_ms = started.elapsed().as_secs_f64() * 1000.0;
        drop(st);
        if let Some(t) = texture {
            self.picture.set_paintable(Some(&t));
        }
    }

    /// Animates (or jumps, with reduced motion) to a view of the navigation cube.
    pub fn go_to(&self, view: impl Into<CubeView>) {
        let view: CubeView = view.into();
        self.turn_to(view.orientation(), None);
    }

    /// *Look at plane* (`[MATH-14.9]`): turns the camera straight onto the active plane from
    /// the side it is on, `W` up, and centres the plane's origin.
    pub fn look_at_plane(&self) {
        let (frame, back) = {
            let st = self.state.borrow();
            (
                st.doc.active_plane().frame(),
                st.camera.orientation * DVec3::Z,
            )
        };
        self.turn_to(look_at_plane_from(&frame, back), Some(frame.origin));
        self.announce_plane();
    }

    /// Animates the camera to an orientation (and pivot).
    fn turn_to(&self, target: DQuat, pivot: Option<DVec3>) {
        let pivot_from = self.state.borrow().camera.pivot;
        let pivot_to = pivot.unwrap_or(pivot_from);
        if let Some(id) = self.animation.take() {
            id.remove();
        }
        let animate = gtk::Settings::default().is_some_and(|s| s.is_gtk_enable_animations());
        let transition = Duration::from_millis(view_transition_ms(!animate).into());
        if transition.is_zero() {
            let mut st = self.state.borrow_mut();
            st.camera.orientation = target;
            st.camera.pivot = pivot_to;
            drop(st);
            self.refresh();
            return;
        }
        let from: DQuat = self.state.borrow().camera.orientation;
        let start = Instant::now();
        let this = self.clone();
        let id = self.widget.add_tick_callback(move |_, _| {
            let t = (start.elapsed().as_secs_f64() / transition.as_secs_f64()).min(1.0);
            let eased = t * t * (3.0 - 2.0 * t);
            {
                let mut st = this.state.borrow_mut();
                st.camera.orientation = slerp(from, target, eased);
                st.camera.pivot = pivot_from.lerp(pivot_to, eased);
            }
            this.refresh();
            if t < 1.0 {
                glib::ControlFlow::Continue
            } else {
                this.animation.set(None);
                glib::ControlFlow::Break
            }
        });
        self.animation.set(Some(id));
    }

    /// Opens a group or instance to edit it in place and tells screen readers (ROADMAP §7
    /// M3.12). Returns the error's message id when it cannot be opened.
    pub fn open_editing(&self, id: sketch_doc::Id) -> Result<(), &'static str> {
        let r = self.state.borrow_mut().open_editing(id);
        self.refresh();
        self.notify_document();
        self.announce_editing();
        r.map_err(|e| e.message_id())
    }

    /// Closes the innermost open group or instance (or all of them); false if nothing was
    /// open.
    pub fn close_editing(&self, all: bool) -> bool {
        let closed = self.state.borrow_mut().close_editing(all);
        if closed.is_none() {
            return false;
        }
        self.refresh();
        self.notify_document();
        self.announce_editing();
        true
    }

    /// The breadcrumbs of the open groups and instances (*Table › Leg*), empty when nothing
    /// is open.
    pub fn breadcrumbs(&self) -> String {
        let st = self.state.borrow();
        sketch_doc::editing::names(st.doc.state(), st.doc.editing()).join(" › ")
    }

    /// Tells screen readers what is open, or that the model is back at the top level, and
    /// keeps it as the 3D view's accessible description.
    pub fn announce_editing(&self) {
        let locale = self.state.borrow().locale.clone();
        let t = |id: &str| crate::i18n::tr(&locale, id);
        let crumbs = self.breadcrumbs();
        let text = if crumbs.is_empty() {
            t("Editing the whole model")
        } else {
            format!(
                "{}: {}. {}",
                t("Editing"),
                crumbs,
                t("Everything else is dimmed and cannot be picked; Esc closes it")
            )
        };
        // Like the plane and slab announcements, through the description: GTK 4.14's
        // gtk_accessible_announce() crashes where the accessibility backend has no
        // announcements (no AT-SPI bus, Windows).
        self.widget
            .update_property(&[gtk::accessible::Property::Description(&text)]);
        self.state.borrow_mut().description = text;
    }

    /// Clears the selection (a recorded step of the selection history).
    pub fn clear_selection(&self) {
        self.state
            .borrow_mut()
            .select(PickMethod::None, Some(Operator::Replace));
        self.refresh();
        self.notify_document();
    }

    fn schedule_hover(&self) {
        if self.hover_pending.replace(true) {
            return;
        }
        let this = self.clone();
        glib::idle_add_local_once(move || {
            this.hover_pending.set(false);
            let changed = {
                let mut st = this.state.borrow_mut();
                if st.drag.is_some_and(|d| d.moving) {
                    return;
                }
                let (x, y) = st.pointer;
                // Nothing outside an open group or component can be picked, so it is not
                // pre-highlighted either.
                let hovered = st
                    .pick(x, y)
                    .filter(|p| st.object_of(p).is_some())
                    .map(|p| st.hover_element(&p, x, y));
                let changed = hovered != st.hovered;
                st.hovered = hovered;
                changed
            };
            if changed {
                this.refresh();
            }
        });
    }

    /// Asks for the value of a gizmo handle in a popover at the pointer: a length along an
    /// arrow (a factor with the Scale tool), an angle about a ring.
    fn ask_gizmo_value(&self, handle: GizmoHandle, x: f64, y: f64) {
        let (prompt, kind, unit, scale) = {
            let st = self.state.borrow();
            let t = |id: &str| crate::i18n::tr(&st.locale, id);
            let axis = match handle {
                GizmoHandle::U | GizmoHandle::TiltU => "U",
                GizmoHandle::W | GizmoHandle::TiltW => "W",
                GizmoHandle::N | GizmoHandle::TurnN => "N",
            };
            let kind = if handle.is_ring() {
                GizmoValue::Angle
            } else if st.transform_gizmo().is_some() && st.tool == "scale" {
                GizmoValue::Factor
            } else {
                GizmoValue::Length
            };
            let prompt = if st.transform_gizmo().is_some() {
                let what = match kind {
                    GizmoValue::Angle => "Rotate the selection about",
                    GizmoValue::Factor => "Scale the selection along",
                    GizmoValue::Length => "Move the selection along",
                };
                format!("{} {axis}", t(what))
            } else {
                t(handle.label())
            };
            let hint = match kind {
                GizmoValue::Angle => st.angle_unit.symbol().to_owned(),
                GizmoValue::Factor => "×".to_owned(),
                GizmoValue::Length => st.unit.symbol().to_owned(),
            };
            let scale = if st.frame_gizmo {
                st.doc.state().tool_frame().scale
            } else {
                st.plane_scale
            };
            (
                format!("{prompt} ({hint})"),
                kind,
                (st.unit, st.angle_unit),
                scale,
            )
        };
        let label = gtk::Label::builder().label(&prompt).xalign(0.0).build();
        let entry = gtk::Entry::builder().width_chars(14).build();
        crate::a11y::name(&entry, &prompt);
        let content = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(6)
            .margin_top(6)
            .margin_bottom(6)
            .margin_start(6)
            .margin_end(6)
            .build();
        content.append(&label);
        content.append(&entry);
        let popover = gtk::Popover::builder().child(&content).build();
        popover.set_parent(&self.widget);
        popover.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
        popover.connect_closed(|p| {
            let p = p.clone();
            glib::idle_add_local_once(move || p.unparent());
        });
        let (this, pop) = (self.clone(), popover.clone());
        entry.connect_activate(move |e| {
            let value = parse_gizmo_value(&e.text(), kind, unit.0, unit.1, scale);
            let r = match value {
                Some(v) => this.state.borrow_mut().gizmo_value(handle, v).is_ok(),
                None => false,
            };
            if r {
                pop.popdown();
                this.refresh();
                this.notify_document();
                this.announce_plane();
            } else {
                e.add_css_class("error");
            }
        });
        // The entry takes the keyboard once the popover is shown.
        let focus = entry.clone();
        popover.connect_map(move |_| {
            let focus = focus.clone();
            glib::idle_add_local_once(move || {
                focus.grab_focus();
            });
        });
        popover.popup();
    }

    fn click(&self, x: f64, y: f64, modifiers: gdk::ModifierType) {
        if self.state.borrow().pick_origin {
            let r = {
                let mut st = self.state.borrow_mut();
                st.pick_origin = false;
                st.pick_plane_origin(x, y)
            };
            if let Err(e) = r {
                eprintln!("plane origin: {}", e.message_id());
            }
            self.refresh();
            self.notify_document();
            self.announce_plane();
            return;
        }
        if operator_of(modifiers).is_none() && self.state.borrow_mut().click_is_outside(x, y) {
            // A click outside the open group or component closes it (ROADMAP §7 M3.12).
            self.close_editing(false);
            return;
        }
        {
            let mut st = self.state.borrow_mut();
            let operator = operator_of(modifiers);
            let picked = st.pick(x, y).and_then(|p| st.element_of(&p, x, y));
            match picked {
                None if operator.is_none() => {
                    if !st.doc.selection.items().is_empty() {
                        st.select(PickMethod::None, Some(Operator::Replace));
                    }
                }
                None => {}
                Some(e) => st.select(
                    PickMethod::Elements {
                        elements: vec![e],
                        how: "click".into(),
                    },
                    operator,
                ),
            }
        }
        self.refresh();
        self.notify_document();
    }

    /// Selects what a rubber band from `a` to `b` covers: left→right a window, right→left
    /// a crossing ([MATH-4.3]).
    fn finish_band(&self, a: (f64, f64), b: (f64, f64), modifiers: gdk::ModifierType) {
        {
            let mut st = self.state.borrow_mut();
            st.band = None;
            let (w, h) = (f64::from(st.size.0), f64::from(st.size.1));
            let region = sketch_doc::Region::Rect {
                from: [a.0, a.1],
                to: [b.0, b.1],
            };
            let elements = sketch_doc::pick::region_pick(
                st.doc.state(),
                &st.camera,
                [w, h],
                &region,
                &st.doc.selection.filter,
            );
            let how = region.how().to_owned();
            st.select(
                PickMethod::Elements { elements, how },
                operator_of(modifiers),
            );
        }
        self.refresh();
        self.notify_document();
    }

    fn connect(&self) {
        self.widget
            .update_property(&[gtk::accessible::Property::Label("3D view")]);
        let state = self.state.clone();
        self.overlay.set_draw_func(move |_, cr, w, h| {
            let st = state.borrow();
            draw_axis_letters(&st, cr, f64::from(w), f64::from(h));
            draw_band(&st, cr);
        });

        let this = self.clone();
        self.picture
            .connect_notify_local(Some("scale-factor"), move |_, _| {
                this.state.borrow_mut().scale = f64::from(this.widget.scale_factor());
                this.refresh();
            });
        let this = self.clone();
        self.overlay.connect_resize(move |area, w, h| {
            {
                let mut st = this.state.borrow_mut();
                st.size = (w, h);
                st.scale = area
                    .native()
                    .and_then(|n| n.surface())
                    .map(|s| s.scale())
                    .unwrap_or_else(|| f64::from(area.scale_factor()));
            }
            this.refresh();
        });

        let drag = gtk::GestureDrag::builder().button(0).build();
        let this = self.clone();
        drag.connect_drag_begin(move |g, x, y| {
            this.widget.grab_focus();
            let modifiers = g.current_event_state();
            let pan = modifiers.contains(gdk::ModifierType::SHIFT_MASK) && g.current_button() != 1
                || g.current_button() == 3
                || g.current_button() == 2 && modifiers.contains(gdk::ModifierType::SHIFT_MASK);
            let mut st = this.state.borrow_mut();
            let (w, h) = (f64::from(st.size.0), f64::from(st.size.1));
            if g.current_button() == 1
                && let Some(handle) = st.gizmo_handle_at(x, y)
            {
                let ray = st.ray_at(x, y);
                if let Some(frame) = st.transform_gizmo() {
                    let elements = st.doc.selection.items().iter().copied().collect();
                    st.transform_drag = Some(TransformDrag {
                        handle,
                        frame,
                        press: ray,
                        elements,
                        applied: false,
                        copies: Vec::new(),
                    });
                } else {
                    let frame = st.gizmo_frame();
                    st.gizmo_drag = Some((handle, frame, ray));
                }
            } else if g.current_button() == 1 {
                st.ring_drag = st.ring_at(x, y);
            }
            let start = st.camera.begin_drag(x, y, w, h);
            let band = st.box_select && g.current_button() == 1;
            st.drag = Some(DragState {
                start,
                x0: x,
                y0: y,
                pan,
                moving: false,
                last: (0.0, 0.0),
                modifiers,
                band,
            });
        });
        let this = self.clone();
        drag.connect_drag_update(move |g, dx, dy| {
            {
                let mut st = this.state.borrow_mut();
                let (w, h) = (f64::from(st.size.0), f64::from(st.size.1));
                let Some(mut d) = st.drag else { return };
                if let Some(ring) = st.ring_drag {
                    // Radius rings: the dragged radius follows the pointer on the ring's plane;
                    // the whole drag merges into one undo step.
                    d.moving = d.moving || dx.hypot(dy) >= DRAG_THRESHOLD;
                    st.drag = Some(d);
                    if d.moving
                        && let Err(e) = st.drag_ring(ring, d.x0 + dx, d.y0 + dy)
                    {
                        eprintln!("soft ring: {}", e.message_id());
                    }
                    drop(st);
                    this.refresh();
                    this.notify_document();
                    return;
                }
                if let Some(t) = st
                    .transform_drag
                    .as_ref()
                    .map(|t| (t.handle, t.frame, t.press))
                {
                    // Transform gizmo: the selection follows the pointer; the drag is one
                    // undo step, previewed by undoing and applying again.
                    let (handle, frame, press) = t;
                    d.moving = d.moving || dx.hypot(dy) >= DRAG_THRESHOLD;
                    st.drag = Some(d);
                    if d.moving {
                        let now = st.ray_at(d.x0 + dx, d.y0 + dy);
                        let size = gizmo_size(st.camera.distance);
                        let tool = st.gizmo_tool().to_owned();
                        let kind =
                            TransformKind::from_gizmo(&tool, &frame, size, handle, press, now);
                        if let Err(e) = st.preview_transform(kind) {
                            eprintln!("transform: {}", e.message_id());
                        }
                    }
                    drop(st);
                    this.refresh();
                    this.notify_document();
                    return;
                }
                if let Some((handle, frame, press)) = st.gizmo_drag {
                    // Gizmo: arrows move the origin ([MATH-3.2]), rings tilt the plane
                    // ([MATH-3.3]); the whole drag merges into one undo step.
                    d.moving = d.moving || dx.hypot(dy) >= DRAG_THRESHOLD;
                    st.drag = Some(d);
                    if d.moving {
                        let now = st.ray_at(d.x0 + dx, d.y0 + dy);
                        let plane = st.doc.state().active_plane;
                        let change = gizmo_drag(&frame, handle, press, now);
                        if st.frame_gizmo {
                            let r = match change {
                                Some(GizmoChange::Origin(o)) => {
                                    st.edit_tool_frame(|f| f.origin = o, true)
                                }
                                Some(GizmoChange::Normal(n)) => Pov::canonical_from_normal(n)
                                    .map_err(DocError::from)
                                    .and_then(|pov| st.edit_tool_frame(|f| f.pov = pov, true)),
                                None => Ok(()),
                            };
                            if let Err(e) = r {
                                eprintln!("gizmo: {}", e.message_id());
                            }
                            drop(st);
                            this.refresh();
                            this.notify_document();
                            return;
                        }
                        let op = match change {
                            Some(GizmoChange::Origin(origin)) => {
                                Some(Operation::SetPlaneOrigin { plane, origin })
                            }
                            // The plane turns with its U and W ([MATH-2.9]).
                            Some(GizmoChange::Normal(n)) => {
                                frame.turned_to(n).ok().map(|f| Operation::SetPlaneAngles {
                                    plane,
                                    angles: f.angles(),
                                })
                            }
                            None => None,
                        };
                        if let Some(op) = op
                            && let Err(e) = st.edit_merging(op)
                        {
                            eprintln!("gizmo: {}", e.message_id());
                        }
                    }
                    drop(st);
                    this.refresh();
                    this.notify_document();
                    return;
                }
                if d.band {
                    d.moving = d.moving || dx.hypot(dy) >= DRAG_THRESHOLD;
                    st.band = d.moving.then_some(((d.x0, d.y0), (d.x0 + dx, d.y0 + dy)));
                    st.drag = Some(d);
                    drop(st);
                    this.overlay.queue_draw();
                    return;
                }
                if !d.moving {
                    if dx.hypot(dy) < DRAG_THRESHOLD {
                        return;
                    }
                    d.moving = true;
                    // Shift+left drag pans too, once it is clearly a drag and not a Shift+click.
                    if g.current_button() == 1
                        && d.modifiers.contains(gdk::ModifierType::SHIFT_MASK)
                    {
                        d.pan = true;
                    }
                    if !d.pan && st.orbit_about_cursor {
                        // Orbit about the surface point under the press position ([MATH-14.7]).
                        if let Some(hit) = st.pick(d.x0, d.y0) {
                            d.start = st.camera.begin_drag_about(d.x0, d.y0, w, h, hit.point);
                        }
                    }
                    st.hovered = None;
                }
                if d.pan {
                    st.camera.pan(dx - d.last.0, dy - d.last.1, h);
                    d.last = (dx, dy);
                } else {
                    st.camera.update_drag(&d.start, d.x0 + dx, d.y0 + dy, w, h);
                }
                st.drag = Some(d);
            }
            this.refresh();
        });
        let this = self.clone();
        drag.connect_drag_end(move |g, dx, dy| {
            let ended = this.state.borrow_mut().drag.take();
            let gizmo = this.state.borrow_mut().gizmo_drag.take();
            let ring = this.state.borrow_mut().ring_drag.take();
            if this.state.borrow().transform_drag.is_some() {
                this.state.borrow_mut().finish_transform();
                this.refresh();
                this.notify_document();
                return;
            }
            if ring.is_some() && ended.is_some_and(|d| d.moving) {
                this.state.borrow_mut().doc.end_merge();
                return;
            }
            if gizmo.is_some() {
                this.state.borrow_mut().doc.end_merge();
                if ended.is_some_and(|d| d.moving) {
                    this.announce_plane();
                    return;
                }
            }
            if let Some(d) = ended {
                if d.band && d.moving {
                    this.finish_band((d.x0, d.y0), (d.x0 + dx, d.y0 + dy), d.modifiers);
                } else if !d.moving && g.current_button() == 1 && !this.opened_by_click.take() {
                    this.click(d.x0, d.y0, d.modifiers);
                }
            }
        });
        self.widget.add_controller(drag);

        // Right click on a gizmo handle: type its value instead of dragging (ROADMAP §3.13).
        let typed = gtk::GestureClick::builder().button(3).build();
        let this = self.clone();
        typed.connect_pressed(move |g, _, x, y| {
            let handle = this.state.borrow().gizmo_handle_at(x, y);
            if let Some(handle) = handle {
                g.set_state(gtk::EventSequenceState::Claimed);
                this.ask_gizmo_value(handle, x, y);
            }
        });
        self.widget.add_controller(typed);

        // Double-click: open the group or instance under the pointer (ROADMAP §7 M3.12).
        let double = gtk::GestureClick::builder().button(1).build();
        let this = self.clone();
        double.connect_pressed(move |_, n, x, y| {
            if n != 2 {
                return;
            }
            let target = this.state.borrow_mut().openable_at(x, y);
            if let Some(id) = target
                && this.open_editing(id).is_ok()
            {
                this.opened_by_click.set(true);
            }
        });
        self.widget.add_controller(double);

        let motion = gtk::EventControllerMotion::new();
        let this = self.clone();
        motion.connect_motion(move |_, x, y| {
            let changed = {
                let mut st = this.state.borrow_mut();
                st.pointer = (x, y);
                // The gizmo handle under the pointer lights up, unless a drag is under way.
                let hover = if st.drag.is_some_and(|d| d.moving) {
                    st.gizmo_hover
                } else {
                    st.gizmo_handle_at(x, y)
                };
                let changed = hover != st.gizmo_hover;
                st.gizmo_hover = hover;
                changed
            };
            if changed {
                this.refresh();
            }
            this.schedule_hover();
        });
        let this = self.clone();
        motion.connect_leave(move |_| {
            let had = {
                let mut st = this.state.borrow_mut();
                st.gizmo_hover.take().is_some() | st.hovered.take().is_some()
            };
            if had {
                this.refresh();
            }
        });
        self.widget.add_controller(motion);

        // Wheel: zoom towards the point under the cursor ([MATH-14.5]).
        let scroll = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
        let this = self.clone();
        scroll.connect_scroll(move |c, _, dy| {
            if c.current_event_state()
                .contains(gdk::ModifierType::CONTROL_MASK)
            {
                // Ctrl+wheel: the slab's depth, ×1.1 per notch, one undo step per gesture.
                let r = this
                    .state
                    .borrow_mut()
                    .edit_section(|s| s.depth = (s.depth * 1.1f64.powf(-dy)).max(0.01), true);
                if let Err(e) = r {
                    eprintln!("slab: {}", e.message_id());
                }
                this.state.borrow_mut().doc.end_merge();
                this.refresh();
                this.notify_document();
                this.announce_slab();
                return glib::Propagation::Stop;
            }
            let (px, py) = this.state.borrow().pointer;
            this.zoom_at(1.15f64.powf(-dy), Some((px, py)));
            glib::Propagation::Stop
        });
        self.widget.add_controller(scroll);

        // Two-finger touch: pinch zooms, rotate orbits about the view axis.
        let zoom = gtk::GestureZoom::new();
        let last = Rc::new(Cell::new(1.0f64));
        let l = last.clone();
        zoom.connect_begin(move |_, _| l.set(1.0));
        let this = self.clone();
        zoom.connect_scale_changed(move |_, scale| {
            let f = scale / last.get();
            last.set(scale);
            this.zoom_at(f, None);
        });
        self.widget.add_controller(zoom);

        let keys = gtk::EventControllerKey::new();
        let this = self.clone();
        keys.connect_key_pressed(move |_, key, _, modifiers| {
            if modifiers.intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK) {
                return glib::Propagation::Proceed;
            }
            let step = |horizontal: bool, deg: f64| {
                this.state.borrow_mut().camera.orbit_step(horizontal, deg);
                this.refresh();
                glib::Propagation::Stop
            };
            let view = |v: CubeView| {
                this.go_to(v);
                glib::Propagation::Stop
            };
            let cube = |x, y, z| CubeView::new(x, y, z).expect("valid");
            if modifiers.contains(gdk::ModifierType::SHIFT_MASK) && this.state.borrow().gizmo {
                let nudge = match key {
                    gdk::Key::Right => Some((GizmoHandle::U, 1.0)),
                    gdk::Key::Left => Some((GizmoHandle::U, -1.0)),
                    gdk::Key::Up => Some((GizmoHandle::W, 1.0)),
                    gdk::Key::Down => Some((GizmoHandle::W, -1.0)),
                    gdk::Key::Page_Up => Some((GizmoHandle::N, 1.0)),
                    gdk::Key::Page_Down => Some((GizmoHandle::N, -1.0)),
                    _ => None,
                };
                if let Some((axis, sign)) = nudge {
                    if let Err(e) = this.state.borrow_mut().nudge_origin(axis, sign) {
                        eprintln!("gizmo: {}", e.message_id());
                    }
                    this.refresh();
                    this.notify_document();
                    this.announce_plane();
                    return glib::Propagation::Stop;
                }
            }
            if key == gdk::Key::Escape && this.state.borrow().pick_origin {
                this.state.borrow_mut().pick_origin = false;
                return glib::Propagation::Stop;
            }
            match key {
                gdk::Key::Left => step(true, -15.0),
                gdk::Key::Right => step(true, 15.0),
                gdk::Key::Up => step(false, -15.0),
                gdk::Key::Down => step(false, 15.0),
                gdk::Key::plus | gdk::Key::KP_Add | gdk::Key::equal => {
                    this.zoom_at(1.25, None);
                    glib::Propagation::Stop
                }
                gdk::Key::minus | gdk::Key::KP_Subtract => {
                    this.zoom_at(0.8, None);
                    glib::Propagation::Stop
                }
                gdk::Key::Home => {
                    this.state.borrow_mut().zoom_extents();
                    this.refresh();
                    glib::Propagation::Stop
                }
                gdk::Key::Escape => {
                    // Esc closes the open group or component first, then clears the selection.
                    if !this.close_editing(false) {
                        this.clear_selection();
                    }
                    glib::Propagation::Stop
                }
                gdk::Key::bracketleft | gdk::Key::bracketright => {
                    let steps = if key == gdk::Key::bracketright {
                        1.0
                    } else {
                        -1.0
                    };
                    if let Err(e) = this.state.borrow_mut().slice_through(steps) {
                        eprintln!("slab: {}", e.message_id());
                    }
                    this.refresh();
                    this.notify_document();
                    this.announce_slab();
                    glib::Propagation::Stop
                }
                gdk::Key::b | gdk::Key::B => {
                    {
                        let mut st = this.state.borrow_mut();
                        st.box_select = !st.box_select;
                    }
                    this.refresh();
                    glib::Propagation::Stop
                }
                gdk::Key::_1 | gdk::Key::KP_1 => view(cube(0, -1, 0)),
                gdk::Key::_3 | gdk::Key::KP_3 => view(cube(1, 0, 0)),
                gdk::Key::_7 | gdk::Key::KP_7 => view(cube(0, 0, 1)),
                gdk::Key::_0 | gdk::Key::KP_0 => view(cube(1, -1, 1)),
                _ => glib::Propagation::Proceed,
            }
        });
        self.widget.add_controller(keys);
    }

    /// Zooms by `factor` towards `at` (pixels) or the view centre.
    pub fn zoom_at(&self, factor: f64, at: Option<(f64, f64)>) {
        {
            let mut st = self.state.borrow_mut();
            let (w, h) = (f64::from(st.size.0), f64::from(st.size.1));
            let (px, py) = at.unwrap_or((w / 2.0, h / 2.0));
            st.camera.zoom_at(factor, px, py, w, h);
        }
        self.refresh();
    }

    /// Switches between trackball and turntable orbiting.
    pub fn set_orbit_mode(&self, mode: OrbitMode) {
        let mut st = self.state.borrow_mut();
        st.camera.mode = mode;
        if mode == OrbitMode::Turntable {
            st.camera.level_horizon();
        }
    }

    /// Starts an orbit driven by another widget (the navigation cube) about the pivot, as if
    /// the drag started at the view centre.
    pub fn begin_orbit(&self) -> DragStart {
        let st = self.state.borrow();
        let (w, h) = (f64::from(st.size.0), f64::from(st.size.1));
        st.camera.begin_drag(w / 2.0, h / 2.0, w, h)
    }

    /// Continues an orbit begun with [`Self::begin_orbit`] by a pointer offset in pixels.
    pub fn update_orbit(&self, start: &DragStart, dx: f64, dy: f64) {
        {
            let mut st = self.state.borrow_mut();
            let (w, h) = (f64::from(st.size.0), f64::from(st.size.1));
            st.camera
                .update_drag(start, w / 2.0 + dx * 2.0, h / 2.0 + dy * 2.0, w, h);
        }
        self.refresh();
    }
}

fn memory_texture(img: &sketch_render::RgbaImage) -> gdk::Texture {
    let bytes = glib::Bytes::from_owned(img.pixels.clone());
    gdk::MemoryTexture::new(
        img.width as i32,
        img.height as i32,
        gdk::MemoryFormat::R8g8b8a8,
        &bytes,
        img.width as usize * 4,
    )
    .upcast()
}

fn dmabuf_texture(
    widget: &impl IsA<gtk::Widget>,
    frame: &sketch_render::DmabufFrame,
) -> Result<gdk::Texture, glib::Error> {
    let builder = gdk::DmabufTextureBuilder::new();
    builder.set_display(&widget.display());
    builder.set_width(frame.width);
    builder.set_height(frame.height);
    builder.set_fourcc(frame.fourcc);
    builder.set_modifier(frame.modifier);
    builder.set_premultiplied(true);
    builder.set_n_planes(1);
    builder.set_fd(0, frame.fd);
    builder.set_stride(0, frame.stride);
    builder.set_offset(0, 0);
    // SAFETY: the fd and the buffer stay valid until the release function runs; the renderer
    // does not reuse the buffer before that (its slot stays busy).
    #[allow(unsafe_code)] // the only unsafe call of the app, see SAFETY above
    unsafe {
        builder.build_with_release_func(frame.release())
    }
}

/// Letters at the positive ends of the axes (colour is never the only cue, ROADMAP §5.5).
/// The rubber band: solid for a window (left→right), dashed for a crossing (right→left).
fn draw_band(st: &ViewState, cr: &gtk::cairo::Context) {
    let Some(((x0, y0), (x1, y1))) = st.band else {
        return;
    };
    let (r, g, b) = (0.21, 0.52, 0.89);
    cr.rectangle(x0.min(x1), y0.min(y1), (x1 - x0).abs(), (y1 - y0).abs());
    cr.set_source_rgba(r, g, b, 0.12);
    let _ = cr.fill_preserve();
    cr.set_source_rgba(r, g, b, 0.9);
    cr.set_line_width(1.0);
    if x1 < x0 {
        cr.set_dash(&[5.0, 3.0], 0.0);
    }
    let _ = cr.stroke();
    cr.set_dash(&[], 0.0);
}

fn draw_axis_letters(st: &ViewState, cr: &gtk::cairo::Context, w: f64, h: f64) {
    if !st.grid {
        return;
    }
    let (_, radius) = st.bounds();
    let extent = grid_extent(radius, st.unit.grid_spacing_mm());
    let dark = st.theme == Theme::Dark;
    cr.select_font_face(
        "Sans",
        gtk::cairo::FontSlant::Normal,
        gtk::cairo::FontWeight::Bold,
    );
    cr.set_font_size(13.0);
    for (letter, end, rgb) in [
        ("X", DVec3::new(extent, 0.0, 0.0), (0.88, 0.11, 0.14)),
        ("Y", DVec3::new(0.0, extent, 0.0), (0.15, 0.64, 0.41)),
        ("Z", DVec3::new(0.0, 0.0, extent), (0.21, 0.52, 0.89)),
    ] {
        let (_, _, back) = st.camera.axes();
        if !st.camera.orthographic && (st.camera.eye() - end).dot(back) <= 0.0 {
            continue; // behind the camera
        }
        let (x, y) = st.camera.project(end, w, h);
        if !(0.0..=w).contains(&x) || !(0.0..=h).contains(&y) {
            continue;
        }
        let (x, y) = (x + 6.0, y - 6.0);
        cr.move_to(x, y);
        cr.text_path(letter);
        if dark {
            cr.set_source_rgba(0.0, 0.0, 0.0, 0.8);
        } else {
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.9);
        }
        cr.set_line_width(3.0);
        let _ = cr.stroke_preserve();
        cr.set_source_rgb(rgb.0, rgb.1, rgb.2);
        let _ = cr.fill();
    }
}

/// Shows the slab (the Highlight mode) when no section mode shows it: moving or picking with
/// an invisible slab would show nothing.
fn show_slab(s: &mut Section) {
    if SectionMode::effective(&s.mode, s.isolate) == SectionMode::Off {
        s.mode = SectionMode::Highlight.name().to_lowercase();
    }
}

/// The screen-reader text for the section display: mode, slab and keys.
pub fn slab_description(
    locale: &str,
    st: &sketch_doc::DocumentState,
    mode: SectionMode,
    unit: Unit,
    gizmo: bool,
) -> String {
    let t = |id: &str| crate::i18n::tr(locale, id);
    let comma = locale == "pl";
    let s = &st.section;
    let len = |v: f64| sketch_core::units::format_length(v, unit, 1, comma);
    let mut text = format!("{}: {}", t("Section view"), t(mode.name()));
    if mode != SectionMode::Off {
        let plane = &st.planes[&st.active_plane];
        let o = plane.origin;
        text.push_str(&format!(
            " — {} {}, {} {}; {} {}; {}; {}",
            t("slab centred on the plane"),
            plane.name,
            t("depth"),
            len(s.depth),
            t("origin"),
            len(o.x),
            len(o.y),
            len(o.z),
        ));
        if s.isolate {
            text.push_str(&format!(", {}", t("isolated")));
        }
        text.push_str(". ");
        text.push_str(&t(
            "[ and ] step the slab through the model, Ctrl+wheel changes its depth",
        ));
        if gizmo {
            text.push_str("; ");
            text.push_str(&t(
                "Slab gizmo: Shift+arrows move the plane and its slab along U and W, Shift+Page Up and Page Down by the slab's depth",
            ));
        }
    }
    text
}

/// The document's name for a renderer element kind (curves are not document elements yet).
fn picked_kind(kind: ElementKind) -> Option<sketch_doc::PickedKind> {
    match kind {
        ElementKind::Face => Some(sketch_doc::PickedKind::Face),
        ElementKind::Vertex => Some(sketch_doc::PickedKind::Vertex),
        ElementKind::Edge => Some(sketch_doc::PickedKind::Edge),
        ElementKind::Curve => None,
    }
}

/// What a value typed on a gizmo handle is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GizmoValue {
    /// A length along an arrow (in the document's unit, or percent of the scale of 100 %).
    Length,
    /// An angle about a ring (in the chosen angle unit unless it carries its own).
    Angle,
    /// A scale factor along an arrow (`1.5`, or `150 %`).
    Factor,
}

/// Reads a value typed on a gizmo handle; `None` when it is not one.
fn parse_gizmo_value(
    text: &str,
    kind: GizmoValue,
    unit: Unit,
    angles: sketch_core::AngleUnit,
    scale: f64,
) -> Option<f64> {
    let number = |t: &str| t.trim().replace(',', ".").parse::<f64>().ok();
    let v = match kind {
        GizmoValue::Length => sketch_core::units::parse_length_or_percent(text, unit, scale).ok(),
        GizmoValue::Angle => sketch_core::units::parse_angle_in(text, angles),
        GizmoValue::Factor => match text.trim().strip_suffix('%') {
            Some(p) => number(p).map(|p| p / 100.0),
            None => number(text),
        },
    }?;
    (v.is_finite() && (kind != GizmoValue::Factor || v > 0.0)).then_some(v)
}
