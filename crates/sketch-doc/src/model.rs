// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The document's objects and their stable identities (ROADMAP §3.4, §7 M2).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use glam::{DAffine3, DVec2, DVec3};
use serde::{Deserialize, Serialize};
use sketch_core::{Falloff, Frame, Pov, Slab, SlabMode, Unit, default_scale, soft_distance};

use crate::polymesh::{EdgeKey, PolyMesh, edge_key};
use crate::selection::SetRecipe;

/// A stable identity of a document object; never reused within a document.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Default,
)]
pub struct Id(pub u64);

/// The id of the floor plan, the first plane of every document.
pub const FLOOR_PLAN: Id = Id(1);

/// Kinds of selectable elements (the M2 subset of ROADMAP §3.4; curves follow in M4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Mesh vertex.
    Vertex,
    /// Mesh edge.
    Edge,
    /// Mesh face.
    Face,
    /// A body (mesh object).
    Body,
    /// A group of objects.
    Group,
    /// An instance of a component.
    Instance,
    /// A sketch plane.
    Plane,
    /// A tag.
    Tag,
    /// A selection set.
    SelectionSet,
    /// A timeline feature.
    Feature,
}

impl Kind {
    /// All kinds.
    pub const ALL: [Kind; 10] = [
        Kind::Vertex,
        Kind::Edge,
        Kind::Face,
        Kind::Body,
        Kind::Group,
        Kind::Instance,
        Kind::Plane,
        Kind::Tag,
        Kind::SelectionSet,
        Kind::Feature,
    ];

    /// Mesh element kinds.
    pub fn is_mesh_element(self) -> bool {
        matches!(self, Kind::Vertex | Kind::Edge | Kind::Face)
    }

    /// Script name (`"face"`, `"selection_set"`, …).
    pub fn name(self) -> &'static str {
        match self {
            Kind::Vertex => "vertex",
            Kind::Edge => "edge",
            Kind::Face => "face",
            Kind::Body => "body",
            Kind::Group => "group",
            Kind::Instance => "instance",
            Kind::Plane => "plane",
            Kind::Tag => "tag",
            Kind::SelectionSet => "selection_set",
            Kind::Feature => "feature",
        }
    }

    /// Parses a script name; plurals are accepted.
    pub fn parse(s: &str) -> Option<Kind> {
        let s = s.trim().to_ascii_lowercase().replace([' ', '-'], "_");
        let s = match s.as_str() {
            "vertices" => "vertex",
            "bodies" => "body",
            "selection_sets" | "set" | "sets" => "selection_set",
            other => other.strip_suffix('s').unwrap_or(other),
        };
        Kind::ALL.into_iter().find(|k| k.name() == s)
    }
}

/// A reference to one selectable element. Mesh elements are addressed by the body and their
/// stable ids inside the mesh, never by buffer positions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ElementRef {
    /// A mesh vertex.
    Vertex {
        /// Owning body.
        body: Id,
        /// Vertex id.
        v: u32,
    },
    /// A mesh edge between two vertex ids (`a < b`).
    Edge {
        /// Owning body.
        body: Id,
        /// Smaller vertex id.
        a: u32,
        /// Larger vertex id.
        b: u32,
    },
    /// A mesh face.
    Face {
        /// Owning body.
        body: Id,
        /// Face id.
        f: u32,
    },
    /// A body, group or component instance.
    Object(Id),
    /// A sketch plane.
    Plane(Id),
    /// A tag.
    Tag(Id),
    /// A selection set.
    Set(Id),
    /// A timeline feature.
    Feature(Id),
}

impl ElementRef {
    /// An edge reference with sorted vertex ids.
    pub fn edge(body: Id, a: u32, b: u32) -> Self {
        let (a, b) = edge_key(a, b);
        ElementRef::Edge { body, a, b }
    }

    /// The body of a mesh element.
    pub fn body(&self) -> Option<Id> {
        match *self {
            ElementRef::Vertex { body, .. }
            | ElementRef::Edge { body, .. }
            | ElementRef::Face { body, .. } => Some(body),
            _ => None,
        }
    }

    /// The edge key of an edge reference.
    pub fn edge_key(&self) -> Option<EdgeKey> {
        match *self {
            ElementRef::Edge { a, b, .. } => Some((a, b)),
            _ => None,
        }
    }
}

/// What an object is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ObjectKind {
    /// A mesh body; the mesh is shared between undo snapshots until it changes.
    Body(#[serde(with = "crate::file::mesh_ref")] Arc<PolyMesh>),
    /// A group of child objects.
    Group,
    /// An instance of a component definition.
    Instance {
        /// The definition.
        definition: Id,
    },
}

/// A body, group or instance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Object {
    /// Display name.
    pub name: String,
    /// What it is.
    pub kind: ObjectKind,
    /// Parent group or component definition (`None`: top level).
    pub parent: Option<Id>,
    /// Placement relative to the parent.
    pub transform: DAffine3,
    /// Tags.
    pub tags: BTreeSet<Id>,
    /// Physics tags for MuJoCo (MJCF); left out while unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mjcf: Option<Box<crate::mjcf::Mjcf>>,
}

/// A component definition: shared children placed by every instance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Definition {
    /// Display name.
    pub name: String,
    /// The library item it was inserted from (ROADMAP §7 M2); a later insert of the same item
    /// places another instance of this definition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library: Option<String>,
}

/// A tag (SketchUp-style layer).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tag {
    /// Display name.
    pub name: String,
    /// Tagged elements are drawn.
    pub visible: bool,
    /// Tagged elements cannot be picked or edited.
    pub locked: bool,
}

/// A named sketch plane: its origin and its angles about the world axes `[MATH-2.9]`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Plane {
    /// Display name.
    pub name: String,
    /// Origin in world coordinates.
    pub origin: DVec3,
    /// Angles about the world X, Y and Z axes in degrees, applied in that order to the floor
    /// plan about the origin — `[MATH-2.9]`.
    #[serde(default)]
    pub angles: DVec3,
    /// The percent-offset vector of format version 1 files, turned into `angles` by the
    /// migration to version 2; never written.
    #[serde(
        default,
        rename = "pov",
        skip_serializing,
        deserialize_with = "legacy_pov"
    )]
    pub(crate) legacy_pov: Option<Pov>,
    /// The scale of 100 % in mm (ROADMAP §3.1); unset (NaN) only while a version 0 file is
    /// read, before its migration.
    #[serde(default = "unset_scale")]
    pub scale: f64,
    /// How a construction plane is built from other elements; `None` for a free plane.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub construction: Option<crate::construct::Construction>,
    /// Why a construction plane could not be recomputed (message id); it keeps its last place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub broken: Option<String>,
    /// Width (along `U`) and height (along `W`) of the plane as drawn, in mm, centred on its
    /// origin (format version 3); `None`: sized to the model, as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<DVec2>,
}

/// Reads the bare POV of a version 1 plane (RON writes no `Some(…)` around it).
fn legacy_pov<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Pov>, D::Error> {
    Pov::deserialize(d).map(Some)
}

/// Placeholder for scales missing from version 0 files (filled in by the migration).
pub(crate) fn unset_scale() -> f64 {
    f64::NAN
}

impl Plane {
    /// Frees a construction plane from its inputs (after it is moved or tilted by hand).
    pub fn free(&mut self) {
        self.construction = None;
        self.broken = None;
    }

    /// The floor plan, the default plane of every new document.
    pub fn floor_plan() -> Self {
        Self {
            name: "Floor plan".into(),
            origin: DVec3::ZERO,
            angles: DVec3::ZERO,
            legacy_pov: None,
            scale: default_scale(Unit::default()),
            construction: None,
            broken: None,
            size: None,
        }
    }

    /// A free plane through `origin` with the given angles (degrees) `[MATH-2.9]`.
    pub fn new(name: impl Into<String>, origin: DVec3, angles: DVec3, scale: f64) -> Self {
        Self {
            name: name.into(),
            origin,
            angles,
            legacy_pov: None,
            scale,
            construction: None,
            broken: None,
            size: None,
        }
    }

    /// The canonical POV of the plane's normal `[MATH-13.1]`: what slabs, section planes and
    /// the tool frame take from the plane (the normal, not the turn about it).
    pub fn pov(&self) -> Pov {
        self.frame().pov
    }

    /// The POV vector `V(p, s)` of the plane's canonical POV (mm) — `[MATH-1.3]`.
    pub fn vector(&self) -> DVec3 {
        self.pov()
            .vector(self.scale)
            .expect("planes always hold a valid scale")
    }

    /// The angles that give the frame of a POV `[MATH-2.2]` (old files and scripts that set a
    /// plane by its vector).
    pub fn angles_of_pov(pov: Pov) -> Result<DVec3, sketch_core::PovError> {
        Ok(Frame::new(DVec3::ZERO, pov)?.angles())
    }

    /// The plane's frame `(o; U, W, N)` `[MATH-2.9]`.
    pub fn frame(&self) -> Frame {
        Frame::from_angles(self.origin, self.angles).expect("planes always hold finite angles")
    }

    /// The origin as percentages of the scale of 100 % along the world axes: `(0, 0, 100)` is
    /// 100 mm above the world origin when 100 % = 100 mm.
    pub fn origin_percent(&self) -> DVec3 {
        self.origin * (100.0 / self.scale)
    }

    /// Reads a typed plane size: `width; height` (or `width × height`, `width x height`),
    /// each a length in any unit or a percentage of the plane's scale of 100 %; one length
    /// gives a square; empty or `auto` sizes the plane to the model (`None`). Whether the
    /// lengths are positive is checked when the size is set.
    pub fn parse_size(
        text: &str,
        unit: Unit,
        scale: f64,
    ) -> Result<Option<DVec2>, sketch_core::units::UnitError> {
        let text = text.trim();
        if text.is_empty() || ["auto", "automatic"].contains(&text.to_lowercase().as_str()) {
            return Ok(None);
        }
        let parts: Vec<&str> = text.split([';', '×', 'x', 'X']).map(str::trim).collect();
        let one = |t: &str| sketch_core::units::parse_length_or_percent(t, unit, scale);
        match parts.as_slice() {
            [side] => one(side).map(|a| Some(DVec2::splat(a))),
            [w, h] => Ok(Some(DVec2::new(one(w)?, one(h)?))),
            _ => Err(sketch_core::units::UnitError::NotALength),
        }
    }
}

/// A named selection set (ROADMAP §3.4 *Selection sets*).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SelectionSet {
    /// Display name.
    pub name: String,
    /// Static identities or a live recipe.
    pub recipe: SetRecipe,
}

/// Everything that model undo restores and the timeline produces.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DocumentState {
    /// Planes by id; the floor plan always exists.
    pub planes: BTreeMap<Id, Plane>,
    /// The active plane.
    pub active_plane: Id,
    /// Bodies, groups and instances.
    pub objects: BTreeMap<Id, Object>,
    /// Component definitions.
    pub definitions: BTreeMap<Id, Definition>,
    /// Tags.
    pub tags: BTreeMap<Id, Tag>,
    /// Selection sets.
    pub sets: BTreeMap<Id, SelectionSet>,
    /// Units of the document (input and display).
    pub unit: Unit,
    /// Next id handed out when an operation does not bring its own.
    pub next_id: u64,
    /// Section display of the document (ROADMAP §3.15); files without one had a 16 mm slab.
    #[serde(default = "Section::legacy")]
    pub section: Section,
    /// Scale of 100 % (mm) given to new planes and tool frames (ROADMAP §3.1).
    #[serde(default = "unset_scale")]
    pub pov_scale: f64,
    /// Section planes by id (ROADMAP §7 M3.8).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub section_planes: BTreeMap<Id, SectionPlane>,
    /// The section plane that cuts the view; `None` when none does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_section_plane: Option<Id>,
    /// Soft-selection falloff of the document (ROADMAP §3.8); `None` until it is first set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub soft: Option<SoftSelection>,
    /// The tool frame of the modelling tools (ROADMAP §3.13); `None` follows the active plane.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_frame: Option<ToolFrame>,
    /// Model-wide MuJoCo settings and actuators (MJCF); left out while unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mjcf: Option<crate::mjcf::MjcfModel>,
}

/// Where the tool frame comes from (ROADMAP §3.13).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FrameSource {
    /// The active sketch plane (the default): follows it while unlocked.
    Plane,
    /// A typed POV.
    Typed,
    /// Picked geometry: a face, an edge, two or three points (canonical POV `[MATH-13.1]`).
    Picked,
    /// The view direction.
    View,
    /// The world: zero POV at the world origin.
    World,
}

impl FrameSource {
    /// Every source in UI order.
    pub const ALL: [FrameSource; 5] = [
        FrameSource::Plane,
        FrameSource::Typed,
        FrameSource::Picked,
        FrameSource::View,
        FrameSource::World,
    ];

    /// API name.
    pub fn name(self) -> &'static str {
        match self {
            FrameSource::Plane => "plane",
            FrameSource::Typed => "typed",
            FrameSource::Picked => "picked",
            FrameSource::View => "view",
            FrameSource::World => "world",
        }
    }

    /// English label (message id).
    pub fn label(self) -> &'static str {
        match self {
            FrameSource::Plane => "Active plane",
            FrameSource::Typed => "Typed",
            FrameSource::Picked => "Picked geometry",
            FrameSource::View => "View",
            FrameSource::World => "World",
        }
    }

    /// Parses an API name.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.name() == name)
    }
}

/// The tool frame (ROADMAP §3.13): origin, POV and scale of 100 % shared by every modelling
/// tool, with its source. A locked frame keeps its values (and scale) across tool switches and
/// no longer follows the active plane.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ToolFrame {
    /// Where the frame comes from.
    pub source: FrameSource,
    /// Origin (mm).
    pub origin: DVec3,
    /// Percent-offset vector.
    pub pov: Pov,
    /// Scale of 100 % (mm).
    pub scale: f64,
    /// Kept across tool switches.
    #[serde(default)]
    pub locked: bool,
}

impl ToolFrame {
    /// The frame `(o; U, W, N)`.
    pub fn frame(&self) -> Option<Frame> {
        Frame::new(self.origin, self.pov).ok()
    }

    /// The frame taken from `source`, keeping the other values of `self`: the active plane's
    /// origin, vector and scale, or the world's (zero POV at the origin, the document's scale
    /// of 100 %). Picked geometry and the view need more than the source: see
    /// [`crate::construct::picked_frame`] and [`ToolFrame::facing`].
    pub fn with_source(self, st: &DocumentState, source: FrameSource) -> ToolFrame {
        let mut f = ToolFrame { source, ..self };
        match source {
            FrameSource::Plane => {
                let plane = &st.planes[&st.active_plane];
                (f.origin, f.pov, f.scale) = (plane.origin, plane.pov(), plane.scale);
            }
            FrameSource::World => {
                (f.origin, f.pov, f.scale) = (DVec3::ZERO, Pov::FLOOR_PLAN, st.pov_scale);
            }
            _ => {}
        }
        f
    }

    /// The frame facing a direction (the view: `towards` points to the viewer), with its
    /// canonical POV `[MATH-13.1]`; origin and scale are kept.
    pub fn facing(
        self,
        source: FrameSource,
        towards: DVec3,
    ) -> Result<ToolFrame, sketch_core::PovError> {
        Ok(ToolFrame {
            source,
            pov: Pov::canonical_from_normal(towards)?,
            ..self
        })
    }

    /// Valid: a usable POV, a positive finite scale and a finite origin.
    pub fn is_valid(&self) -> bool {
        self.frame().is_some()
            && self.origin.is_finite()
            && sketch_core::check_scale(self.scale).is_ok()
    }
}

/// A section plane (ROADMAP §7 M3.8): a plane that, while active, removes everything in front
/// of it (on the side its normal points to), like the *Cut* mode with a single plane.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SectionPlane {
    /// Display name.
    pub name: String,
    /// A point of the plane (mm).
    pub origin: DVec3,
    /// Orientation (percent-offset vector; zero is horizontal, cutting away what is above).
    pub pov: Pov,
    /// The scale of 100 % for its percentages (mm).
    pub scale: f64,
    /// The full turn of the plane it was made on: angles about the world X, Y and Z axes in
    /// degrees `[MATH-2.9]`, so that it can be put back exactly; its normal is the one of
    /// `pov` (format version 4; unset, NaN, only while an older file is read).
    #[serde(default = "unset_angles")]
    pub angles: DVec3,
    /// Width and height of the plane it was made on (mm); `None`: sized to the model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<DVec2>,
    /// Depth of the section slab when it was made (mm; format version 4, unset as `angles`).
    #[serde(default = "unset_scale")]
    pub depth: f64,
}

/// Placeholder for angles missing from older files (filled in by the migration).
fn unset_angles() -> DVec3 {
    DVec3::NAN
}

impl SectionPlane {
    /// The plane's frame.
    pub fn frame(&self) -> Option<Frame> {
        Frame::new(self.origin, self.pov).ok()
    }

    /// The cut as a slab of depth 0 in front of the plane: in *Cut* mode everything in front
    /// of it is removed and the cut is capped.
    pub fn slab(&self) -> Option<Slab> {
        Slab::new(self.origin, self.pov, 0.0, SlabMode::InFront).ok()
    }

    /// What the plane shows while it is switched on: the section slab it was made with,
    /// centred on it (both sides, `[MATH-4.1]`), with only its contents drawn — `true`; or,
    /// without a depth, the cut of [`SectionPlane::slab`] — `false`.
    pub fn view(&self) -> Option<(Slab, bool)> {
        if self.depth > 0.0 && self.depth.is_finite() {
            Slab::new(self.origin, self.pov, self.depth, SlabMode::Centred)
                .ok()
                .map(|s| (s, true))
        } else {
            self.slab().map(|s| (s, false))
        }
    }
}

/// Soft-selection falloff (ROADMAP §3.8): full strength within `r_in` of the centre, fading
/// to nothing at `r_out`, measured with ellipsoid factors `radii` along the `U`, `W` and `N`
/// axes of the active sketch plane — `[MATH-8.1]`, `[MATH-8.2]`. Like the section slab, the
/// soft selection takes its frame from the plane: turning the plane turns the falloff.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SoftSelection {
    /// Centre `c` (mm).
    pub centre: DVec3,
    /// Inner radius (mm): full strength inside.
    pub r_in: f64,
    /// Outer radius (mm): no effect beyond.
    pub r_out: f64,
    /// Profile `f(τ)`.
    #[serde(default)]
    pub profile: Falloff,
    /// Ellipsoid factors along `U`, `W`, `N` (`(1, 1, 1)`: a sphere).
    #[serde(default = "unit_radii")]
    pub radii: DVec3,
}

fn unit_radii() -> DVec3 {
    DVec3::ONE
}

impl Default for SoftSelection {
    fn default() -> Self {
        Self {
            centre: DVec3::ZERO,
            r_in: 0.0,
            r_out: 100.0,
            profile: Falloff::Smoothstep,
            radii: DVec3::ONE,
        }
    }
}

impl SoftSelection {
    /// Whether the settings can be used: finite centre, `0 ≤ r_in ≤ r_out`, positive finite
    /// ellipsoid factors.
    pub fn is_valid(&self) -> bool {
        self.centre.is_finite()
            && self.r_in.is_finite()
            && self.r_out.is_finite()
            && self.r_in >= 0.0
            && self.r_out >= self.r_in
            && self.radii.is_finite()
            && self.radii.min_element() > 0.0
    }

    /// The falloff frame on `plane`: origin at the centre, the plane's axes.
    pub fn frame_on(&self, plane: &Plane) -> Frame {
        Frame {
            origin: self.centre,
            ..plane.frame()
        }
    }

    /// Weight of a world point in `frame` — `[MATH-8.1]` of the distance `[MATH-8.2]`.
    pub fn weight_in(&self, frame: &Frame, x: DVec3) -> f64 {
        self.profile
            .weight(soft_distance(frame, self.radii, x), self.r_in, self.r_out)
    }
}

/// Section display settings (ROADMAP §3.4, §3.15): mode name (`off`, `highlight`, `x-ray`,
/// `cut`, `slab`), the depth of the section slab and whether only its contents are shown. The
/// slab itself always lies on the active sketch plane, centred on it: moving or turning the
/// plane moves the section with it ([`DocumentState::section_slab`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Section {
    /// Mode name.
    pub mode: String,
    /// Slab depth (mm), centred on the active plane; a new document's is one of its unit.
    pub depth: f64,
    /// Show only what lies in the slab.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub isolate: bool,
}

impl Default for Section {
    fn default() -> Self {
        Self {
            mode: "off".into(),
            depth: 1.0,
            isolate: false,
        }
    }
}

impl Section {
    /// A new document's section: one of its `unit` deep.
    pub fn in_unit(unit: sketch_core::Unit) -> Self {
        Self {
            depth: unit.mm_per_unit(),
            ..Self::default()
        }
    }

    /// The section of files written before documents kept one: 16 mm deep.
    pub fn legacy() -> Self {
        Self {
            depth: 16.0,
            ..Self::default()
        }
    }

    /// The section slab on `plane`: its reference plane is the plane, and it reaches half its
    /// depth to either side — `[MATH-4.1]`.
    pub fn slab_on(&self, plane: &Plane) -> Slab {
        Slab::from_frame(plane.frame(), self.depth, SlabMode::Centred)
    }
}

impl Default for DocumentState {
    fn default() -> Self {
        let mut planes = BTreeMap::new();
        planes.insert(FLOOR_PLAN, Plane::floor_plan());
        Self {
            planes,
            active_plane: FLOOR_PLAN,
            objects: BTreeMap::new(),
            definitions: BTreeMap::new(),
            tags: BTreeMap::new(),
            sets: BTreeMap::new(),
            unit: Unit::default(),
            next_id: 100,
            section: Section::default(),
            pov_scale: default_scale(Unit::default()),
            section_planes: BTreeMap::new(),
            active_section_plane: None,
            soft: None,
            tool_frame: None,
            mjcf: None,
        }
    }
}

impl DocumentState {
    /// The tool frame in effect: the stored one, or the active plane's while the frame follows
    /// it (no frame stored, or source *plane* and not locked).
    pub fn tool_frame(&self) -> ToolFrame {
        let plane = &self.planes[&self.active_plane];
        let follow = ToolFrame {
            source: FrameSource::Plane,
            origin: plane.origin,
            pov: plane.pov(),
            scale: plane.scale,
            locked: false,
        };
        match self.tool_frame {
            Some(f) if f.source != FrameSource::Plane || f.locked => f,
            _ => follow,
        }
    }

    /// Hands out a fresh id.
    pub fn fresh_id(&mut self) -> Id {
        self.next_id += 1;
        Id(self.next_id)
    }

    /// Makes sure that `next_id` stays above an id brought by an operation.
    pub fn reserve(&mut self, id: Id) {
        self.next_id = self.next_id.max(id.0);
    }

    /// The section slab: centred on the active sketch plane, of the section's depth.
    pub fn section_slab(&self) -> Option<Slab> {
        let plane = self.planes.get(&self.active_plane)?;
        Some(self.section.slab_on(plane))
    }

    /// The soft selection's falloff frame: its centre with the active plane's axes.
    pub fn soft_frame(&self) -> Option<Frame> {
        let plane = self.planes.get(&self.active_plane)?;
        Some(self.soft.as_ref()?.frame_on(plane))
    }

    /// The mesh of a body.
    pub fn mesh(&self, body: Id) -> Option<&PolyMesh> {
        match &self.objects.get(&body)?.kind {
            ObjectKind::Body(m) => Some(m),
            _ => None,
        }
    }

    /// Mutable mesh of a body (copy-on-write against undo snapshots).
    pub fn mesh_mut(&mut self, body: Id) -> Option<&mut PolyMesh> {
        match &mut self.objects.get_mut(&body)?.kind {
            ObjectKind::Body(m) => Some(Arc::make_mut(m)),
            _ => None,
        }
    }

    /// The kind of an element, `None` if it does not exist.
    pub fn kind_of(&self, e: &ElementRef) -> Option<Kind> {
        Some(match e {
            ElementRef::Vertex { .. } => Kind::Vertex,
            ElementRef::Edge { .. } => Kind::Edge,
            ElementRef::Face { .. } => Kind::Face,
            ElementRef::Object(id) => match self.objects.get(id)?.kind {
                ObjectKind::Body(_) => Kind::Body,
                ObjectKind::Group => Kind::Group,
                ObjectKind::Instance { .. } => Kind::Instance,
            },
            ElementRef::Plane(_) => Kind::Plane,
            ElementRef::Tag(_) => Kind::Tag,
            ElementRef::Set(_) => Kind::SelectionSet,
            ElementRef::Feature(_) => Kind::Feature,
        })
    }

    /// Whether an element exists (features are checked by the timeline).
    pub fn exists(&self, e: &ElementRef) -> bool {
        match *e {
            ElementRef::Vertex { body, v } => self
                .mesh(body)
                .is_some_and(|m| m.vertices.iter().any(|x| x.id == v)),
            ElementRef::Edge { body, a, b } => {
                self.mesh(body).is_some_and(|m| m.edges().contains(&(a, b)))
            }
            ElementRef::Face { body, f } => self.mesh(body).is_some_and(|m| m.face(f).is_some()),
            ElementRef::Object(id) => self.objects.contains_key(&id),
            ElementRef::Plane(id) => self.planes.contains_key(&id),
            ElementRef::Tag(id) => self.tags.contains_key(&id),
            ElementRef::Set(id) => self.sets.contains_key(&id),
            ElementRef::Feature(_) => true,
        }
    }

    /// An index that answers [`DocumentState::exists`] for many elements at once.
    pub fn existence(&self) -> Existence<'_> {
        Existence {
            st: self,
            meshes: BTreeMap::new(),
        }
    }

    /// Children of a group or definition (or the top level for `None`), in id order.
    pub fn children(&self, parent: Option<Id>) -> Vec<Id> {
        self.objects
            .iter()
            .filter(|(_, o)| o.parent == parent)
            .map(|(id, _)| *id)
            .collect()
    }

    /// The chain of parents of an object, innermost first.
    pub fn ancestors(&self, id: Id) -> Vec<Id> {
        let mut out = Vec::new();
        let mut cur = self.objects.get(&id).and_then(|o| o.parent);
        while let Some(p) = cur {
            if out.contains(&p) {
                break;
            }
            out.push(p);
            cur = self.objects.get(&p).and_then(|o| o.parent);
        }
        out
    }

    /// World placement of an object at the top level or in groups (definitions are placed by
    /// their instances, so the chain stops at a definition).
    pub fn world_transform(&self, id: Id) -> DAffine3 {
        let mut t = self
            .objects
            .get(&id)
            .map_or(DAffine3::IDENTITY, |o| o.transform);
        for p in self.ancestors(id) {
            if let Some(o) = self.objects.get(&p) {
                t = o.transform * t;
            }
        }
        t
    }

    /// Where the children of a group or instance are stored: a group's own id, an instance's
    /// definition. `None` for a body or a missing object.
    pub fn container_of(&self, id: Id) -> Option<Id> {
        match self.objects.get(&id)?.kind {
            ObjectKind::Group => Some(id),
            ObjectKind::Instance { definition } => Some(definition),
            ObjectKind::Body(_) => None,
        }
    }

    /// World placement of an object seen through the open instances `via` (outermost first,
    /// as in an editing path, ROADMAP §7 M3.12). Where the chain of parents reaches a component
    /// definition, it continues through the innermost instance in `via` that places it. Without
    /// one, the placement stays in the definition's frame, like [`Self::world_transform`].
    pub fn world_transform_via(&self, id: Id, via: &[Id]) -> DAffine3 {
        let Some(obj) = self.objects.get(&id) else {
            return DAffine3::IDENTITY;
        };
        let mut t = obj.transform;
        let mut seen = vec![id];
        let mut cur = obj.parent;
        while let Some(p) = cur {
            if let Some(o) = self.objects.get(&p) {
                if seen.contains(&p) {
                    break;
                }
                seen.push(p);
                t = o.transform * t;
                cur = o.parent;
                continue;
            }
            let placed_by = via.iter().rposition(|i| {
                matches!(self.objects.get(i).map(|o| &o.kind),
                         Some(ObjectKind::Instance { definition }) if *definition == p)
            });
            if let Some(k) = placed_by {
                return self.world_transform_via(via[k], &via[..k]) * t;
            }
            break;
        }
        t
    }

    /// World placement of the frame an object's own placement is given in (its parent's),
    /// seen through the open instances `via` (see [`Self::world_transform_via`]).
    pub fn parent_transform_via(&self, id: Id, via: &[Id]) -> DAffine3 {
        match self.objects.get(&id).and_then(|o| o.parent) {
            None => DAffine3::IDENTITY,
            Some(p) if self.objects.contains_key(&p) => self.world_transform_via(p, via),
            Some(definition) => via
                .iter()
                .rposition(|i| {
                    matches!(self.objects.get(i).map(|o| &o.kind),
                             Some(ObjectKind::Instance { definition: d }) if *d == definition)
                })
                .map_or(DAffine3::IDENTITY, |k| {
                    self.world_transform_via(via[k], &via[..k])
                }),
        }
    }

    /// The effective tags of an object: its own and those of its ancestors.
    pub fn effective_tags(&self, id: Id) -> BTreeSet<Id> {
        let mut tags = self
            .objects
            .get(&id)
            .map(|o| o.tags.clone())
            .unwrap_or_default();
        for p in self.ancestors(id) {
            if let Some(o) = self.objects.get(&p) {
                tags.extend(o.tags.iter().copied());
            }
        }
        tags
    }

    /// Whether an object is shown (no hidden tag on it or its ancestors).
    pub fn is_visible(&self, id: Id) -> bool {
        self.effective_tags(id)
            .iter()
            .all(|t| self.tags.get(t).is_none_or(|t| t.visible))
    }

    /// Whether an object is locked by a tag.
    pub fn is_locked(&self, id: Id) -> bool {
        self.effective_tags(id)
            .iter()
            .any(|t| self.tags.get(t).is_some_and(|t| t.locked))
    }

    /// Instances of a definition.
    pub fn instances_of(&self, definition: Id) -> Vec<Id> {
        self.objects
            .iter()
            .filter(|(_, o)| matches!(o.kind, ObjectKind::Instance { definition: d } if d == definition))
            .map(|(id, _)| *id)
            .collect()
    }

    /// Bodies holding the given elements: the owners of vertices, edges and faces, and every
    /// body in or under a selected object.
    pub fn bodies_of(&self, elements: &[ElementRef]) -> BTreeSet<Id> {
        let mut out = BTreeSet::new();
        for e in elements {
            match *e {
                ElementRef::Vertex { body, .. }
                | ElementRef::Edge { body, .. }
                | ElementRef::Face { body, .. } => {
                    out.insert(body);
                }
                ElementRef::Object(id) => {
                    for (b, o) in &self.objects {
                        if matches!(o.kind, ObjectKind::Body(_))
                            && (*b == id || self.ancestors(*b).contains(&id))
                        {
                            out.insert(*b);
                        }
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// Mean world position of the vertices of the given elements (a body or group counts all
    /// its vertices); `None` when they have none.
    pub fn centre_of(&self, elements: &[ElementRef]) -> Option<DVec3> {
        let mut sum = DVec3::ZERO;
        let mut n = 0usize;
        let mut add = |body: Id, ids: &mut dyn Iterator<Item = u32>| {
            let (Some(mesh), t) = (self.mesh(body), self.world_transform(body)) else {
                return;
            };
            for id in ids {
                if let Some(p) = mesh.position(id) {
                    sum += t.transform_point3(p);
                    n += 1;
                }
            }
        };
        for e in elements {
            match *e {
                ElementRef::Vertex { body, v } => add(body, &mut std::iter::once(v)),
                ElementRef::Edge { body, a, b } => add(body, &mut [a, b].into_iter()),
                ElementRef::Face { body, f } => {
                    let verts = self
                        .mesh(body)
                        .and_then(|m| m.face(f))
                        .map(|f| f.verts.clone())
                        .unwrap_or_default();
                    add(body, &mut verts.into_iter());
                }
                ElementRef::Object(_) => {
                    for body in self.bodies_of(std::slice::from_ref(e)) {
                        let ids: Vec<u32> = self
                            .mesh(body)
                            .map(|m| m.vertices.iter().map(|v| v.id).collect())
                            .unwrap_or_default();
                        add(body, &mut ids.into_iter());
                    }
                }
                _ => {}
            }
        }
        (n > 0).then(|| sum / n as f64)
    }

    /// Soft-selection weights of the vertices of `bodies` (every placed body for `None`), in
    /// body and storage order; zero weights included. Bodies inside component definitions are
    /// placed by their instances and are left out. Empty without soft-selection settings.
    pub fn soft_weights(&self, bodies: Option<&BTreeSet<Id>>) -> Vec<(ElementRef, f64)> {
        self.soft_points(bodies)
            .into_iter()
            .map(|(e, _, w)| (e, w))
            .collect()
    }

    /// Like [`Self::soft_weights`], with the world position of each vertex.
    pub fn soft_points(&self, bodies: Option<&BTreeSet<Id>>) -> Vec<(ElementRef, DVec3, f64)> {
        let (Some(soft), Some(frame)) = (&self.soft, self.soft_frame()) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (id, o) in &self.objects {
            let ObjectKind::Body(mesh) = &o.kind else {
                continue;
            };
            let placed = self
                .ancestors(*id)
                .iter()
                .all(|p| self.objects.contains_key(p));
            if !placed || bodies.is_some_and(|b| !b.contains(id)) {
                continue;
            }
            let t = self.world_transform(*id);
            for v in &mesh.vertices {
                let p = t.transform_point3(v.pos);
                out.push((
                    ElementRef::Vertex { body: *id, v: v.id },
                    p,
                    soft.weight_in(&frame, p),
                ));
            }
        }
        out
    }

    /// Whether an element reaches into a slab: some part of it (for an object, of one of its
    /// bodies) lies inside — the *crossing* test of `[MATH-4.2]`, so a box that spans a thin
    /// slab reaches into it though none of its corners do.
    pub fn reaches_into(&self, slab: &Slab, e: &ElementRef) -> bool {
        let inside = |body: Id, ids: &mut dyn Iterator<Item = u32>| {
            let (Some(mesh), t) = (self.mesh(body), self.world_transform(body)) else {
                return false;
            };
            slab.reached_by(
                ids.filter_map(|id| mesh.position(id))
                    .map(|p| t.transform_point3(p)),
            )
        };
        match *e {
            ElementRef::Vertex { body, v } => inside(body, &mut std::iter::once(v)),
            ElementRef::Edge { body, a, b } => inside(body, &mut [a, b].into_iter()),
            ElementRef::Face { body, f } => {
                let verts = self
                    .mesh(body)
                    .and_then(|m| m.face(f))
                    .map(|f| f.verts.clone())
                    .unwrap_or_default();
                inside(body, &mut verts.into_iter())
            }
            ElementRef::Object(_) => self
                .bodies_of(std::slice::from_ref(e))
                .into_iter()
                .any(|b| {
                    let (Some(mesh), t) = (self.mesh(b), self.world_transform(b)) else {
                        return false;
                    };
                    slab.reached_by(mesh.vertices.iter().map(|v| t.transform_point3(v.pos)))
                }),
            _ => false,
        }
    }

    /// Approximate memory use of the meshes (for the undo budget).
    pub fn bytes(&self) -> usize {
        self.objects
            .values()
            .map(|o| match &o.kind {
                ObjectKind::Body(m) => m.bytes(),
                _ => 64,
            })
            .sum()
    }
}

#[cfg(test)]
mod checks;

/// Answers [`DocumentState::exists`] for many elements: each mesh's vertex, edge and face ids
/// are gathered once, on first use. Asking element by element would rebuild a mesh's edge set
/// for every edge, so checking a selection of all edges took time quadratic in its size.
pub struct Existence<'a> {
    st: &'a DocumentState,
    meshes: BTreeMap<Id, Option<MeshIds>>,
}

/// The ids of one mesh's elements.
struct MeshIds {
    vertices: BTreeSet<u32>,
    edges: BTreeSet<EdgeKey>,
    faces: BTreeSet<u32>,
}

impl Existence<'_> {
    /// Whether the element exists, like [`DocumentState::exists`].
    pub fn exists(&mut self, e: &ElementRef) -> bool {
        let Some(body) = e.body() else {
            return self.st.exists(e);
        };
        let st = self.st;
        let ids = self.meshes.entry(body).or_insert_with(|| {
            st.mesh(body).map(|m| MeshIds {
                vertices: m.vertices.iter().map(|v| v.id).collect(),
                edges: m.edges(),
                faces: m.faces.iter().map(|f| f.id).collect(),
            })
        });
        let Some(ids) = ids else {
            return false;
        };
        match *e {
            ElementRef::Vertex { v, .. } => ids.vertices.contains(&v),
            ElementRef::Edge { a, b, .. } => ids.edges.contains(&(a, b)),
            ElementRef::Face { f, .. } => ids.faces.contains(&f),
            _ => self.st.exists(e),
        }
    }
}
