// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Operations: every edit of the document is a serialisable operation, recorded as a feature on
//! the timeline (ROADMAP §3.9) and replayed when an earlier feature changes. An operation that
//! creates objects brings their ids, so that replays give the same identities.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use glam::{DAffine3, DVec2, DVec3};
use serde::{Deserialize, Serialize};
use sketch_core::construction::ConstructionError;
use sketch_core::toolframe::{self as tf, Axis, TransformError};
use sketch_core::{Pov, PovError, Unit, check_scale};

use crate::construct::Construction;

use crate::model::{
    Definition, DocumentState, ElementRef, FLOOR_PLAN, Id, Object, ObjectKind, Plane, Section,
    SectionPlane, SelectionSet, Tag, ToolFrame,
};
use crate::polymesh::{EdgeKey, PolyMesh, edge_key};
use crate::selection::SetRecipe;

/// Errors of document operations.
#[derive(Debug, Clone, PartialEq)]
pub enum DocError {
    /// The POV is invalid.
    Pov(PovError),
    /// Nothing to undo or redo.
    NothingToUndo,
    /// An element the operation refers to does not exist (any more).
    NoSuchElement,
    /// The element is locked by a tag.
    Locked,
    /// The operation does not apply to this kind of element.
    WrongKind,
    /// Grouping would put an object inside itself.
    Cycle,
    /// The floor plan is part of every document.
    FloorPlan,
    /// A coordinate is not a finite number.
    NotFinite,
    /// The inputs of a construction plane do not give a plane.
    Construction(ConstructionError),
    /// A transform of the modelling tools cannot be built.
    Transform(TransformError),
    /// Copies (and arrays) are made of whole objects only.
    CopyNeedsObjects,
    /// The element is outside the open group or component (ROADMAP §7 M3.12).
    NotInContext,
    /// Physics tags or MuJoCo settings are invalid.
    Mjcf(crate::mjcf::MjcfError),
    /// A plane's size is not two positive lengths.
    PlaneSize,
    /// A section depth is not a positive length.
    SectionDepth,
    /// A section plane series needs a model to cut.
    NothingToCut,
    /// A section plane series would hold more than `sketch_core::section::MAX_SERIES` planes.
    TooManySectionPlanes,
    /// A transform in the section scope found nothing selected in the slab.
    NothingInSection,
    /// Cut out needs the section: the selection scope *In section* or a section view.
    SectionOff,
}

impl From<crate::mjcf::MjcfError> for DocError {
    fn from(e: crate::mjcf::MjcfError) -> Self {
        Self::Mjcf(e)
    }
}

impl From<PovError> for DocError {
    fn from(e: PovError) -> Self {
        Self::Pov(e)
    }
}

impl DocError {
    /// English message, also used as the translation message id.
    pub fn message_id(&self) -> &'static str {
        match self {
            DocError::Pov(PovError::ZeroLength) => "The vector has zero length",
            DocError::Pov(PovError::Scale) => {
                "The scale of 100 % must be a positive length, e.g. 100 mm"
            }
            DocError::NothingToUndo => "Nothing to undo",
            DocError::NoSuchElement => "The element no longer exists",
            DocError::Locked => "The element is locked by a tag",
            DocError::WrongKind => "This operation does not apply to the element",
            DocError::Cycle => "A group cannot contain itself",
            DocError::FloorPlan => "The floor plan cannot be deleted",
            DocError::NotFinite => "The coordinates must be finite numbers",
            DocError::Construction(e) => e.message_id(),
            DocError::Transform(e) => e.message_id(),
            DocError::CopyNeedsObjects => "Only whole objects can be copied",
            DocError::NotInContext => "Open the group or component that holds the element first",
            DocError::Mjcf(e) => e.message_id(),
            DocError::PlaneSize => {
                "The size of a plane must be two positive lengths, e.g. 2 m; 1 m"
            }
            DocError::SectionDepth => "The section depth must be a positive length, e.g. 4 mm",
            DocError::NothingToCut => "There is no model to cut into section planes",
            DocError::TooManySectionPlanes => {
                "That would be more than 1000 section planes: make the section deeper"
            }
            DocError::NothingInSection => "Nothing selected reaches into the section",
            DocError::SectionOff => "Turn on the section to cut out",
        }
    }
}

/// How an operation changed element identities; the selection follows it (ROADMAP §3.4
/// *Under edits*).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lineage {
    /// An element split into children (all children inherit its selection).
    pub split: Vec<(ElementRef, Vec<ElementRef>)>,
    /// Elements merged into one (selected if any parent was).
    pub merged: Vec<(Vec<ElementRef>, ElementRef)>,
    /// Elements that no longer exist.
    pub removed: Vec<ElementRef>,
}

impl Lineage {
    fn extend(&mut self, other: Lineage) {
        self.split.extend(other.split);
        self.merged.extend(other.merged);
        self.removed.extend(other.removed);
    }
}

/// What a modelling tool does in the tool frame (ROADMAP §3.13): the amounts are in frame
/// coordinates — `[MATH-13.2]` … `[MATH-13.6]`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransformKind {
    /// Move by `(u, w, n)` mm.
    Move {
        /// Displacement in frame coordinates (mm).
        by: DVec3,
    },
    /// Rotate about an axis through the origin.
    Rotate {
        /// The axis.
        axis: Axis,
        /// Angle in degrees (right hand).
        degrees: f64,
    },
    /// Scale about the origin by factors along `U`, `W`, `N`.
    Scale {
        /// The factors.
        factors: DVec3,
    },
    /// Mirror across the `U–W` plane.
    Mirror,
    /// Copies along an axis, `spacing` mm apart.
    LinearArray {
        /// The axis.
        axis: Axis,
        /// Items including the original.
        count: usize,
        /// Distance between neighbours (mm).
        spacing: f64,
    },
    /// Copies about `N` through the origin, spread over `angle` degrees.
    CircularArray {
        /// Items including the original.
        count: usize,
        /// Angle covered (360: a full turn).
        angle: f64,
    },
}

/// The slab a transform in the section scope cuts out first (ROADMAP §3.15 *Transforms in the
/// section*): the bodies it crosses are cut along its two planes, each slice becomes a new
/// object beside its body, and the slices, with the objects that lie wholly in the slab, are
/// what the transform moves.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SlabCut {
    /// Unit normal of the slab (world).
    pub normal: DVec3,
    /// A point of its mid-plane (world, mm).
    pub origin: DVec3,
    /// Signed distances of its two planes from `origin` along `normal` (mm, `lo < hi`).
    pub range: (f64, f64),
    /// Bodies the slab crosses, and the new objects that get their slices.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pieces: Vec<SlabPiece>,
    /// Objects that lie wholly in the slab: they move whole.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub whole: Vec<Id>,
    /// Copy mode: the bodies stay whole and the slices are copies of what lies in the slab.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub keep: bool,
}

/// A body cut by a [`SlabCut`] and the new object its slice becomes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SlabPiece {
    /// The body cut (it keeps what lies outside the slab).
    pub body: Id,
    /// Id of the new object holding the slice.
    pub piece: Id,
    /// Name of the new object.
    pub name: String,
}

/// *Cut out* on the Modify tab (ROADMAP §3.15): what lies in the section slab is taken out of
/// each body as a body of its own. The body becomes a group of the same name, in its place,
/// holding the body and the slice.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CutOut {
    /// Unit normal of the slab (world).
    pub normal: DVec3,
    /// A point of its mid-plane (world, mm).
    pub origin: DVec3,
    /// Signed distances of its two planes from `origin` along `normal` (mm, `lo < hi`).
    pub range: (f64, f64),
    /// The bodies cut.
    pub pieces: Vec<CutOutPiece>,
    /// Copy mode: the bodies stay whole and the slices are copies of what lies in the slab.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub keep: bool,
}

/// One body cut by a [`CutOut`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CutOutPiece {
    /// The body cut.
    pub body: Id,
    /// Its faces to cut, open; empty: the whole body, with both parts closed.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub faces: BTreeSet<u32>,
    /// Id of the new group that takes the body's place.
    pub group: Id,
    /// Id of the new body holding the slice.
    pub piece: Id,
    /// Name of the slice.
    pub name: String,
}

impl CutOut {
    /// The slices.
    pub fn results(&self) -> Vec<ElementRef> {
        self.pieces
            .iter()
            .map(|p| ElementRef::Object(p.piece))
            .collect()
    }

    fn apply(&self, st: &mut DocumentState, lineage: &mut Lineage) -> Result<(), DocError> {
        let (lo, hi) = self.range;
        if !(self.normal.is_finite()
            && self.origin.is_finite()
            && lo.is_finite()
            && hi.is_finite()
            && lo < hi
            && (self.normal.length() - 1.0).abs() < 1e-6)
        {
            return Err(DocError::WrongKind);
        }
        let mut cut = 0;
        for p in &self.pieces {
            check_editable(st, &ElementRef::Object(p.body))?;
            if p.group == p.piece
                || [p.group, p.piece]
                    .iter()
                    .any(|id| st.objects.contains_key(id) || st.definitions.contains_key(id))
            {
                return Err(DocError::WrongKind);
            }
            let mesh = st.mesh(p.body).ok_or(DocError::WrongKind)?;
            let known: BTreeSet<u32> = mesh.faces.iter().map(|f| f.id).collect();
            if !p.faces.is_subset(&known) {
                return Err(DocError::NoSuchElement);
            }
            // In the body's own coordinates the slab is `lo ≤ m·p + c ≤ hi`.
            let world = st.world_transform(p.body);
            let m = world.matrix3.transpose() * self.normal;
            let c = self.normal.dot(world.translation - self.origin);
            let (rest, slice) = if p.faces.is_empty() {
                crate::cut::cut_slab(mesh, m, lo - c, hi - c)
            } else {
                crate::cut::cut_faces(mesh, &p.faces, m, lo - c, hi - c)
            };
            if slice.faces.is_empty() || (rest.faces.is_empty() && !self.keep) {
                // Nothing in the slab, or nothing outside it to cut away from.
                continue;
            }
            cut += 1;
            let body = st.objects[&p.body].clone();
            if !self.keep {
                let left: BTreeSet<u32> = rest.faces.iter().map(|f| f.id).collect();
                lineage
                    .removed
                    .extend(p.faces.iter().filter(|f| !left.contains(f)).map(|f| {
                        ElementRef::Face {
                            body: p.body,
                            f: *f,
                        }
                    }));
                *st.mesh_mut(p.body).expect("a body") = rest;
            }
            st.reserve(p.group);
            st.reserve(p.piece);
            st.objects.insert(
                p.group,
                Object {
                    name: body.name.clone(),
                    kind: ObjectKind::Group,
                    parent: body.parent,
                    transform: body.transform,
                    tags: body.tags.clone(),
                    mjcf: None,
                },
            );
            st.objects.insert(
                p.piece,
                Object {
                    name: p.name.clone(),
                    kind: ObjectKind::Body(Arc::new(slice)),
                    parent: Some(p.group),
                    transform: DAffine3::IDENTITY,
                    tags: body.tags,
                    mjcf: None,
                },
            );
            let o = st.objects.get_mut(&p.body).expect("checked");
            o.parent = Some(p.group);
            o.transform = DAffine3::IDENTITY;
        }
        if cut == 0 {
            return Err(DocError::NothingInSection);
        }
        Ok(())
    }
}

impl SlabCut {
    /// What the transform moves: the slices and the objects wholly in the slab.
    pub fn results(&self) -> Vec<ElementRef> {
        self.pieces
            .iter()
            .map(|p| ElementRef::Object(p.piece))
            .chain(self.whole.iter().map(|id| ElementRef::Object(*id)))
            .collect()
    }

    /// Cuts the slab out of the bodies and returns, for each body, what now stands for it
    /// (its slice, or the body itself when it lies wholly in the slab).
    fn apply(&self, st: &mut DocumentState) -> Result<BTreeMap<Id, Id>, DocError> {
        let (lo, hi) = self.range;
        if !(self.normal.is_finite()
            && self.origin.is_finite()
            && lo.is_finite()
            && hi.is_finite()
            && lo < hi
            && (self.normal.length() - 1.0).abs() < 1e-6)
        {
            return Err(DocError::WrongKind);
        }
        let mut stands = BTreeMap::new();
        for p in &self.pieces {
            check_editable(st, &ElementRef::Object(p.body))?;
            if st.objects.contains_key(&p.piece) || stands.contains_key(&p.body) {
                return Err(DocError::WrongKind);
            }
            let mesh = st.mesh(p.body).ok_or(DocError::WrongKind)?;
            // In the body's own coordinates the slab is `lo ≤ m·p + c ≤ hi`.
            let world = st.world_transform(p.body);
            let m = world.matrix3.transpose() * self.normal;
            let c = self.normal.dot(world.translation - self.origin);
            let (outside, slice) = crate::cut::cut_slab(mesh, m, lo - c, hi - c);
            if slice.faces.is_empty() {
                // After an earlier edit the slab may miss the body: nothing to cut.
                continue;
            }
            if outside.faces.is_empty() && !self.keep {
                stands.insert(p.body, p.body);
                continue;
            }
            let body = st.objects[&p.body].clone();
            if !self.keep {
                *st.mesh_mut(p.body).expect("a body") = outside;
            }
            st.reserve(p.piece);
            st.objects.insert(
                p.piece,
                Object {
                    name: p.name.clone(),
                    kind: ObjectKind::Body(Arc::new(slice)),
                    parent: body.parent,
                    transform: body.transform,
                    tags: body.tags,
                    mjcf: None,
                },
            );
            stands.insert(p.body, p.piece);
        }
        for id in &self.whole {
            check_editable(st, &ElementRef::Object(*id))?;
            stands.insert(*id, *id);
        }
        Ok(stands)
    }
}

impl TransformKind {
    /// What a drag on the transform gizmo does with the tool `tool` (ROADMAP §3.13): rings
    /// rotate about their axis by the ring angle (`[MATH-3.3]`); arrows move along their axis by
    /// the drag distance (`[MATH-3.2]`), or with the Scale tool scale along it so that the
    /// arrow's tip follows the pointer (`[MATH-3.4]`). `frame` is the gizmo's frame, `size` its
    /// arrows' length. `None` while the rays give no answer, and for tools without a gizmo.
    pub fn from_gizmo(
        tool: &str,
        frame: &sketch_core::Frame,
        size: f64,
        handle: sketch_core::construction::GizmoHandle,
        press: sketch_core::construction::Ray,
        now: sketch_core::construction::Ray,
    ) -> Option<Self> {
        use sketch_core::construction as c;
        if !matches!(tool, "move" | "rotate" | "scale") {
            return None;
        }
        let value = if handle.is_ring() {
            c::ring_angle(frame.origin, handle.axis(frame), press, now)?
        } else {
            let d = c::arrow_distance(frame, handle, press, now)?;
            if tool == "scale" {
                c::arrow_scale_factor(size, d)?
            } else {
                d
            }
        };
        Self::from_gizmo_value(tool, handle, value)
    }

    /// The transform a value typed on a gizmo handle makes: degrees about a ring's axis, a
    /// length along an arrow, or with the Scale tool a factor along it.
    pub fn from_gizmo_value(
        tool: &str,
        handle: sketch_core::construction::GizmoHandle,
        value: f64,
    ) -> Option<Self> {
        use sketch_core::construction::GizmoHandle as H;
        if !value.is_finite() || !matches!(tool, "move" | "rotate" | "scale") {
            return None;
        }
        let axis = match handle {
            H::U | H::TiltU => Axis::U,
            H::W | H::TiltW => Axis::W,
            H::N | H::TurnN => Axis::N,
        };
        let along = match axis {
            Axis::U => DVec3::X,
            Axis::W => DVec3::Y,
            Axis::N => DVec3::Z,
        };
        Some(if handle.is_ring() {
            TransformKind::Rotate {
                axis,
                degrees: value,
            }
        } else if tool == "scale" {
            if value <= 0.0 {
                return None;
            }
            TransformKind::Scale {
                factors: DVec3::ONE + along * (value - 1.0),
            }
        } else {
            TransformKind::Move { by: along * value }
        })
    }

    /// Parses what is typed in the Measurements box for a transform tool (`move`, `rotate`,
    /// `scale`, `mirror`, `array`) in `frame`; lengths without a unit are in `unit`, percent is
    /// of the frame's scale. On failure, the English message id of the expected form.
    ///
    /// * move: `u; w; n` (`0; 0; 50 mm`, `50 %; 0; 0`), one length along `N`, or `V` for the
    ///   frame's POV vector `[MATH-1.3]`;
    /// * rotate: an angle about `N`, or about an axis: `u 45`, `w -90°` (`angles` is the unit of
    ///   a bare number);
    /// * scale: one factor, or three for `U; W; N`;
    /// * array: `count; spacing` along `U` (or `w 5; 20 mm`), `count; angle°` about `N`.
    pub fn parse(
        tool: &str,
        text: &str,
        unit: Unit,
        angles: sketch_core::AngleUnit,
        frame: &ToolFrame,
    ) -> Result<Self, &'static str> {
        let length =
            |t: &str| sketch_core::units::parse_length_or_percent(t, unit, frame.scale).ok();
        let parts: Vec<&str> = text.split(';').map(str::trim).collect();
        match tool {
            "move" => {
                const MSG: &str = "Enter a move as u; w; n, e.g. 0; 0; 50 mm";
                let t = text.trim();
                if t.eq_ignore_ascii_case("v") || t.eq_ignore_ascii_case("pov") {
                    let f = frame.frame().ok_or(MSG)?;
                    let v = frame.pov.vector(frame.scale).map_err(|_| MSG)?;
                    return Ok(TransformKind::Move {
                        by: f.matrix().transpose() * v,
                    });
                }
                match parts.as_slice() {
                    [n] => length(n).map(|n| DVec3::Z * n),
                    [u, w, n] => length(u)
                        .zip(length(w))
                        .zip(length(n))
                        .map(|((u, w), n)| DVec3::new(u, w, n)),
                    _ => None,
                }
                .map(|by| TransformKind::Move { by })
                .ok_or(MSG)
            }
            "rotate" => {
                let (axis, rest) = tf::split_axis(text);
                sketch_core::units::parse_angle_in(rest, angles)
                    .map(|degrees| TransformKind::Rotate {
                        axis: axis.unwrap_or(Axis::N),
                        degrees,
                    })
                    .ok_or(
                        "Enter an angle, e.g. 90° or 1.57 rad, or an axis and an angle, e.g. u 45",
                    )
            }
            "scale" => match parts
                .iter()
                .map(|p| tf::parse_number(p))
                .collect::<Option<Vec<_>>>()
                .as_deref()
            {
                Some([k]) => Some(DVec3::splat(*k)),
                Some([u, w, n]) => Some(DVec3::new(*u, *w, *n)),
                _ => None,
            }
            .map(|factors| TransformKind::Scale { factors })
            .ok_or("Enter a scale factor, e.g. 2, or three factors u; w; n, e.g. 2; 1; 1"),
            "mirror" => Ok(TransformKind::Mirror),
            "array" => {
                const MSG: &str = "Enter an array as count; spacing, e.g. 5; 20 mm, or count; angle, e.g. 6; 360°";
                let (axis, rest) = tf::split_axis(text);
                let parts: Vec<&str> = rest.split(';').map(str::trim).collect();
                let [count, amount] = parts.as_slice() else {
                    return Err(MSG);
                };
                let count = count.parse::<usize>().map_err(|_| MSG)?;
                if amount.ends_with('°') || amount.ends_with("deg") || amount.ends_with("rad") {
                    let angle = sketch_core::units::parse_angle_in(amount, angles).ok_or(MSG)?;
                    return Ok(TransformKind::CircularArray { count, angle });
                }
                let spacing = length(amount).ok_or(MSG)?;
                Ok(TransformKind::LinearArray {
                    axis: axis.unwrap_or(Axis::U),
                    count,
                    spacing,
                })
            }
            _ => Err("Choose a tool"),
        }
    }

    /// English label (message id) of the tool.
    pub fn label(&self) -> &'static str {
        match self {
            TransformKind::Move { .. } => "Move",
            TransformKind::Rotate { .. } => "Rotate",
            TransformKind::Scale { .. } => "Scale",
            TransformKind::Mirror => "Mirror",
            TransformKind::LinearArray { .. } => "Linear array",
            TransformKind::CircularArray { .. } => "Circular array",
        }
    }

    /// An array makes copies whatever the copy option says.
    pub fn is_array(&self) -> bool {
        matches!(
            self,
            TransformKind::LinearArray { .. } | TransformKind::CircularArray { .. }
        )
    }

    /// The world transforms in `frame`: one for a single transform, one per copy for arrays.
    pub fn transforms(&self, frame: &sketch_core::Frame) -> Result<Vec<DAffine3>, TransformError> {
        Ok(match *self {
            TransformKind::Move { by } => vec![tf::frame_move(frame, by)?],
            TransformKind::Rotate { axis, degrees } => {
                vec![tf::frame_rotate(frame, axis, degrees)?]
            }
            TransformKind::Scale { factors } => vec![tf::frame_scale(frame, factors)?],
            TransformKind::Mirror => vec![tf::frame_mirror(frame)],
            TransformKind::LinearArray {
                axis,
                count,
                spacing,
            } => {
                if !spacing.is_finite() {
                    return Err(TransformError::NotFinite);
                }
                tf::linear_array(frame, axis, count, spacing)?
            }
            TransformKind::CircularArray { count, angle } => {
                if !angle.is_finite() {
                    return Err(TransformError::NotFinite);
                }
                tf::circular_array(frame, count, angle)?
            }
        })
    }

    /// How many copies of each element the transform makes.
    pub fn copies(&self, copy: bool) -> usize {
        match *self {
            TransformKind::LinearArray { count, .. }
            | TransformKind::CircularArray { count, .. } => count.saturating_sub(1),
            _ => usize::from(copy),
        }
    }
}

/// The number of objects in the subtree of `id` (itself and, for groups, every descendant).
pub fn subtree_size(st: &DocumentState, id: Id) -> usize {
    1 + st
        .children(Some(id))
        .into_iter()
        .map(|c| subtree_size(st, c))
        .sum::<usize>()
}

/// A body of a library part, as stored by [`Operation::InsertComponent`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LibraryBody {
    /// Id of the body.
    pub id: Id,
    /// Display name.
    pub name: String,
    /// The mesh.
    #[serde(with = "crate::file::mesh_ref")]
    pub mesh: Arc<PolyMesh>,
    /// Placement in the definition.
    pub transform: DAffine3,
}

/// Data of a feature this version no longer has: whatever an older file holds there is read
/// and ignored, and nothing is written for it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Dropped;

impl Serialize for Dropped {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_unit()
    }
}

impl<'de> Deserialize<'de> for Dropped {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        serde::de::IgnoredAny::deserialize(d).map(|_| Dropped)
    }
}

/// One edit of the document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Operation {
    /// Adds a mesh body.
    AddBody {
        /// Id of the new body.
        id: Id,
        /// Display name.
        name: String,
        /// The mesh.
        #[serde(with = "crate::file::mesh_ref")]
        mesh: Arc<PolyMesh>,
        /// Parent group or definition.
        parent: Option<Id>,
    },
    /// Deletes objects or mesh faces (vertices and edges delete the faces using them).
    Delete {
        /// What to delete.
        elements: Vec<ElementRef>,
    },
    /// Moves objects or mesh elements by a vector in world coordinates.
    Move {
        /// What to move.
        elements: Vec<ElementRef>,
        /// Translation (mm).
        delta: DVec3,
        /// Open instances the edit is made through (an editing path, outermost first; ROADMAP
        /// §7 M3.12): elements inside a component definition are placed by them.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        via: Vec<Id>,
    },
    /// Inserts a vertex into an edge at parameter `t` from `a`.
    SplitEdge {
        /// Owning body.
        body: Id,
        /// First vertex id.
        a: u32,
        /// Second vertex id.
        b: u32,
        /// Position along the edge, 0…1.
        t: f64,
    },
    /// Merges vertex `remove` into `keep`.
    MergeVertices {
        /// Owning body.
        body: Id,
        /// The vertex that stays.
        keep: u32,
        /// The vertex that goes.
        remove: u32,
    },
    /// Groups objects that share a parent.
    Group {
        /// Id of the new group.
        id: Id,
        /// Display name.
        name: String,
        /// Members.
        members: Vec<Id>,
    },
    /// Dissolves a group; its children move to its parent.
    Ungroup {
        /// The group.
        group: Id,
    },
    /// Turns objects into a component definition and puts one instance in their place.
    MakeComponent {
        /// Id of the new definition.
        definition: Id,
        /// Id of the instance that replaces the members.
        instance: Id,
        /// Display name.
        name: String,
        /// Members.
        members: Vec<Id>,
    },
    /// Places another instance of a definition.
    PlaceInstance {
        /// Id of the new instance.
        id: Id,
        /// The definition.
        definition: Id,
        /// Placement.
        transform: DAffine3,
    },
    /// Inserts a part of the component library (ROADMAP §7 M2): a new definition holding the
    /// part's bodies and one instance of it.
    InsertComponent {
        /// Id of the new definition.
        definition: Id,
        /// Id of the instance.
        instance: Id,
        /// Display name of the definition and the instance.
        name: String,
        /// The library item's id.
        library: String,
        /// The bodies, placed in the definition.
        bodies: Vec<LibraryBody>,
        /// Placement of the instance.
        transform: DAffine3,
    },
    /// Gives an instance its own copy of the definition.
    MakeUnique {
        /// The instance.
        instance: Id,
        /// Id of the new definition.
        definition: Id,
        /// Ids for the copies of the definition's children, in id order (more are made up
        /// if the definition gained children since).
        copies: Vec<Id>,
    },
    /// Renames an object, tag or set.
    Rename {
        /// What to rename.
        element: ElementRef,
        /// New name.
        name: String,
    },
    /// Creates a tag.
    CreateTag {
        /// Id of the new tag.
        id: Id,
        /// Display name.
        name: String,
    },
    /// Replaces the tags of objects.
    SetTags {
        /// Objects.
        objects: Vec<Id>,
        /// Their tags.
        tags: Vec<Id>,
    },
    /// Shows or hides a tag.
    SetTagVisible {
        /// The tag.
        tag: Id,
        /// Shown.
        visible: bool,
    },
    /// Locks or unlocks a tag.
    SetTagLocked {
        /// The tag.
        tag: Id,
        /// Locked.
        locked: bool,
    },
    /// Changes the POV of a plane.
    SetPlanePov {
        /// The plane.
        plane: Id,
        /// New percent-offset vector: the plane gets the angles of its frame `[MATH-2.2]`.
        pov: Pov,
    },
    /// Turns a plane about its origin: its angles about the world axes `[MATH-2.9]`.
    SetPlaneAngles {
        /// The plane.
        plane: Id,
        /// Angles about the world X, Y and Z axes (degrees).
        angles: DVec3,
    },
    /// Adds a named sketch plane.
    AddPlane {
        /// Id of the new plane.
        id: Id,
        /// Display name.
        name: String,
        /// Origin in world coordinates (mm).
        origin: DVec3,
        /// Percent-offset vector, used when `angles` is not given (older files and scripts).
        pov: Pov,
        /// Scale of 100 % (mm).
        scale: f64,
        /// Angles about the world axes (degrees) `[MATH-2.9]`; they win over `pov`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        angles: Option<DVec3>,
    },
    /// Adds a construction plane built from other elements; it follows them (ROADMAP §7 M3.4).
    AddConstructionPlane {
        /// Id of the new plane.
        id: Id,
        /// Display name.
        name: String,
        /// How the plane is built.
        construction: Construction,
        /// Scale of 100 % (mm).
        scale: f64,
    },
    /// Changes how a construction plane is built (e.g. its angle or distance).
    SetConstruction {
        /// The plane.
        plane: Id,
        /// The new construction.
        construction: Construction,
    },
    /// Sets the scale of 100 % of a plane.
    SetPlaneScale {
        /// The plane.
        plane: Id,
        /// New scale (mm).
        scale: f64,
    },
    /// Sets the drawn size of a plane: width along `U` and height along `W` (mm), or `None`
    /// to size it to the model.
    SetPlaneSize {
        /// The plane.
        plane: Id,
        /// New size (mm).
        size: Option<DVec2>,
    },
    /// Sets the document's default scale of 100 % (for new planes and tool frames).
    SetDefaultScale {
        /// New scale (mm).
        scale: f64,
    },
    /// Moves the origin of a plane.
    SetPlaneOrigin {
        /// The plane.
        plane: Id,
        /// New origin in world coordinates (mm).
        origin: DVec3,
    },
    /// Makes a plane the active sketch plane.
    SetActivePlane {
        /// The plane.
        plane: Id,
    },
    /// Changes the document's units.
    SetUnits {
        /// New unit.
        unit: Unit,
    },
    /// Creates a selection set.
    CreateSet {
        /// Id of the new set.
        id: Id,
        /// Display name.
        name: String,
        /// Static identities or a live recipe.
        recipe: SetRecipe,
    },
    /// Deletes a selection set.
    DeleteSet {
        /// The set.
        set: Id,
    },
    /// Changes the section display.
    SetSection {
        /// The new settings.
        section: Section,
    },
    /// Adds a section plane (ROADMAP §7 M3.8); it becomes the active one.
    AddSectionPlane {
        /// Id of the new section plane.
        id: Id,
        /// Display name.
        name: String,
        /// A point of the plane (mm).
        origin: DVec3,
        /// Orientation.
        pov: Pov,
        /// Scale of 100 % (mm).
        scale: f64,
        /// The full turn of the plane it is made on (degrees, `[MATH-2.9]`); `None`, as in
        /// files of format version 3: the turn of `pov`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        angles: Option<DVec3>,
        /// Width and height of the plane it is made on (mm).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        size: Option<DVec2>,
        /// Depth of the section slab (mm); `None`: the section's depth when it is added.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        depth: Option<f64>,
    },
    /// Adds a series of section planes in one step (ROADMAP §3.15 *Section plane series*):
    /// none of them becomes the active one.
    AddSectionPlanes {
        /// The new section planes by id, as they are stored.
        planes: Vec<(Id, SectionPlane)>,
    },
    /// Moves or turns a section plane.
    EditSectionPlane {
        /// The section plane.
        plane: Id,
        /// New point of the plane (mm).
        origin: DVec3,
        /// New orientation.
        pov: Pov,
    },
    /// Makes a section plane the one that cuts the view (`None`: none cuts).
    SetActiveSectionPlane {
        /// The section plane, or `None`.
        plane: Option<Id>,
    },
    /// Removes a section plane.
    RemoveSectionPlane {
        /// The section plane.
        plane: Id,
    },
    /// Changed the soft-selection falloff, which version 0.3.4 removed: read from older files
    /// only, dropped from the timeline when the file is read, and a no-op if applied.
    #[doc(hidden)]
    SetSoftSelection {
        /// The settings, ignored.
        soft: Dropped,
    },
    /// Turned the soft selection off; like [`Operation::SetSoftSelection`], read and dropped.
    #[doc(hidden)]
    ClearSoftSelection,
    /// Sets an object's physics tags for MuJoCo; `None` (or empty tags) removes them.
    SetMjcf {
        /// The body, group or instance.
        object: Id,
        /// The new tags.
        mjcf: Option<crate::mjcf::Mjcf>,
    },
    /// Sets the model-wide MuJoCo settings and actuators; `None` returns to the defaults.
    SetMjcfModel {
        /// The new settings.
        model: Option<crate::mjcf::MjcfModel>,
    },
    /// Sets the tool frame (ROADMAP §3.13); `None` returns it to the active plane.
    SetToolFrame {
        /// The new frame.
        frame: Option<ToolFrame>,
    },
    /// Moves, rotates, scales, mirrors or arrays elements in a tool frame (ROADMAP §3.13).
    Transform {
        /// Objects or mesh elements (copies need objects).
        elements: Vec<ElementRef>,
        /// The tool frame the amounts are given in.
        frame: ToolFrame,
        /// What to do.
        kind: TransformKind,
        /// Transform copies and keep the originals (always for arrays).
        copy: bool,
        /// Ids of the new objects, used in order: for each copy, for each element, its subtree
        /// in depth-first order.
        ids: Vec<Id>,
        /// Open instances the edit is made through (see [`Operation::Move`]).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        via: Vec<Id>,
        /// In the section scope: the slab cut out first, whose slices are moved instead of
        /// `elements` (ROADMAP §3.15).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cut: Option<SlabCut>,
    },
    /// Takes what lies in the section out of bodies as child bodies (ROADMAP §3.15 *Cut out*).
    CutOut {
        /// The cut.
        cut: CutOut,
    },
}

impl Operation {
    /// Short English label (message id) shown in the undo menu and on the timeline.
    pub fn label(&self) -> &'static str {
        match self {
            Operation::AddBody { .. } => "Add body",
            Operation::Delete { .. } => "Delete",
            Operation::Move { .. } => "Move",
            Operation::SplitEdge { .. } => "Split edge",
            Operation::MergeVertices { .. } => "Merge vertices",
            Operation::Group { .. } => "Group",
            Operation::Ungroup { .. } => "Ungroup",
            Operation::MakeComponent { .. } => "Make component",
            Operation::PlaceInstance { .. } => "Place instance",
            Operation::InsertComponent { .. } => "Insert component",
            Operation::MakeUnique { .. } => "Make unique",
            Operation::Rename { .. } => "Rename",
            Operation::CreateTag { .. } => "Create tag",
            Operation::SetTags { .. } => "Assign tags",
            Operation::SetTagVisible { .. } => "Show or hide tag",
            Operation::SetTagLocked { .. } => "Lock or unlock tag",
            Operation::SetPlanePov { .. } => "Change plane vector",
            Operation::SetPlaneAngles { .. } => "Turn plane",
            Operation::AddPlane { .. } => "Add plane",
            Operation::AddConstructionPlane { .. } => "Add construction plane",
            Operation::SetConstruction { .. } => "Edit construction plane",
            Operation::SetPlaneScale { .. } => "Change plane scale",
            Operation::SetPlaneSize { .. } => "Change plane size",
            Operation::SetDefaultScale { .. } => "Change default scale",
            Operation::SetPlaneOrigin { .. } => "Move plane origin",
            Operation::SetActivePlane { .. } => "Activate plane",
            Operation::SetUnits { .. } => "Change units",
            Operation::CreateSet { .. } => "Create selection set",
            Operation::DeleteSet { .. } => "Delete selection set",
            Operation::SetSection { .. } => "Change section",
            Operation::SetSoftSelection { .. } => "Change soft selection",
            Operation::ClearSoftSelection => "Turn off soft selection",
            Operation::SetToolFrame { .. } => "Change tool frame",
            Operation::SetMjcf { .. } => "Change physics",
            Operation::SetMjcfModel { .. } => "Change simulation settings",
            Operation::Transform { kind, .. } => kind.label(),
            Operation::CutOut { .. } => "Cut out",
            Operation::AddSectionPlane { .. } => "Add section plane",
            Operation::AddSectionPlanes { .. } => "Add section planes",
            Operation::EditSectionPlane { .. } => "Move section plane",
            Operation::SetActiveSectionPlane { .. } => "Switch section plane",
            Operation::RemoveSectionPlane { .. } => "Remove section plane",
        }
    }

    /// Script name of the operation (`"move"`, `"split_edge"`, …).
    pub fn name(&self) -> String {
        variant_name(serde_json::to_value(self).ok())
    }

    /// Continuous edits merge into one step (ROADMAP §5.2): `self` follows `previous`.
    pub fn merge_after(&self, previous: &Operation) -> Option<Operation> {
        match (previous, self) {
            (
                Operation::Move {
                    elements: e0,
                    delta: d0,
                    via: v0,
                },
                Operation::Move {
                    elements: e1,
                    delta: d1,
                    via: v1,
                },
            ) if e0 == e1 && v0 == v1 => Some(Operation::Move {
                elements: e0.clone(),
                delta: *d0 + *d1,
                via: v0.clone(),
            }),
            (
                Operation::SetPlanePov { plane: p0, .. },
                Operation::SetPlanePov { plane: p1, .. },
            ) if p0 == p1 => Some(self.clone()),
            (
                Operation::SetPlaneOrigin { plane: p0, .. },
                Operation::SetPlaneOrigin { plane: p1, .. },
            ) if p0 == p1 => Some(self.clone()),
            (
                Operation::SetPlaneAngles { plane: p0, .. },
                Operation::SetPlaneAngles { plane: p1, .. },
            ) if p0 == p1 => Some(self.clone()),
            (
                Operation::SetPlaneScale { plane: p0, .. },
                Operation::SetPlaneScale { plane: p1, .. },
            ) if p0 == p1 => Some(self.clone()),
            (
                Operation::SetPlaneSize { plane: p0, .. },
                Operation::SetPlaneSize { plane: p1, .. },
            ) if p0 == p1 => Some(self.clone()),
            (Operation::SetDefaultScale { .. }, Operation::SetDefaultScale { .. }) => {
                Some(self.clone())
            }
            (Operation::SetSection { .. }, Operation::SetSection { .. }) => Some(self.clone()),
            (Operation::SetToolFrame { .. }, Operation::SetToolFrame { .. }) => Some(self.clone()),
            (Operation::SetMjcf { object: o0, .. }, Operation::SetMjcf { object: o1, .. })
                if o0 == o1 =>
            {
                Some(self.clone())
            }
            (Operation::SetMjcfModel { .. }, Operation::SetMjcfModel { .. }) => Some(self.clone()),
            (
                Operation::Transform {
                    elements: e0,
                    frame: f0,
                    kind: k0,
                    copy: false,
                    ids: i0,
                    via: v0,
                    cut: c0,
                },
                Operation::Transform {
                    elements: e1,
                    frame: f1,
                    kind: k1,
                    copy: false,
                    ids: i1,
                    via: v1,
                    cut: None,
                },
            ) if f0 == f1 && v0 == v1 && i0.is_empty() && i1.is_empty() => {
                // A drag goes on with what the previous step moved: after a cut, its slices.
                let moved = match c0 {
                    Some(c) => c.results(),
                    None => e0.clone(),
                };
                let same = |a: &[ElementRef], b: &[ElementRef]| {
                    a.iter().collect::<BTreeSet<_>>() == b.iter().collect::<BTreeSet<_>>()
                };
                if !same(&moved, e1) {
                    return None;
                }
                let kind = match (k0, k1) {
                    (TransformKind::Move { by: a }, TransformKind::Move { by: b }) => {
                        TransformKind::Move { by: *a + *b }
                    }
                    (
                        TransformKind::Rotate {
                            axis: a,
                            degrees: d0,
                        },
                        TransformKind::Rotate {
                            axis: b,
                            degrees: d1,
                        },
                    ) if a == b => TransformKind::Rotate {
                        axis: *a,
                        degrees: d0 + d1,
                    },
                    (TransformKind::Scale { factors: a }, TransformKind::Scale { factors: b }) => {
                        TransformKind::Scale { factors: *a * *b }
                    }
                    _ => return None,
                };
                Some(Operation::Transform {
                    elements: e0.clone(),
                    frame: *f0,
                    kind,
                    copy: false,
                    ids: Vec::new(),
                    via: v0.clone(),
                    cut: c0.clone(),
                })
            }
            (
                Operation::EditSectionPlane { plane: a, .. },
                Operation::EditSectionPlane { plane: b, .. },
            ) if a == b => Some(self.clone()),
            (Operation::Rename { element: a, .. }, Operation::Rename { element: b, .. })
                if a == b =>
            {
                Some(self.clone())
            }
            _ => None,
        }
    }

    /// Applies the operation; on error the state is unchanged.
    pub fn apply(&self, state: &mut DocumentState) -> Result<Lineage, DocError> {
        let mut scratch = state.clone();
        let lineage = self.apply_in_place(&mut scratch)?;
        *state = scratch;
        Ok(lineage)
    }

    fn apply_in_place(&self, st: &mut DocumentState) -> Result<Lineage, DocError> {
        let mut lineage = Lineage::default();
        match self {
            Operation::AddBody {
                id,
                name,
                mesh,
                parent,
            } => {
                check_parent(st, *parent)?;
                st.reserve(*id);
                st.objects.insert(
                    *id,
                    Object {
                        name: name.clone(),
                        kind: ObjectKind::Body(mesh.clone()),
                        parent: *parent,
                        transform: DAffine3::IDENTITY,
                        tags: BTreeSet::new(),
                        mjcf: None,
                    },
                );
            }
            Operation::Delete { elements } => {
                let mut faces: BTreeMap<Id, BTreeSet<u32>> = BTreeMap::new();
                // Objects there before: an element of one deleted earlier in this list (a
                // group and its members, an object and its faces) goes with it.
                let existed: BTreeSet<Id> = st.objects.keys().copied().collect();
                // Planes and objects first, then mesh elements of the bodies that are left.
                for e in elements {
                    match *e {
                        ElementRef::Plane(id) => {
                            if id == FLOOR_PLAN {
                                return Err(DocError::FloorPlan);
                            }
                            st.planes.remove(&id).ok_or(DocError::NoSuchElement)?;
                            if st.active_plane == id {
                                st.active_plane = FLOOR_PLAN;
                            }
                            lineage.removed.push(*e);
                        }
                        ElementRef::Object(id) => {
                            if existed.contains(&id) && !st.objects.contains_key(&id) {
                                continue;
                            }
                            check_editable(st, e)?;
                            lineage.extend(delete_object(st, id));
                        }
                        _ => {}
                    }
                }
                // Vertices and edges per body, matched against the faces in one pass: a face
                // goes when it has a selected corner or both ends of a selected edge.
                let mut corners: BTreeMap<Id, BTreeSet<u32>> = BTreeMap::new();
                let mut sides: BTreeMap<Id, BTreeSet<EdgeKey>> = BTreeMap::new();
                {
                    let mut index = st.existence();
                    for e in elements {
                        let Some(body) = e.body() else {
                            if !matches!(e, ElementRef::Plane(_) | ElementRef::Object(_)) {
                                return Err(DocError::WrongKind);
                            }
                            continue;
                        };
                        if existed.contains(&body) && !st.objects.contains_key(&body) {
                            continue;
                        }
                        check_editable_in(st, &mut index, e)?;
                        match *e {
                            ElementRef::Face { body, f } => {
                                faces.entry(body).or_default().insert(f);
                            }
                            ElementRef::Edge { body, a, b } => {
                                sides.entry(body).or_default().insert((a, b));
                            }
                            ElementRef::Vertex { body, v } => {
                                corners.entry(body).or_default().insert(v);
                            }
                            _ => return Err(DocError::WrongKind),
                        }
                    }
                }
                for body in corners
                    .keys()
                    .chain(sides.keys())
                    .copied()
                    .collect::<BTreeSet<_>>()
                {
                    let m = st.mesh(body).ok_or(DocError::NoSuchElement)?;
                    let (no_corners, no_sides) = (BTreeSet::new(), BTreeSet::new());
                    let vs = corners.get(&body).unwrap_or(&no_corners);
                    let es = sides.get(&body).unwrap_or(&no_sides);
                    let hit = m.faces.iter().filter(|f| {
                        let n = f.verts.len();
                        f.verts.iter().any(|v| vs.contains(v))
                            || (0..n)
                                .any(|k| es.contains(&edge_key(f.verts[k], f.verts[(k + 1) % n])))
                    });
                    let ids: Vec<u32> = hit.map(|f| f.id).collect();
                    faces.entry(body).or_default().extend(ids);
                }
                for (body, ids) in faces {
                    let Some(mesh) = st.mesh_mut(body) else {
                        continue;
                    };
                    let before = mesh.edges();
                    let removed_vertices = mesh.delete_faces(&ids);
                    let after = mesh.edges();
                    lineage
                        .removed
                        .extend(ids.iter().map(|f| ElementRef::Face { body, f: *f }));
                    lineage.removed.extend(
                        removed_vertices
                            .iter()
                            .map(|v| ElementRef::Vertex { body, v: *v }),
                    );
                    lineage.removed.extend(
                        before.difference(&after).map(|(a, b)| ElementRef::Edge {
                            body,
                            a: *a,
                            b: *b,
                        }),
                    );
                }
            }
            Operation::Move {
                elements,
                delta,
                via,
            } => {
                let mut verts: BTreeMap<Id, BTreeSet<u32>> = BTreeMap::new();
                let mut faces: BTreeMap<Id, BTreeSet<u32>> = BTreeMap::new();
                let mut objects = Vec::new();
                {
                    let mut index = st.existence();
                    for e in elements {
                        check_editable_in(st, &mut index, e)?;
                        match *e {
                            ElementRef::Object(id) => objects.push(id),
                            ElementRef::Vertex { body, v } => {
                                verts.entry(body).or_default().insert(v);
                            }
                            ElementRef::Edge { body, a, b } => {
                                verts.entry(body).or_default().extend([a, b]);
                            }
                            ElementRef::Face { body, f } => {
                                faces.entry(body).or_default().insert(f);
                            }
                            _ => return Err(DocError::WrongKind),
                        }
                    }
                }
                for id in objects {
                    // A world delta in the parent's frame.
                    let local = st.parent_transform_via(id, via).matrix3.inverse() * *delta;
                    let o = st.objects.get_mut(&id).ok_or(DocError::NoSuchElement)?;
                    o.transform.translation += local;
                }
                for (body, ids) in faces {
                    let m = st.mesh(body).ok_or(DocError::NoSuchElement)?;
                    let corners: Vec<u32> = m
                        .faces
                        .iter()
                        .filter(|f| ids.contains(&f.id))
                        .flat_map(|f| f.verts.iter().copied())
                        .collect();
                    verts.entry(body).or_default().extend(corners);
                }
                for (body, ids) in verts {
                    let local = st.world_transform_via(body, via).matrix3.inverse() * *delta;
                    st.mesh_mut(body)
                        .ok_or(DocError::NoSuchElement)?
                        .move_vertices(&ids, local);
                }
            }
            Operation::SplitEdge { body, a, b, t } => {
                check_editable(st, &ElementRef::Object(*body))?;
                let mesh = st.mesh_mut(*body).ok_or(DocError::NoSuchElement)?;
                if !mesh.edges().contains(&crate::polymesh::edge_key(*a, *b)) {
                    return Err(DocError::NoSuchElement);
                }
                let v = mesh
                    .split_edge(*a, *b, t.clamp(0.0, 1.0))
                    .ok_or(DocError::NoSuchElement)?;
                lineage.split.push((
                    ElementRef::edge(*body, *a, *b),
                    vec![
                        ElementRef::edge(*body, *a, v),
                        ElementRef::edge(*body, v, *b),
                    ],
                ));
            }
            Operation::MergeVertices { body, keep, remove } => {
                check_editable(st, &ElementRef::Object(*body))?;
                let mesh = st.mesh_mut(*body).ok_or(DocError::NoSuchElement)?;
                if mesh.position(*keep).is_none() || mesh.position(*remove).is_none() {
                    return Err(DocError::NoSuchElement);
                }
                let before = mesh.edges();
                let vanished = mesh.merge_vertices(*keep, *remove);
                let after = mesh.edges();
                lineage.merged.push((
                    vec![
                        ElementRef::Vertex {
                            body: *body,
                            v: *keep,
                        },
                        ElementRef::Vertex {
                            body: *body,
                            v: *remove,
                        },
                    ],
                    ElementRef::Vertex {
                        body: *body,
                        v: *keep,
                    },
                ));
                // Edges that ended at `remove` now end at `keep`.
                for (a, b) in before.difference(&after) {
                    let old = ElementRef::Edge {
                        body: *body,
                        a: *a,
                        b: *b,
                    };
                    let (x, y) = (
                        if *a == *remove { *keep } else { *a },
                        if *b == *remove { *keep } else { *b },
                    );
                    if x != y && after.contains(&crate::polymesh::edge_key(x, y)) {
                        lineage
                            .merged
                            .push((vec![old], ElementRef::edge(*body, x, y)));
                    } else {
                        lineage.removed.push(old);
                    }
                }
                lineage.removed.extend(
                    vanished
                        .into_iter()
                        .map(|f| ElementRef::Face { body: *body, f }),
                );
            }
            Operation::Group { id, name, members } => {
                let parent = common_parent(st, members)?;
                for m in members {
                    check_editable(st, &ElementRef::Object(*m))?;
                }
                st.reserve(*id);
                st.objects.insert(
                    *id,
                    Object {
                        name: name.clone(),
                        kind: ObjectKind::Group,
                        parent,
                        transform: DAffine3::IDENTITY,
                        tags: BTreeSet::new(),
                        mjcf: None,
                    },
                );
                for m in members {
                    st.objects.get_mut(m).expect("checked").parent = Some(*id);
                }
            }
            Operation::Ungroup { group } => {
                let g = st.objects.get(group).ok_or(DocError::NoSuchElement)?;
                if g.kind != ObjectKind::Group {
                    return Err(DocError::WrongKind);
                }
                let (parent, t) = (g.parent, g.transform);
                for c in st.children(Some(*group)) {
                    let o = st.objects.get_mut(&c).expect("child");
                    o.parent = parent;
                    o.transform = t * o.transform;
                }
                st.objects.remove(group);
                lineage.removed.push(ElementRef::Object(*group));
            }
            Operation::MakeComponent {
                definition,
                instance,
                name,
                members,
            } => {
                let parent = common_parent(st, members)?;
                for m in members {
                    check_editable(st, &ElementRef::Object(*m))?;
                }
                st.reserve(*definition);
                st.reserve(*instance);
                st.definitions.insert(
                    *definition,
                    Definition {
                        name: name.clone(),
                        library: None,
                    },
                );
                for m in members {
                    st.objects.get_mut(m).expect("checked").parent = Some(*definition);
                }
                st.objects.insert(
                    *instance,
                    Object {
                        name: name.clone(),
                        kind: ObjectKind::Instance {
                            definition: *definition,
                        },
                        parent,
                        transform: DAffine3::IDENTITY,
                        tags: BTreeSet::new(),
                        mjcf: None,
                    },
                );
            }
            Operation::PlaceInstance {
                id,
                definition,
                transform,
            } => {
                let def = st
                    .definitions
                    .get(definition)
                    .ok_or(DocError::NoSuchElement)?;
                let name = def.name.clone();
                st.reserve(*id);
                st.objects.insert(
                    *id,
                    Object {
                        name,
                        kind: ObjectKind::Instance {
                            definition: *definition,
                        },
                        parent: None,
                        transform: *transform,
                        tags: BTreeSet::new(),
                        mjcf: None,
                    },
                );
            }
            Operation::InsertComponent {
                definition,
                instance,
                name,
                library,
                bodies,
                transform,
            } => {
                let mut ids = vec![*definition, *instance];
                ids.extend(bodies.iter().map(|b| b.id));
                let unique: BTreeSet<Id> = ids.iter().copied().collect();
                if unique.len() != ids.len()
                    || ids
                        .iter()
                        .any(|id| st.objects.contains_key(id) || st.definitions.contains_key(id))
                {
                    return Err(DocError::WrongKind);
                }
                if bodies.is_empty() || !transform.is_finite() {
                    return Err(DocError::WrongKind);
                }
                for b in bodies {
                    b.mesh.validate().map_err(|_| DocError::WrongKind)?;
                }
                for id in &ids {
                    st.reserve(*id);
                }
                st.definitions.insert(
                    *definition,
                    Definition {
                        name: name.clone(),
                        library: Some(library.clone()),
                    },
                );
                for b in bodies {
                    st.objects.insert(
                        b.id,
                        Object {
                            name: b.name.clone(),
                            kind: ObjectKind::Body(b.mesh.clone()),
                            parent: Some(*definition),
                            transform: b.transform,
                            tags: BTreeSet::new(),
                            mjcf: None,
                        },
                    );
                }
                st.objects.insert(
                    *instance,
                    Object {
                        name: name.clone(),
                        kind: ObjectKind::Instance {
                            definition: *definition,
                        },
                        parent: None,
                        transform: *transform,
                        tags: BTreeSet::new(),
                        mjcf: None,
                    },
                );
            }
            Operation::MakeUnique {
                instance,
                definition,
                copies,
            } => {
                let old = match st.objects.get(instance).map(|o| &o.kind) {
                    Some(ObjectKind::Instance { definition }) => *definition,
                    Some(_) => return Err(DocError::WrongKind),
                    None => return Err(DocError::NoSuchElement),
                };
                let name = st.definitions[&old].name.clone();
                st.reserve(*definition);
                st.definitions.insert(
                    *definition,
                    Definition {
                        name,
                        library: None,
                    },
                );
                let mut ids = copies.clone().into_iter();
                copy_children(st, Some(old), Some(*definition), &mut ids);
                if let Some(o) = st.objects.get_mut(instance) {
                    o.kind = ObjectKind::Instance {
                        definition: *definition,
                    };
                }
            }
            Operation::Rename { element, name } => match *element {
                ElementRef::Object(id) => {
                    st.objects.get_mut(&id).ok_or(DocError::NoSuchElement)?.name = name.clone();
                }
                ElementRef::Tag(id) => {
                    st.tags.get_mut(&id).ok_or(DocError::NoSuchElement)?.name = name.clone();
                }
                ElementRef::Set(id) => {
                    st.sets.get_mut(&id).ok_or(DocError::NoSuchElement)?.name = name.clone();
                }
                ElementRef::Plane(id) => {
                    st.planes.get_mut(&id).ok_or(DocError::NoSuchElement)?.name = name.clone();
                }
                _ => return Err(DocError::WrongKind),
            },
            Operation::CreateTag { id, name } => {
                st.reserve(*id);
                st.tags.insert(
                    *id,
                    Tag {
                        name: name.clone(),
                        visible: true,
                        locked: false,
                    },
                );
            }
            Operation::SetTags { objects, tags } => {
                if let Some(t) = tags.iter().find(|t| !st.tags.contains_key(t)) {
                    let _ = t;
                    return Err(DocError::NoSuchElement);
                }
                for o in objects {
                    st.objects.get_mut(o).ok_or(DocError::NoSuchElement)?.tags =
                        tags.iter().copied().collect();
                }
            }
            Operation::SetTagVisible { tag, visible } => {
                st.tags.get_mut(tag).ok_or(DocError::NoSuchElement)?.visible = *visible;
            }
            Operation::SetTagLocked { tag, locked } => {
                st.tags.get_mut(tag).ok_or(DocError::NoSuchElement)?.locked = *locked;
            }
            Operation::SetPlanePov { plane, pov } => {
                let angles = Plane::angles_of_pov(*pov)?;
                let p = st.planes.get_mut(plane).ok_or(DocError::NoSuchElement)?;
                p.angles = angles;
                p.free();
            }
            Operation::SetPlaneAngles { plane, angles } => {
                if !angles.is_finite() {
                    return Err(DocError::NotFinite);
                }
                let p = st.planes.get_mut(plane).ok_or(DocError::NoSuchElement)?;
                p.angles = *angles;
                p.free();
            }
            Operation::AddPlane {
                id,
                name,
                origin,
                pov,
                scale,
                angles,
            } => {
                let angles = match angles {
                    Some(a) if a.is_finite() => *a,
                    Some(_) => return Err(DocError::NotFinite),
                    None => Plane::angles_of_pov(*pov)?,
                };
                check_scale(*scale)?;
                if !origin.is_finite() {
                    return Err(DocError::NotFinite);
                }
                st.reserve(*id);
                st.planes
                    .insert(*id, Plane::new(name.clone(), *origin, angles, *scale));
            }
            Operation::AddConstructionPlane {
                id,
                name,
                construction,
                scale,
            } => {
                check_scale(*scale)?;
                let made = construction.compute(st, *scale)?;
                let angles = Plane::angles_of_pov(made.pov()?)?;
                st.reserve(*id);
                let mut plane = Plane::new(name.clone(), made.origin, angles, *scale);
                plane.construction = Some(construction.clone());
                st.planes.insert(*id, plane);
            }
            Operation::SetConstruction {
                plane,
                construction,
            } => {
                let p = st.planes.get(plane).ok_or(DocError::NoSuchElement)?;
                if p.construction.is_none() {
                    return Err(DocError::WrongKind);
                }
                let made = construction.compute(st, p.scale)?;
                let angles = Plane::angles_of_pov(made.pov()?)?;
                let p = st.planes.get_mut(plane).expect("checked");
                p.origin = made.origin;
                p.angles = angles;
                p.construction = Some(construction.clone());
                p.broken = None;
            }
            Operation::SetPlaneScale { plane, scale } => {
                check_scale(*scale)?;
                st.planes
                    .get_mut(plane)
                    .ok_or(DocError::NoSuchElement)?
                    .scale = *scale;
            }
            Operation::SetPlaneSize { plane, size } => {
                if size.is_some_and(|s| !(s.is_finite() && s.x > 0.0 && s.y > 0.0)) {
                    return Err(DocError::PlaneSize);
                }
                st.planes
                    .get_mut(plane)
                    .ok_or(DocError::NoSuchElement)?
                    .size = *size;
            }
            Operation::SetDefaultScale { scale } => st.pov_scale = check_scale(*scale)?,
            Operation::SetPlaneOrigin { plane, origin } => {
                if !origin.is_finite() {
                    return Err(DocError::NotFinite);
                }
                let p = st.planes.get_mut(plane).ok_or(DocError::NoSuchElement)?;
                p.origin = *origin;
                p.free();
            }
            Operation::SetActivePlane { plane } => {
                if !st.planes.contains_key(plane) {
                    return Err(DocError::NoSuchElement);
                }
                st.active_plane = *plane;
            }
            Operation::SetUnits { unit } => st.unit = *unit,
            Operation::CreateSet { id, name, recipe } => {
                st.reserve(*id);
                st.sets.insert(
                    *id,
                    SelectionSet {
                        name: name.clone(),
                        recipe: recipe.clone(),
                    },
                );
            }
            Operation::DeleteSet { set } => {
                st.sets.remove(set).ok_or(DocError::NoSuchElement)?;
                lineage.removed.push(ElementRef::Set(*set));
            }
            Operation::SetSection { section } => {
                const MODES: [&str; 5] = ["off", "highlight", "x-ray", "cut", "slab"];
                if !MODES.contains(&section.mode.as_str())
                    || !section.depth.is_finite()
                    || section.depth < 0.0
                {
                    return Err(DocError::WrongKind);
                }
                st.section = section.clone();
            }
            Operation::SetSoftSelection { .. } | Operation::ClearSoftSelection => {}
            Operation::Transform {
                elements,
                frame,
                kind,
                copy,
                ids,
                via,
                cut,
            } => {
                if !frame.is_valid() {
                    return Err(DocError::WrongKind);
                }
                let f = frame.frame().ok_or(DocError::WrongKind)?;
                let transforms = kind.transforms(&f).map_err(DocError::Transform)?;
                let copies = kind.copies(*copy);
                if let Some(cut) = cut {
                    if kind.is_array() || cut.keep != *copy || !ids.is_empty() || !via.is_empty() {
                        return Err(DocError::WrongKind);
                    }
                    let stands = cut.apply(st)?;
                    let moved: Vec<ElementRef> = stands
                        .values()
                        .collect::<BTreeSet<_>>()
                        .into_iter()
                        .map(|id| ElementRef::Object(*id))
                        .collect();
                    transform_in_place(st, &moved, transforms[0], via)?;
                    // The selection follows the slices: every selected element of a cut body,
                    // or object that holds one, stands for the slices it held.
                    for e in elements {
                        let held: Vec<ElementRef> = st
                            .bodies_of(std::slice::from_ref(e))
                            .into_iter()
                            .chain(match e {
                                ElementRef::Object(id) => Some(*id),
                                _ => None,
                            })
                            .filter_map(|b| stands.get(&b).map(|s| ElementRef::Object(*s)))
                            .collect::<BTreeSet<_>>()
                            .into_iter()
                            .collect();
                        if !held.is_empty() && held != [*e] {
                            lineage.split.push((*e, held));
                        }
                    }
                } else if copies == 0 {
                    transform_in_place(st, elements, transforms[0], via)?;
                } else {
                    let mut objects = Vec::new();
                    for e in elements {
                        let ElementRef::Object(id) = *e else {
                            return Err(DocError::CopyNeedsObjects);
                        };
                        if !st.objects.contains_key(&id) {
                            return Err(DocError::NoSuchElement);
                        }
                        objects.push(id);
                    }
                    let needed: usize = copies
                        * objects
                            .iter()
                            .map(|id| subtree_size(st, *id))
                            .sum::<usize>();
                    if ids.len() != needed || ids.iter().any(|id| st.objects.contains_key(id)) {
                        return Err(DocError::WrongKind);
                    }
                    let mut fresh = ids.iter().copied();
                    let per_copy: Vec<DAffine3> = if kind.is_array() {
                        transforms
                    } else {
                        vec![transforms[0]]
                    };
                    for t in per_copy {
                        for id in &objects {
                            let new = copy_subtree(st, *id, None, &mut fresh)?;
                            transform_object(st, new, t, via);
                        }
                    }
                }
            }
            Operation::CutOut { cut } => cut.apply(st, &mut lineage)?,
            Operation::SetMjcf { object, mjcf } => {
                check_editable(st, &ElementRef::Object(*object))?;
                let o = &st.objects[object];
                let tags = mjcf.clone().filter(|m| !m.is_empty());
                if let Some(m) = &tags {
                    m.validate(&o.kind, o.parent.is_none())?;
                }
                st.objects.get_mut(object).expect("checked").mjcf = tags.map(Box::new);
                // An actuator must not lose its joint (on error the state is left unchanged).
                if let Some(model) = &st.mjcf {
                    model.clone().validate(st)?;
                }
            }
            Operation::SetMjcfModel { model } => {
                if let Some(m) = model {
                    m.validate(st)?;
                }
                st.mjcf = model.clone();
            }
            Operation::SetToolFrame { frame } => {
                if let Some(f) = frame {
                    sketch_core::check_scale(f.scale)?;
                    if !f.is_valid() {
                        return Err(DocError::WrongKind);
                    }
                }
                st.tool_frame = *frame;
            }
            Operation::AddSectionPlane {
                id,
                name,
                origin,
                pov,
                scale,
                angles,
                size,
                depth,
            } => {
                let plane = SectionPlane {
                    name: name.clone(),
                    origin: *origin,
                    pov: *pov,
                    scale: *scale,
                    angles: match angles {
                        Some(a) => *a,
                        None => crate::Plane::angles_of_pov(*pov)?,
                    },
                    size: *size,
                    depth: depth.unwrap_or(st.section.depth),
                };
                check_section_plane(&plane)?;
                st.reserve(*id);
                st.section_planes.insert(*id, plane);
                st.active_section_plane = Some(*id);
            }
            Operation::AddSectionPlanes { planes } => {
                for (id, plane) in planes {
                    check_section_plane(plane)?;
                    if st.section_planes.contains_key(id) || st.objects.contains_key(id) {
                        return Err(DocError::WrongKind);
                    }
                    st.reserve(*id);
                    st.section_planes.insert(*id, plane.clone());
                }
            }
            Operation::EditSectionPlane { plane, origin, pov } => {
                pov.plane_normal()?;
                if !origin.is_finite() {
                    return Err(DocError::NotFinite);
                }
                let p = st
                    .section_planes
                    .get_mut(plane)
                    .ok_or(DocError::NoSuchElement)?;
                // A new direction turns the recorded turn with it.
                if p.pov != *pov {
                    p.angles = crate::Plane::angles_of_pov(*pov)?;
                }
                p.origin = *origin;
                p.pov = *pov;
            }
            Operation::SetActiveSectionPlane { plane } => {
                if let Some(p) = plane
                    && !st.section_planes.contains_key(p)
                {
                    return Err(DocError::NoSuchElement);
                }
                st.active_section_plane = *plane;
            }
            Operation::RemoveSectionPlane { plane } => {
                st.section_planes
                    .remove(plane)
                    .ok_or(DocError::NoSuchElement)?;
                if st.active_section_plane == Some(*plane) {
                    st.active_section_plane = None;
                }
            }
        }
        st.refresh_constructions();
        Ok(lineage)
    }
}

/// Checks a section plane's values: a direction, finite numbers, a scale and a depth.
fn check_section_plane(p: &SectionPlane) -> Result<(), DocError> {
    p.pov.plane_normal()?;
    check_scale(p.scale)?;
    if !(p.origin.is_finite() && p.angles.is_finite()) {
        return Err(DocError::NotFinite);
    }
    if !(p.depth > 0.0 && p.depth.is_finite()) {
        return Err(DocError::SectionDepth);
    }
    if p.size
        .is_some_and(|s| !(s.x > 0.0 && s.y > 0.0 && s.is_finite()))
    {
        return Err(DocError::PlaneSize);
    }
    Ok(())
}

fn check_parent(st: &DocumentState, parent: Option<Id>) -> Result<(), DocError> {
    match parent {
        None => Ok(()),
        Some(p) if st.definitions.contains_key(&p) => Ok(()),
        Some(p) => match st.objects.get(&p).map(|o| &o.kind) {
            Some(ObjectKind::Group) => Ok(()),
            Some(_) => Err(DocError::WrongKind),
            None => Err(DocError::NoSuchElement),
        },
    }
}

/// Elements of a locked body or object cannot change.
fn check_editable(st: &DocumentState, e: &ElementRef) -> Result<(), DocError> {
    check_editable_in(st, &mut st.existence(), e)
}

/// Like [`check_editable`], with an index shared over a list of elements.
fn check_editable_in(
    st: &DocumentState,
    index: &mut crate::model::Existence<'_>,
    e: &ElementRef,
) -> Result<(), DocError> {
    let object = match e {
        ElementRef::Object(id) => *id,
        other => other.body().ok_or(DocError::WrongKind)?,
    };
    if !st.objects.contains_key(&object) {
        return Err(DocError::NoSuchElement);
    }
    if st.is_locked(object) {
        return Err(DocError::Locked);
    }
    if !matches!(e, ElementRef::Object(_)) && !index.exists(e) {
        return Err(DocError::NoSuchElement);
    }
    Ok(())
}

fn common_parent(st: &DocumentState, members: &[Id]) -> Result<Option<Id>, DocError> {
    let first = members.first().ok_or(DocError::NoSuchElement)?;
    let parent = st.objects.get(first).ok_or(DocError::NoSuchElement)?.parent;
    for m in members {
        let o = st.objects.get(m).ok_or(DocError::NoSuchElement)?;
        if o.parent != parent {
            return Err(DocError::WrongKind);
        }
    }
    Ok(parent)
}

/// Applies a world transform to objects (their placement) and mesh elements (their vertices).
fn transform_in_place(
    st: &mut DocumentState,
    elements: &[ElementRef],
    t: DAffine3,
    via: &[Id],
) -> Result<(), DocError> {
    let mut verts: BTreeMap<Id, BTreeSet<u32>> = BTreeMap::new();
    let mut faces: BTreeMap<Id, BTreeSet<u32>> = BTreeMap::new();
    let mut objects = Vec::new();
    {
        // One index for the whole list: checking element by element is quadratic.
        let mut index = st.existence();
        for e in elements {
            check_editable_in(st, &mut index, e)?;
            match *e {
                ElementRef::Object(id) => objects.push(id),
                ElementRef::Vertex { body, v } => {
                    verts.entry(body).or_default().insert(v);
                }
                ElementRef::Edge { body, a, b } => {
                    verts.entry(body).or_default().extend([a, b]);
                }
                ElementRef::Face { body, f } => {
                    faces.entry(body).or_default().insert(f);
                }
                _ => return Err(DocError::WrongKind),
            }
        }
    }
    for id in objects {
        transform_object(st, id, t, via);
    }
    // The corners of the faces, in one pass over each mesh.
    for (body, ids) in faces {
        let m = st.mesh(body).ok_or(DocError::NoSuchElement)?;
        let corners = m
            .faces
            .iter()
            .filter(|f| ids.contains(&f.id))
            .flat_map(|f| f.verts.iter().copied());
        verts.entry(body).or_default().extend(corners);
    }
    for (body, ids) in verts {
        let world = st.world_transform_via(body, via);
        let local = world.inverse() * t * world;
        let mesh = st.mesh_mut(body).ok_or(DocError::NoSuchElement)?;
        for v in mesh.vertices.iter_mut().filter(|v| ids.contains(&v.id)) {
            v.pos = local.transform_point3(v.pos);
        }
    }
    Ok(())
}

/// Applies a world transform to an object's placement: `L' = P⁻¹·T·P·L`, with `P` the world
/// transform of its parent.
fn transform_object(st: &mut DocumentState, id: Id, t: DAffine3, via: &[Id]) {
    let parent = st.parent_transform_via(id, via);
    if let Some(o) = st.objects.get_mut(&id) {
        o.transform = parent.inverse() * t * parent * o.transform;
    }
}

/// Copies an object and its descendants with ids from `fresh` (depth-first); the copy keeps the
/// parent unless `parent` names a new one. Returns the id of the copy.
fn copy_subtree(
    st: &mut DocumentState,
    id: Id,
    parent: Option<Id>,
    fresh: &mut impl Iterator<Item = Id>,
) -> Result<Id, DocError> {
    let new = fresh.next().ok_or(DocError::WrongKind)?;
    let mut object = st.objects.get(&id).ok_or(DocError::NoSuchElement)?.clone();
    if let Some(p) = parent {
        object.parent = Some(p);
    }
    st.reserve(new);
    st.objects.insert(new, object);
    for child in st.children(Some(id)) {
        copy_subtree(st, child, Some(new), fresh)?;
    }
    Ok(new)
}

fn delete_object(st: &mut DocumentState, id: Id) -> Lineage {
    let mut lineage = Lineage::default();
    for c in st.children(Some(id)) {
        lineage.extend(delete_object(st, c));
    }
    if st.objects.remove(&id).is_some() {
        lineage.removed.push(ElementRef::Object(id));
    }
    lineage
}

fn copy_children(
    st: &mut DocumentState,
    from: Option<Id>,
    to: Option<Id>,
    ids: &mut impl Iterator<Item = Id>,
) {
    for child in st.children(from) {
        let new_id = ids.next().unwrap_or_else(|| st.fresh_id());
        st.reserve(new_id);
        let mut copy = st.objects[&child].clone();
        copy.parent = to;
        st.objects.insert(new_id, copy);
        copy_children(st, Some(child), Some(new_id), ids);
    }
}

/// Name of the variant of an externally tagged enum value (`"all"` or `{"move": {…}}`).
pub(crate) fn variant_name(v: Option<serde_json::Value>) -> String {
    match v {
        Some(serde_json::Value::String(s)) => s,
        Some(serde_json::Value::Object(m)) => m.keys().next().cloned().unwrap_or_default(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod checks;

#[cfg(test)]
mod tests {
    use super::*;

    fn with_box() -> (DocumentState, Id) {
        let mut st = DocumentState::default();
        let id = Id(200);
        Operation::AddBody {
            id,
            name: "Box".into(),
            mesh: Arc::new(PolyMesh::cuboid(DVec3::ZERO, DVec3::splat(10.0))),
            parent: None,
        }
        .apply(&mut st)
        .unwrap();
        (st, id)
    }

    #[test]
    fn failed_operations_change_nothing() {
        let (mut st, _) = with_box();
        let before = st.clone();
        let err = Operation::Move {
            elements: vec![ElementRef::Object(Id(999))],
            delta: DVec3::X,
            via: Vec::new(),
        }
        .apply(&mut st);
        assert_eq!(err, Err(DocError::NoSuchElement));
        assert_eq!(st, before);
    }

    #[test]
    fn moving_a_face_moves_its_vertices_only() {
        let (mut st, b) = with_box();
        Operation::Move {
            elements: vec![ElementRef::Face { body: b, f: 1 }],
            delta: DVec3::Z * 10.0,
            via: Vec::new(),
        }
        .apply(&mut st)
        .unwrap();
        let m = st.mesh(b).unwrap();
        assert_eq!(m.position(4), Some(DVec3::new(0.0, 0.0, 20.0)));
        assert_eq!(m.position(0), Some(DVec3::ZERO));
    }

    #[test]
    fn split_edge_reports_its_children() {
        let (mut st, b) = with_box();
        let l = Operation::SplitEdge {
            body: b,
            a: 0,
            b: 1,
            t: 0.5,
        }
        .apply(&mut st)
        .unwrap();
        assert_eq!(l.split[0].0, ElementRef::edge(b, 0, 1));
        assert_eq!(l.split[0].1.len(), 2);
        assert!(l.split[0].1.iter().all(|e| st.exists(e)));
        assert!(!st.exists(&ElementRef::edge(b, 0, 1)));
    }

    #[test]
    fn components_share_their_definition_until_made_unique() {
        let (mut st, b) = with_box();
        let (def, inst, inst2) = (Id(300), Id(301), Id(302));
        Operation::MakeComponent {
            definition: def,
            instance: inst,
            name: "Part".into(),
            members: vec![b],
        }
        .apply(&mut st)
        .unwrap();
        Operation::PlaceInstance {
            id: inst2,
            definition: def,
            transform: DAffine3::from_translation(DVec3::X * 50.0),
        }
        .apply(&mut st)
        .unwrap();
        assert_eq!(st.instances_of(def), vec![inst, inst2]);
        Operation::MakeUnique {
            instance: inst2,
            definition: Id(400),
            copies: vec![Id(401)],
        }
        .apply(&mut st)
        .unwrap();
        assert_eq!(st.instances_of(def), vec![inst]);
        assert_eq!(st.children(Some(Id(400))), vec![Id(401)]);
    }

    #[test]
    fn locked_tags_protect_their_objects() {
        let (mut st, b) = with_box();
        Operation::CreateTag {
            id: Id(500),
            name: "Frozen".into(),
        }
        .apply(&mut st)
        .unwrap();
        Operation::SetTags {
            objects: vec![b],
            tags: vec![Id(500)],
        }
        .apply(&mut st)
        .unwrap();
        Operation::SetTagLocked {
            tag: Id(500),
            locked: true,
        }
        .apply(&mut st)
        .unwrap();
        let r = Operation::Move {
            elements: vec![ElementRef::Object(b)],
            delta: DVec3::X,
            via: Vec::new(),
        }
        .apply(&mut st);
        assert_eq!(r, Err(DocError::Locked));
    }

    #[test]
    fn moves_merge_into_one() {
        let e = vec![ElementRef::Object(Id(1))];
        let a = Operation::Move {
            elements: e.clone(),
            delta: DVec3::X,
            via: Vec::new(),
        };
        let b = Operation::Move {
            elements: e.clone(),
            delta: DVec3::Y,
            via: Vec::new(),
        };
        assert_eq!(
            b.merge_after(&a),
            Some(Operation::Move {
                elements: e,
                delta: DVec3::new(1.0, 1.0, 0.0),
                via: Vec::new(),
            })
        );
    }
}
