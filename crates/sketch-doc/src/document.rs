// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The document: state, timeline (ROADMAP §3.9), undo (§5.2) and the selection (§3.4).
//!
//! Model undo restores snapshots of the state *and* the timeline, so undoing a timeline edit
//! restores the previous timeline. Snapshots share meshes through `Arc`, so a snapshot of an
//! edit costs roughly the size of what the edit changed. The undo history is limited by
//! memory, not by count. The selection has its own undo (Ctrl+Alt+Z).

use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{Hash, Hasher};

use serde::{Deserialize, Serialize};

use crate::model::{DocumentState, ElementRef, Id, Plane, SectionPlane};
use crate::ops::{DocError, Lineage, Operation, SlabCut};
use crate::selection::Selection;

/// Continuous edits closer together than this merge into one undo step (ROADMAP §5.2).
pub const MERGE_WINDOW_MS: u64 = 500;

/// Default memory budget of the undo history (bytes).
pub const DEFAULT_UNDO_BUDGET: usize = 256 * 1024 * 1024;

/// One operation on the timeline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Feature {
    /// Stable id of the feature.
    pub id: Id,
    /// The recorded operation with its parameters.
    pub op: Operation,
    /// Skipped when the timeline is recomputed.
    #[serde(default)]
    pub suppressed: bool,
    /// Why the feature failed in the last recompute (message id); later features still run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// The history of operations that produces the document (ROADMAP §3.9).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Timeline {
    /// Features in order.
    pub features: Vec<Feature>,
    /// Roll-back marker: features before it are active; new features are inserted here.
    pub marker: usize,
}

#[derive(Debug, Clone)]
struct Snapshot {
    label: &'static str,
    state: DocumentState,
    timeline: Timeline,
    bytes: usize,
}

/// The result of an edit: what vanished from the selection.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EditReport {
    /// Selected elements that no longer exist (reported, never silently dropped).
    pub vanished: Vec<ElementRef>,
}

/// A document with its timeline, model undo and selection.
#[derive(Debug, Clone)]
pub struct Document {
    base: DocumentState,
    state: DocumentState,
    timeline: Timeline,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    undo_bytes: usize,
    /// Memory budget of the undo history (bytes).
    pub undo_budget: usize,
    last_edit_ms: Option<u64>,
    next_feature: u64,
    issued: u64,
    revision: u64,
    model_revision: u64,
    saved_revision: u64,
    /// Parametric mode shows the timeline; direct modelling (the default) records it hidden.
    pub parametric: bool,
    /// The selection.
    pub selection: Selection,
    /// Open groups and instances, outermost first (ROADMAP §7 M3.12); not part of model undo.
    editing: Vec<Id>,
    /// Name of the object a slice cut out by a transform in the section scope becomes; `{}`
    /// stands for the name of the body it was cut from (the window sets a translation).
    pub slice_name: String,
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

impl Document {
    /// A new empty document whose active plane is the floor plan.
    pub fn new() -> Self {
        Self::from_parts(DocumentState::default(), Timeline::default())
    }

    /// An empty document in `unit`, its section slab one of the unit deep.
    pub fn in_unit(unit: sketch_core::Unit) -> Self {
        let base = DocumentState {
            unit,
            section: crate::model::Section::in_unit(unit),
            ..DocumentState::default()
        };
        Self::from_parts(base, Timeline::default())
    }

    /// A document from a base state and a timeline (as loaded from a file); the timeline is
    /// replayed up to its marker.
    pub fn from_parts(base: DocumentState, timeline: Timeline) -> Self {
        let next_feature = timeline.features.iter().map(|f| f.id.0).max().unwrap_or(0);
        let mut doc = Self {
            state: base.clone(),
            base,
            timeline,
            undo: Vec::new(),
            redo: Vec::new(),
            undo_bytes: 0,
            undo_budget: DEFAULT_UNDO_BUDGET,
            last_edit_ms: None,
            next_feature,
            issued: 0,
            revision: 0,
            model_revision: 0,
            saved_revision: 0,
            parametric: false,
            selection: Selection::default(),
            editing: Vec::new(),
            slice_name: "{} slice".into(),
        };
        doc.replay();
        doc
    }

    /// The state the timeline starts from.
    pub fn base(&self) -> &DocumentState {
        &self.base
    }

    /// Current state.
    pub fn state(&self) -> &DocumentState {
        &self.state
    }

    /// The timeline.
    pub fn timeline(&self) -> &Timeline {
        &self.timeline
    }

    /// The active sketch plane.
    pub fn active_plane(&self) -> &Plane {
        &self.state.planes[&self.state.active_plane]
    }

    /// Increases with every change of the state, timeline or selection.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Increases with every change of the state or timeline (not of the selection).
    pub fn model_revision(&self) -> u64 {
        self.model_revision
    }

    /// Whether there are changes since the last save (the selection is not saved, so
    /// selecting does not count).
    pub fn is_dirty(&self) -> bool {
        self.model_revision != self.saved_revision
    }

    /// Marks the document as changed since its last save (e.g. a recovered autosave).
    pub fn mark_unsaved(&mut self) {
        self.saved_revision = u64::MAX;
    }

    /// Marks the current revision as saved.
    pub fn mark_saved(&mut self) {
        self.saved_revision = self.model_revision;
    }

    /// Labels of the undo steps, oldest first.
    pub fn undo_labels(&self) -> Vec<&'static str> {
        self.undo.iter().map(|s| s.label).collect()
    }

    /// Labels of the redo steps, next first.
    pub fn redo_labels(&self) -> Vec<&'static str> {
        self.redo.iter().rev().map(|s| s.label).collect()
    }

    /// Memory used by the undo history (estimate, bytes).
    pub fn undo_bytes(&self) -> usize {
        self.undo_bytes
    }

    /// Hands out an id for an object created by the next operation.
    /// Ids are never reused, not even after undo; the state is not changed (the operation
    /// that uses the id reserves it).
    pub fn fresh_id(&mut self) -> Id {
        self.issued = self.issued.max(self.state.next_id) + 1;
        Id(self.issued)
    }

    /// The operation that adds a series of section planes through the whole model (ROADMAP
    /// §3.15 *Section plane series*): parallel to the active plane, `depth` apart (default: the
    /// section's depth) and in step with it, from one end of the model to the other along its
    /// normal `[MATH-15.3]`. Each records the active plane's turn and size and the depth, and is
    /// named `name` and its number.
    pub fn plan_section_series(
        &mut self,
        name: &str,
        depth: Option<f64>,
    ) -> Result<Operation, DocError> {
        let depth = depth.unwrap_or(self.state.section.depth);
        if !(depth > 0.0 && depth.is_finite()) {
            return Err(DocError::SectionDepth);
        }
        let plane = self.active_plane().clone();
        let frame = plane.frame();
        let scene = crate::Scene::build(&self.state, &[]);
        let (lo, hi) = scene
            .mesh
            .positions
            .iter()
            .map(|p| (*p - frame.origin).dot(frame.n))
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), t| {
                (lo.min(t), hi.max(t))
            });
        if lo > hi {
            return Err(DocError::NothingToCut);
        }
        let offsets = sketch_core::section::series_offsets(lo, hi, depth)
            .ok_or(DocError::TooManySectionPlanes)?;
        let first = self.state.section_planes.len() + 1;
        let planes = offsets
            .iter()
            .enumerate()
            .map(|(k, t)| {
                let sp = SectionPlane {
                    name: format!("{name} {}", first + k),
                    origin: frame.origin + frame.n * *t,
                    pov: plane.pov(),
                    scale: plane.scale,
                    angles: plane.angles,
                    size: plane.size,
                    depth,
                };
                (self.fresh_id(), sp)
            })
            .collect();
        Ok(Operation::AddSectionPlanes { planes })
    }

    /// The operation of a Move, Rotate, Scale, Mirror or Array of `elements` in `frame`, with
    /// fresh ids for the copies, and what it leaves to select: the top-level copies it will
    /// create (one per copied object and copy, in order) or, in the section scope, the slices.
    ///
    /// In the section scope (ROADMAP §3.15 *Transforms in the section*) a Move, Rotate, Scale
    /// or Mirror first cuts the section slab out of the bodies that hold the selection: each
    /// slice becomes a new object and is what moves; a body wholly in the slab moves whole,
    /// and what lies outside the slab stays. With `copy` the bodies stay whole and the slices
    /// are copies (a body wholly in the slab is copied too). Arrays and edits inside an open
    /// group or component do not cut. Fails when nothing selected reaches into the slab.
    pub fn plan_transform(
        &mut self,
        elements: Vec<ElementRef>,
        frame: crate::model::ToolFrame,
        kind: crate::ops::TransformKind,
        copy: bool,
    ) -> Result<(Operation, Vec<ElementRef>), DocError> {
        let cut = if kind.is_array() {
            None
        } else {
            self.plan_cut(&elements, copy)?
        };
        let copies = if cut.is_some() { 0 } else { kind.copies(copy) };
        let sizes: Vec<(Id, usize)> = elements
            .iter()
            .filter_map(|e| match e {
                ElementRef::Object(id) => Some((*id, crate::ops::subtree_size(&self.state, *id))),
                _ => None,
            })
            .collect();
        let mut ids = Vec::new();
        let mut tops = Vec::new();
        for _ in 0..copies {
            for (_, size) in &sizes {
                for k in 0..*size {
                    let id = self.fresh_id();
                    if k == 0 {
                        tops.push(ElementRef::Object(id));
                    }
                    ids.push(id);
                }
            }
        }
        if let Some(c) = &cut {
            tops = c.results();
        }
        let op = Operation::Transform {
            elements,
            frame,
            kind,
            copy,
            ids,
            via: Vec::new(),
            cut,
        };
        Ok((op, tops))
    }

    /// The slab a transform of `elements` cuts out first, if any (see
    /// [`Document::plan_transform`]).
    fn plan_cut(
        &mut self,
        elements: &[ElementRef],
        copy: bool,
    ) -> Result<Option<SlabCut>, DocError> {
        use crate::selection::Scope;
        if self.selection.scope != Scope::InSection || !self.editing.is_empty() {
            return Ok(None);
        }
        let Some(slab) = self.state.section_slab() else {
            return Ok(None);
        };
        // A drag goes on with the slices the previous step of the same drag cut out.
        if !copy
            && self.last_edit_ms.is_some()
            && let Some(previous) = self.timeline.marker.checked_sub(1)
            && let Operation::Transform { cut: Some(c), .. } = &self.timeline.features[previous].op
        {
            let a: BTreeSet<ElementRef> = c.results().into_iter().collect();
            let b: BTreeSet<ElementRef> = elements.iter().copied().collect();
            if a == b {
                return Ok(None);
            }
        }
        let (lo, hi) = slab.range();
        let (n, o) = (slab.frame.n, slab.frame.origin);
        let eps = 1e-9 * (1.0 + slab.depth);
        let mut pieces = Vec::new();
        let mut whole = Vec::new();
        for body in self.state.bodies_of(elements) {
            let (Some(mesh), t) = (self.state.mesh(body), self.state.world_transform(body)) else {
                continue;
            };
            let (min, max) = mesh
                .vertices
                .iter()
                .map(|v| n.dot(t.transform_point3(v.pos) - o))
                .fold((f64::MAX, f64::MIN), |(a, b), d| (a.min(d), b.max(d)));
            let scale = 1e-9 * (1.0 + min.abs().max(max.abs()));
            let tol = eps.max(scale);
            if max <= lo + tol || min >= hi - tol {
                continue;
            }
            if !copy && min >= lo - tol && max <= hi + tol {
                whole.push(body);
                continue;
            }
            let name = self
                .slice_name
                .replace("{}", &self.state.objects[&body].name);
            pieces.push(crate::ops::SlabPiece {
                body,
                piece: self.fresh_id(),
                name,
            });
        }
        if pieces.is_empty() && whole.is_empty() {
            return Err(DocError::NothingInSection);
        }
        Ok(Some(SlabCut {
            normal: n,
            origin: o,
            range: (lo, hi),
            pieces,
            whole,
            keep: copy,
        }))
    }

    /// Whether the section slab is in use: the selection scope is *In section*, or the view
    /// shows the section (a section mode, isolation or a switched-on section plane).
    pub fn section_in_use(&self) -> bool {
        let st = &self.state;
        self.selection.scope == crate::selection::Scope::InSection
            || st.section.mode != "off"
            || st.section.isolate
            || st.active_section_plane.is_some()
    }

    /// Plans *Cut out* of `elements` (ROADMAP §3.15): every body selected whole, or in a selected
    /// group, has what lies in the section slab cut out, both parts closed; selected faces have
    /// their parts in the slab cut out, open. A selected edge or vertex counts for the faces
    /// all of whose edges or corners are selected. With `copy` the bodies stay whole. Returns
    /// the operation and the slices it makes.
    pub fn plan_cut_out(
        &mut self,
        elements: &[ElementRef],
        copy: bool,
    ) -> Result<(Operation, Vec<ElementRef>), DocError> {
        if !self.section_in_use() {
            return Err(DocError::SectionOff);
        }
        let slab = self.state.section_slab().ok_or(DocError::SectionOff)?;
        let (lo, hi) = slab.range();
        let (n, o) = (slab.frame.n, slab.frame.origin);
        let whole = self.state.bodies_of(
            &elements
                .iter()
                .filter(|e| matches!(e, ElementRef::Object(_)))
                .copied()
                .collect::<Vec<_>>(),
        );
        // The faces each body has selected, directly or through all their edges or corners.
        let mut chosen: BTreeMap<Id, BTreeSet<u32>> = BTreeMap::new();
        for body in self.state.bodies_of(elements) {
            if whole.contains(&body) {
                continue;
            }
            let Some(mesh) = self.state.mesh(body) else {
                continue;
            };
            let mut faces = BTreeSet::new();
            let mut edges = BTreeSet::new();
            let mut corners = BTreeSet::new();
            for e in elements {
                match *e {
                    ElementRef::Face { body: b, f } if b == body => {
                        faces.insert(f);
                    }
                    ElementRef::Edge { body: b, a, b: c } if b == body => {
                        edges.insert(crate::polymesh::edge_key(a, c));
                    }
                    ElementRef::Vertex { body: b, v } if b == body => {
                        corners.insert(v);
                    }
                    _ => {}
                }
            }
            for f in &mesh.faces {
                let k = f.verts.len();
                let ring =
                    (0..k).map(|i| crate::polymesh::edge_key(f.verts[i], f.verts[(i + 1) % k]));
                if faces.contains(&f.id)
                    || (!edges.is_empty() && ring.clone().all(|e| edges.contains(&e)))
                    || (!corners.is_empty() && f.verts.iter().all(|v| corners.contains(v)))
                {
                    chosen.entry(body).or_default().insert(f.id);
                }
            }
        }
        let mut pieces = Vec::new();
        let candidates = whole
            .iter()
            .map(|b| (*b, BTreeSet::new()))
            .chain(chosen)
            .collect::<Vec<_>>();
        for (body, faces) in candidates {
            let (Some(mesh), t) = (self.state.mesh(body), self.state.world_transform(body)) else {
                continue;
            };
            let index = mesh.vertex_index();
            let ids: Vec<u32> = if faces.is_empty() {
                mesh.vertices.iter().map(|v| v.id).collect()
            } else {
                mesh.faces
                    .iter()
                    .filter(|f| faces.contains(&f.id))
                    .flat_map(|f| f.verts.iter().copied())
                    .collect()
            };
            let (min, max) = ids
                .iter()
                .map(|id| n.dot(t.transform_point3(mesh.vertices[index[id]].pos) - o))
                .fold((f64::MAX, f64::MIN), |(a, b), d| (a.min(d), b.max(d)));
            let tol = 1e-9 * (1.0 + slab.depth + min.abs().max(max.abs()));
            if max <= lo + tol || min >= hi - tol {
                continue;
            }
            // A body wholly in the slab has nothing to be cut away from, unless copied.
            if faces.is_empty() && !copy && min >= lo - tol && max <= hi + tol {
                continue;
            }
            let name = self
                .slice_name
                .replace("{}", &self.state.objects[&body].name);
            pieces.push(crate::ops::CutOutPiece {
                body,
                faces,
                group: self.fresh_id(),
                piece: self.fresh_id(),
                name,
            });
        }
        if pieces.is_empty() {
            return Err(DocError::NothingInSection);
        }
        let cut = crate::ops::CutOut {
            normal: n,
            origin: o,
            range: (lo, hi),
            pieces,
            keep: copy,
        };
        let tops = cut.results();
        Ok((Operation::CutOut { cut }, tops))
    }

    /// Where the transform gizmo of `elements` sits: the middle of their vertices; in the
    /// section scope moved along the slab's normal into the slab, to the middle of what a
    /// transform there changes. `None` when they have no vertices.
    pub fn gizmo_centre(&self, elements: &[ElementRef]) -> Option<glam::DVec3> {
        let c = self.state.centre_of(elements)?;
        if self.selection.scope != crate::selection::Scope::InSection {
            return Some(c);
        }
        let Some(slab) = self.state.section_slab() else {
            return Some(c);
        };
        let (lo, hi) = slab.range();
        let d = slab.signed_distance(c);
        Some(c + slab.frame.n * (d.clamp(lo, hi) - d))
    }

    /// The highest id handed out by [`Document::fresh_id`] (stored in files).
    pub fn issued_ids(&self) -> u64 {
        self.issued.max(self.state.next_id)
    }

    /// Restores the id counter of a loaded document.
    pub fn set_issued_ids(&mut self, issued: u64) {
        self.issued = self.issued.max(issued);
    }

    fn bump(&mut self) {
        self.revision += 1;
    }

    fn snapshot(&self, label: &'static str) -> Snapshot {
        Snapshot {
            label,
            bytes: self.state.bytes() + self.timeline.features.len() * 256,
            state: self.state.clone(),
            timeline: self.timeline.clone(),
        }
    }

    fn push_undo(&mut self, snap: Snapshot) {
        self.undo_bytes += snap.bytes;
        self.undo.push(snap);
        self.redo.clear();
        while self.undo_bytes > self.undo_budget && self.undo.len() > 1 {
            let old = self.undo.remove(0);
            self.undo_bytes -= old.bytes;
        }
    }

    /// Applies an operation as a new undo step and a new feature at the roll-back marker.
    /// A failed operation changes nothing.
    pub fn apply(&mut self, op: Operation) -> Result<EditReport, DocError> {
        self.apply_at(op, None)
    }

    /// Like [`Document::apply`], but an edit that continues the previous one within
    /// [`MERGE_WINDOW_MS`] (a drag, a slider, repeated typing) merges into the same undo step
    /// and feature. `now_ms` is a monotonic clock in milliseconds.
    pub fn apply_merging(&mut self, op: Operation, now_ms: u64) -> Result<EditReport, DocError> {
        self.apply_at(op, Some(now_ms))
    }

    /// Ends a continuous edit (mouse release): the next edit starts a new undo step.
    pub fn end_merge(&mut self) {
        self.last_edit_ms = None;
    }

    fn apply_at(&mut self, op: Operation, now_ms: Option<u64>) -> Result<EditReport, DocError> {
        let op = self.through_context(op);
        let merging = match (now_ms, self.last_edit_ms) {
            (Some(now), Some(last)) => now.saturating_sub(last) <= MERGE_WINDOW_MS,
            _ => false,
        };
        let marker = self.timeline.marker;
        if merging && marker > 0 && !self.undo.is_empty() {
            let previous = &self.timeline.features[marker - 1];
            if let Some(merged) = op.merge_after(&previous.op) {
                // Recompute from the state before the merged step.
                let mut state = self
                    .undo
                    .last()
                    .map(|s| s.state.clone())
                    .unwrap_or_default();
                merged.apply(&mut state)?;
                // The selection follows the increment only.
                let lineage = op.apply(&mut self.state.clone())?;
                self.state = state;
                self.timeline.features[marker - 1].op = merged;
                self.redo.clear();
                self.last_edit_ms = now_ms;
                return Ok(self.after_edit(&lineage));
            }
        }
        let mut state = self.state.clone();
        let lineage = op.apply(&mut state)?;
        let snap = self.snapshot(op.label());
        self.push_undo(snap);
        self.state = state;
        self.next_feature += 1;
        self.timeline.features.insert(
            marker,
            Feature {
                id: Id(self.next_feature),
                op,
                suppressed: false,
                error: None,
            },
        );
        self.timeline.marker += 1;
        self.last_edit_ms = now_ms;
        Ok(self.after_edit(&lineage))
    }

    fn after_edit(&mut self, lineage: &Lineage) -> EditReport {
        self.flag_constructions();
        // An edit or undo may remove an open group or instance: close it and what it holds.
        self.editing = crate::editing::valid_prefix(&self.state, &self.editing);
        self.bump();
        self.model_revision += 1;
        let mut vanished = self.selection.apply_lineage(lineage);
        for e in self.selection.prune(&self.state) {
            if !vanished.contains(&e) {
                vanished.push(e);
            }
        }
        EditReport { vanished }
    }

    /// Undoes the last model step (the selection's own history is kept).
    pub fn undo(&mut self) -> Result<EditReport, DocError> {
        let snap = self.undo.pop().ok_or(DocError::NothingToUndo)?;
        self.undo_bytes -= snap.bytes;
        let current = self.snapshot(snap.label);
        self.redo.push(current);
        self.state = snap.state;
        self.timeline = snap.timeline;
        self.last_edit_ms = None;
        Ok(self.after_edit(&Lineage::default()))
    }

    /// Redoes the last undone model step.
    pub fn redo(&mut self) -> Result<EditReport, DocError> {
        let snap = self.redo.pop().ok_or(DocError::NothingToUndo)?;
        let current = self.snapshot(snap.label);
        self.undo_bytes += current.bytes;
        self.undo.push(current);
        self.state = snap.state;
        self.timeline = snap.timeline;
        self.last_edit_ms = None;
        Ok(self.after_edit(&Lineage::default()))
    }

    /// Flags the timeline feature of every construction plane that could not follow its inputs
    /// (ROADMAP §7 M3.4), and clears the flag once it can again.
    fn flag_constructions(&mut self) {
        let marker = self.timeline.marker.min(self.timeline.features.len());
        for f in &mut self.timeline.features[..marker] {
            if let Operation::AddConstructionPlane { id, .. } = &f.op
                && let Some(p) = self.state.planes.get(id)
            {
                f.error = p.broken.clone();
            }
        }
    }

    /// Recomputes the state from the base and the active, unsuppressed features. Features
    /// that fail are flagged with an error; the rest still run.
    fn replay(&mut self) {
        let mut state = self.base.clone();
        let marker = self.timeline.marker.min(self.timeline.features.len());
        self.timeline.marker = marker;
        for f in &mut self.timeline.features[..marker] {
            f.error = None;
            if f.suppressed {
                continue;
            }
            if let Err(e) = f.op.apply(&mut state) {
                f.error = Some(e.message_id().to_owned());
            }
        }
        // Ids handed out before a roll-back stay used.
        state.next_id = state.next_id.max(self.state.next_id);
        self.state = state;
    }

    fn timeline_edit(
        &mut self,
        label: &'static str,
        edit: impl FnOnce(&mut Timeline) -> Result<(), DocError>,
    ) -> Result<EditReport, DocError> {
        let snap = self.snapshot(label);
        let mut timeline = self.timeline.clone();
        edit(&mut timeline)?;
        self.push_undo(snap);
        self.timeline = timeline;
        self.replay();
        self.last_edit_ms = None;
        let recomputed = self.selection.recompute(&self.state);
        let mut report = self.after_edit(&Lineage::default());
        report.vanished.extend(recomputed);
        Ok(report)
    }

    fn feature_index(&self, feature: Id) -> Result<usize, DocError> {
        self.timeline
            .features
            .iter()
            .position(|f| f.id == feature)
            .ok_or(DocError::NoSuchElement)
    }

    /// Moves the roll-back marker so that `count` features are active.
    pub fn rollback_to(&mut self, count: usize) -> Result<EditReport, DocError> {
        if count > self.timeline.features.len() {
            return Err(DocError::NoSuchElement);
        }
        self.timeline_edit("Move timeline marker", |t| {
            t.marker = count;
            Ok(())
        })
    }

    /// Suppresses or restores a feature.
    pub fn suppress(&mut self, feature: Id, suppressed: bool) -> Result<EditReport, DocError> {
        let i = self.feature_index(feature)?;
        self.timeline_edit("Suppress feature", |t| {
            t.features[i].suppressed = suppressed;
            Ok(())
        })
    }

    /// Replaces the parameters of a feature; later features are recomputed.
    pub fn edit_feature(&mut self, feature: Id, op: Operation) -> Result<EditReport, DocError> {
        let i = self.feature_index(feature)?;
        if self.timeline.features[i].op.name() != op.name() {
            return Err(DocError::WrongKind);
        }
        self.timeline_edit("Edit feature", |t| {
            t.features[i].op = op;
            Ok(())
        })
    }

    /// Deletes a feature from the timeline; later features are recomputed.
    pub fn delete_feature(&mut self, feature: Id) -> Result<EditReport, DocError> {
        let i = self.feature_index(feature)?;
        self.timeline_edit("Delete feature", |t| {
            t.features.remove(i);
            if i < t.marker {
                t.marker -= 1;
            }
            Ok(())
        })
    }

    /// Deterministic hash of the state, used by `@undoable` scenarios.
    pub fn state_hash(&self) -> String {
        state_hash(&self.state)
    }

    /// Notes a selection change (the selection is not part of model undo).
    pub fn selection_changed(&mut self) {
        self.bump();
    }

    /// The open groups and instances, outermost first (empty: nothing is open).
    pub fn editing(&self) -> &[Id] {
        &self.editing
    }

    /// Opens a group or instance to edit it in place (ROADMAP §7 M3.12); the objects that
    /// hold it are opened too. The selection is cleared: only what is inside can be picked.
    pub fn open(&mut self, id: Id) -> Result<(), DocError> {
        self.editing = crate::editing::open(&self.state, &self.editing, id)?;
        let st = self.state.clone();
        self.selection.clear(&st);
        self.bump();
        Ok(())
    }

    /// Closes the innermost open object and selects it; returns it (`None` if nothing was
    /// open). With `all`, closes every open object and selects the outermost.
    pub fn close(&mut self, all: bool) -> Option<Id> {
        let closed = if all {
            let first = self.editing.first().copied();
            self.editing.clear();
            first
        } else {
            self.editing.pop()
        }?;
        let st = self.state.clone();
        let _ = self.selection.pick(
            &st,
            crate::selection::PickMethod::Elements {
                elements: vec![ElementRef::Object(closed)],
                how: "close".into(),
            },
            Some(crate::selection::Operator::Replace),
        );
        self.bump();
        Some(closed)
    }

    /// Whether an element can be picked in the open context.
    pub fn in_context(&self, e: &ElementRef) -> bool {
        crate::editing::in_context(&self.state, &self.editing, e)
    }

    /// Picks like [`Selection::pick`], kept to the open context: *All* means everything inside
    /// the innermost open object, and elements outside it are dropped.
    pub fn pick(
        &mut self,
        method: crate::selection::PickMethod,
        operator: Option<crate::selection::Operator>,
    ) -> Result<usize, crate::selection::SelectionError> {
        use crate::selection::PickMethod;
        let st = self.state.clone();
        let method = match method {
            PickMethod::All if !self.editing.is_empty() => {
                let filter = &self.selection.filter;
                let kinds: BTreeSet<crate::model::Kind> = if filter.0.is_empty() {
                    let current: BTreeSet<_> = self
                        .selection
                        .items()
                        .iter()
                        .filter_map(|e| st.kind_of(e))
                        .collect();
                    if current.is_empty() {
                        // Like the top level: the objects directly inside.
                        use crate::model::Kind;
                        [Kind::Body, Kind::Group, Kind::Instance]
                            .into_iter()
                            .collect()
                    } else {
                        current
                    }
                } else {
                    filter.0.clone()
                };
                PickMethod::Elements {
                    elements: crate::editing::elements_in_context(&st, &self.editing, |k| {
                        kinds.contains(&k)
                    }),
                    how: "all".into(),
                }
            }
            other => other,
        };
        self.selection.pick(&st, method, operator)?;
        if !self.editing.is_empty() {
            let path = self.editing.clone();
            self.selection
                .retain(|e| crate::editing::in_context(&st, &path, e));
        }
        self.bump();
        Ok(self.selection.items().len())
    }

    /// Edits through open instances: a Move or Transform made while something is open
    /// records the editing path, so that its amounts are in world terms there.
    fn through_context(&self, op: Operation) -> Operation {
        if self.editing.is_empty() {
            return op;
        }
        match op {
            Operation::Move {
                elements,
                delta,
                via,
            } if via.is_empty() => Operation::Move {
                elements,
                delta,
                via: self.editing.clone(),
            },
            Operation::Transform {
                elements,
                frame,
                kind,
                copy,
                ids,
                via,
                cut,
            } if via.is_empty() => Operation::Transform {
                elements,
                frame,
                kind,
                copy,
                ids,
                via: self.editing.clone(),
                cut,
            },
            other => other,
        }
    }

    /// Ids of all objects (bodies, groups and instances).
    pub fn object_ids(&self) -> BTreeSet<Id> {
        self.state.objects.keys().copied().collect()
    }
}

/// Deterministic hash of a state.
pub fn state_hash(state: &DocumentState) -> String {
    let json = serde_json::to_string(state).expect("state serialises");
    let mut hasher = DefaultHasher::new();
    json.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

#[cfg(test)]
mod checks;

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use glam::DVec3;
    use sketch_core::Pov;

    use super::*;
    use crate::polymesh::PolyMesh;

    fn add_box(doc: &mut Document) -> Id {
        let id = doc.fresh_id();
        doc.apply(Operation::AddBody {
            id,
            name: "Box".into(),
            mesh: Arc::new(PolyMesh::cuboid(DVec3::ZERO, DVec3::splat(10.0))),
            parent: None,
        })
        .unwrap();
        id
    }

    #[test]
    fn new_document_opens_on_the_floor_plan() {
        assert_eq!(Document::new().active_plane().pov(), Pov::FLOOR_PLAN);
    }

    #[test]
    fn undo_restores_state_and_timeline() {
        let mut doc = Document::new();
        let before = doc.state_hash();
        doc.apply(Operation::SetPlanePov {
            plane: crate::model::FLOOR_PLAN,
            pov: Pov::new(0.0, 0.0, 100.0),
        })
        .unwrap();
        assert_ne!(doc.state_hash(), before);
        assert_eq!(doc.timeline().features.len(), 1);
        doc.undo().unwrap();
        assert_eq!(doc.state_hash(), before);
        assert!(doc.timeline().features.is_empty());
        doc.redo().unwrap();
        assert_eq!(doc.active_plane().pov(), Pov::new(0.0, 0.0, 100.0));
    }

    #[test]
    fn planes_are_added_activated_moved_and_deleted() {
        use crate::model::FLOOR_PLAN;
        let mut doc = Document::new();
        let before = doc.state_hash();
        let id = doc.fresh_id();
        doc.apply(Operation::AddPlane {
            id,
            name: "Roof".into(),
            origin: DVec3::new(0.0, 0.0, 3000.0),
            pov: Pov::new(0.0, 0.0, 100.0),
            scale: 100.0,
            angles: None,
        })
        .unwrap();
        doc.apply(Operation::SetActivePlane { plane: id }).unwrap();
        assert_eq!(doc.active_plane().name, "Roof");
        doc.apply(Operation::SetPlaneOrigin {
            plane: id,
            origin: DVec3::new(0.0, 0.0, 3200.0),
        })
        .unwrap();
        assert_eq!(doc.active_plane().origin.z, 3200.0);
        doc.apply(Operation::Delete {
            elements: vec![ElementRef::Plane(id)],
        })
        .unwrap();
        assert_eq!(doc.state().active_plane, FLOOR_PLAN);
        assert_eq!(doc.state().planes.len(), 1);
        for _ in 0..4 {
            doc.undo().unwrap();
        }
        assert_eq!(doc.state_hash(), before);
    }

    #[test]
    fn planes_reject_invalid_input() {
        use crate::model::FLOOR_PLAN;
        let mut doc = Document::new();
        let err = |doc: &mut Document, op| doc.apply(op).unwrap_err().message_id();
        assert_eq!(
            err(
                &mut doc,
                Operation::Delete {
                    elements: vec![ElementRef::Plane(FLOOR_PLAN)],
                }
            ),
            "The floor plan cannot be deleted"
        );
        let id = doc.fresh_id();
        assert_eq!(
            err(
                &mut doc,
                Operation::AddPlane {
                    id,
                    name: "Bad".into(),
                    origin: DVec3::new(f64::NAN, 0.0, 0.0),
                    pov: Pov::FLOOR_PLAN,
                    scale: 100.0,
                    angles: None,
                }
            ),
            "The coordinates must be finite numbers"
        );
        assert_eq!(
            err(
                &mut doc,
                Operation::AddPlane {
                    id,
                    name: "Bad".into(),
                    origin: DVec3::ZERO,
                    pov: Pov::new(-100.0, 0.0, 0.0),
                    scale: 100.0,
                    angles: None,
                }
            ),
            "The vector has zero length"
        );
        assert_eq!(
            err(
                &mut doc,
                Operation::SetPlaneOrigin {
                    plane: FLOOR_PLAN,
                    origin: DVec3::splat(f64::INFINITY),
                }
            ),
            "The coordinates must be finite numbers"
        );
        for op in [
            Operation::SetActivePlane { plane: Id(999) },
            Operation::SetPlaneOrigin {
                plane: Id(999),
                origin: DVec3::ZERO,
            },
            Operation::Delete {
                elements: vec![ElementRef::Plane(Id(999))],
            },
        ] {
            assert_eq!(err(&mut doc, op), DocError::NoSuchElement.message_id());
        }
        assert!(doc.timeline().features.is_empty());
    }

    #[test]
    fn dragging_a_plane_origin_is_one_undo_step() {
        use crate::model::FLOOR_PLAN;
        let mut doc = Document::new();
        for i in 0..10 {
            doc.apply_merging(
                Operation::SetPlaneOrigin {
                    plane: FLOOR_PLAN,
                    origin: DVec3::new(f64::from(i), 0.0, 0.0),
                },
                1000 + u64::from(i as u32) * 16,
            )
            .unwrap();
        }
        doc.end_merge();
        assert_eq!(doc.undo_labels(), vec!["Move plane origin"]);
        assert_eq!(doc.active_plane().origin.x, 9.0);
    }

    #[test]
    fn failed_operation_changes_nothing() {
        let mut doc = Document::new();
        let err = doc.apply(Operation::SetPlanePov {
            plane: crate::model::FLOOR_PLAN,
            pov: Pov::new(-100.0, 0.0, 0.0),
        });
        assert_eq!(err.unwrap_err().message_id(), "The vector has zero length");
        assert!(doc.undo().is_err());
        assert!(doc.timeline().features.is_empty());
    }

    #[test]
    fn a_hundred_drag_updates_make_one_undo_step() {
        let mut doc = Document::new();
        let body = add_box(&mut doc);
        let before = doc.state_hash();
        for i in 0..100 {
            doc.apply_merging(
                Operation::Move {
                    elements: vec![ElementRef::Object(body)],
                    delta: DVec3::X,
                    via: Vec::new(),
                },
                1000 + i * 16,
            )
            .unwrap();
        }
        doc.end_merge();
        assert_eq!(doc.undo_labels(), vec!["Add body", "Move"]);
        assert_eq!(doc.timeline().features.len(), 2);
        assert_eq!(
            doc.state().objects[&body].transform.translation,
            DVec3::new(100.0, 0.0, 0.0)
        );
        doc.undo().unwrap();
        assert_eq!(doc.state_hash(), before);
    }

    #[test]
    fn a_pause_starts_a_new_step() {
        let mut doc = Document::new();
        let body = add_box(&mut doc);
        let mv = Operation::Move {
            elements: vec![ElementRef::Object(body)],
            delta: DVec3::X,
            via: Vec::new(),
        };
        doc.apply_merging(mv.clone(), 0).unwrap();
        doc.apply_merging(mv.clone(), 400).unwrap();
        doc.apply_merging(mv, 1000).unwrap();
        assert_eq!(doc.undo_labels().len(), 3);
    }

    #[test]
    fn replay_is_deterministic_and_suppress_and_rollback_work() {
        let mut doc = Document::new();
        let body = add_box(&mut doc);
        doc.apply(Operation::Move {
            elements: vec![ElementRef::Object(body)],
            delta: DVec3::X * 5.0,
            via: Vec::new(),
        })
        .unwrap();
        let hash = doc.state_hash();
        let again = Document::from_parts(doc.base().clone(), doc.timeline().clone());
        assert_eq!(again.state_hash(), hash);

        let mv = doc.timeline().features[1].id;
        doc.suppress(mv, true).unwrap();
        assert_eq!(
            doc.state().objects[&body].transform.translation,
            DVec3::ZERO
        );
        doc.undo().unwrap();
        assert_eq!(doc.state_hash(), hash);

        doc.rollback_to(1).unwrap();
        assert_eq!(
            doc.state().objects[&body].transform.translation,
            DVec3::ZERO
        );
        // A new feature goes in at the marker.
        doc.apply(Operation::Rename {
            element: ElementRef::Object(body),
            name: "Crate".into(),
        })
        .unwrap();
        assert_eq!(doc.timeline().features[1].op.label(), "Rename");
        doc.rollback_to(3).unwrap();
        assert_eq!(doc.state().objects[&body].name, "Crate");
        assert_eq!(
            doc.state().objects[&body].transform.translation,
            DVec3::X * 5.0
        );

        doc.edit_feature(
            mv,
            Operation::Move {
                elements: vec![ElementRef::Object(body)],
                delta: DVec3::Y,
                via: Vec::new(),
            },
        )
        .unwrap();
        assert_eq!(doc.state().objects[&body].transform.translation, DVec3::Y);
    }

    #[test]
    fn failing_features_are_flagged_not_dropped() {
        let mut doc = Document::new();
        let body = add_box(&mut doc);
        doc.apply(Operation::Move {
            elements: vec![ElementRef::Object(body)],
            delta: DVec3::X,
            via: Vec::new(),
        })
        .unwrap();
        let add = doc.timeline().features[0].id;
        doc.suppress(add, true).unwrap();
        assert_eq!(doc.timeline().features.len(), 2);
        assert_eq!(
            doc.timeline().features[1].error.as_deref(),
            Some("The element no longer exists")
        );
    }
}
