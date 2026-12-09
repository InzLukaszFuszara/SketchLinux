// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the renderer draws: the scene description, section display modes, themes and the
//! elements that can be picked, hovered and selected (ROADMAP §3.15).

use glam::DVec3;
use sketch_core::{Camera, Frame, Slab, TriMesh};

/// Section display mode (ROADMAP §3.15).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SectionMode {
    /// Normal rendering.
    #[default]
    Off,
    /// Inside highlighted, outside dimmed.
    Highlight,
    /// Outside translucent, inside highlighted.
    XRay,
    /// Everything above the slab hidden.
    Cut,
    /// Only the slab content visible.
    Slab,
}

impl SectionMode {
    /// All modes in UI order.
    pub const ALL: [SectionMode; 5] = [
        SectionMode::Off,
        SectionMode::Highlight,
        SectionMode::XRay,
        SectionMode::Cut,
        SectionMode::Slab,
    ];

    /// English name (message id) and API name.
    pub fn name(self) -> &'static str {
        match self {
            SectionMode::Off => "Off",
            SectionMode::Highlight => "Highlight",
            SectionMode::XRay => "X-ray",
            SectionMode::Cut => "Cut",
            SectionMode::Slab => "Slab",
        }
    }

    /// The mode drawn for a stored mode name with *isolate* on or off: isolating shows only
    /// what is inside the slab, as the Slab mode does (ROADMAP §7 M3.5).
    pub fn effective(name: &str, isolate: bool) -> Self {
        match Self::parse(name).unwrap_or(SectionMode::Off) {
            SectionMode::Off => SectionMode::Off,
            _ if isolate => SectionMode::Slab,
            m => m,
        }
    }

    /// Parses an API name (case-insensitive).
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|m| m.name().eq_ignore_ascii_case(name))
    }

    /// The next mode (cycling shortcut).
    pub fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }

    pub(crate) fn index(self) -> f32 {
        self as u8 as f32
    }
}

/// Where an element lies relative to the slab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Region {
    /// `δ` above the upper bound.
    Above,
    /// Inside the slab.
    Inside,
    /// `δ` below the lower bound.
    Below,
}

/// How an element is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// Ordinary shading.
    Normal,
    /// Faded towards the background.
    Dimmed,
    /// See-through.
    Translucent,
    /// Accent colour, see-through highlight of its edges where applicable.
    Highlighted,
    /// Not drawn and not pickable.
    Hidden,
}

impl Style {
    /// API name.
    pub fn name(self) -> &'static str {
        match self {
            Style::Normal => "normal",
            Style::Dimmed => "dimmed",
            Style::Translucent => "translucent",
            Style::Highlighted => "highlighted",
            Style::Hidden => "hidden",
        }
    }
}

impl SectionMode {
    /// The table of ROADMAP §3.15; `shaders/scene.wgsl` implements the same table.
    pub fn style(self, region: Region) -> Style {
        use Region::*;
        match (self, region) {
            (SectionMode::Off, _) => Style::Normal,
            (_, Inside) => Style::Highlighted,
            (SectionMode::Highlight, _) => Style::Dimmed,
            (SectionMode::XRay, _) => Style::Translucent,
            (SectionMode::Cut, Above) => Style::Hidden,
            (SectionMode::Cut, Below) => Style::Normal,
            (SectionMode::Slab, _) => Style::Hidden,
        }
    }
}

/// Light or dark style, following the system (libadwaita) style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Theme {
    /// Adwaita light.
    #[default]
    Light,
    /// Adwaita dark.
    Dark,
}

impl Theme {
    /// Background (view) colour.
    pub fn background(self) -> [f32; 3] {
        match self {
            Theme::Light => [0.965, 0.961, 0.957],
            Theme::Dark => [0.141, 0.141, 0.149],
        }
    }

    /// Background as 8-bit RGB (for coverage measurements).
    pub fn background_rgb8(self) -> [u8; 3] {
        self.background().map(|c| (c * 255.0).round() as u8)
    }

    /// Section fill of the caps: Okabe–Ito blue, safe for colour-blind viewers next to the
    /// orange of the inside highlight; the caps are hatched as well, so they never rely on
    /// colour alone.
    pub fn section_fill(self) -> [f32; 4] {
        match self {
            Theme::Light => [0.0, 0.447, 0.698, 1.0],
            Theme::Dark => [0.337, 0.706, 0.914, 1.0],
        }
    }

    pub(crate) fn grid(self) -> [f32; 4] {
        match self {
            Theme::Light => [0.80, 0.80, 0.82, 1.0],
            Theme::Dark => [0.30, 0.30, 0.33, 1.0],
        }
    }

    pub(crate) fn silhouette(self) -> [f32; 4] {
        match self {
            Theme::Light => [0.10, 0.12, 0.16, 1.0],
            Theme::Dark => [0.02, 0.02, 0.03, 1.0],
        }
    }

    pub(crate) fn curve(self) -> [f32; 4] {
        match self {
            Theme::Light => [0.10, 0.30, 0.66, 1.0],
            Theme::Dark => [0.55, 0.75, 1.0, 1.0],
        }
    }
}

/// Kind of a pickable element.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ElementKind {
    /// A mesh vertex (index into `positions`).
    Vertex,
    /// A drawn mesh edge (index into `edges`).
    Edge,
    /// A mesh triangle (index into `triangles`).
    Face,
    /// A curve (index into the scene's curves).
    Curve,
}

impl ElementKind {
    /// API name.
    pub fn name(self) -> &'static str {
        match self {
            ElementKind::Vertex => "vertex",
            ElementKind::Edge => "edge",
            ElementKind::Face => "face",
            ElementKind::Curve => "curve",
        }
    }

    /// Parses an API name.
    pub fn parse(name: &str) -> Option<Self> {
        [Self::Vertex, Self::Edge, Self::Face, Self::Curve]
            .into_iter()
            .find(|k| k.name() == name)
    }
}

/// A pickable element of the scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Element {
    /// What it is.
    pub kind: ElementKind,
    /// Index within its kind.
    pub index: u32,
}

/// Result of picking at a pixel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pick {
    /// The picked element.
    pub element: Element,
    /// World point: the surface point under the cursor (depth buffer), the vertex itself or the
    /// point of the edge or curve nearest to the cursor.
    pub point: DVec3,
}

/// Soft selection drawn over the model (ROADMAP §3.8): weighted points as heat-map markers,
/// seen through the model, and the inner and outer radius rings.
#[derive(Debug, Clone, Copy)]
pub struct SoftOverlay<'a> {
    /// World positions with their weights; points with weight 0 are not drawn.
    pub points: &'a [(DVec3, f64)],
    /// Falloff frame: centre and axes.
    pub frame: Frame,
    /// Inner and outer radius (mm).
    pub radii: [f64; 2],
    /// Ellipsoid factors along `U`, `W`, `N`.
    pub axes: DVec3,
    /// While a section is shown, a point of the section plane (the active plane, with the
    /// frame's normal): the rings are drawn where the falloff cuts it (`[MATH-8.3]`).
    pub section: Option<DVec3>,
}

/// The see-through items of the selection and the active tool (ROADMAP §3.15 *Rules*).
#[derive(Debug, Clone, Copy, Default)]
pub struct SeeThroughOverlay<'a> {
    /// Selected elements outside the current slab: "selected elsewhere" diamonds.
    pub elsewhere: &'a [DVec3],
    /// A previewed move: each affected point's place before and after, with its weight.
    pub moves: &'a [(DVec3, DVec3, f64)],
    /// Earlier slab positions from the selection history.
    pub ghosts: &'a [Slab],
}

/// What to draw.
pub struct Scene<'a> {
    /// The object.
    pub mesh: &'a TriMesh,
    /// The camera.
    pub camera: &'a Camera,
    /// Active section slab, if any.
    pub slab: Option<Slab>,
    /// Section display mode.
    pub mode: SectionMode,
    /// Floor grid and axes.
    pub grid: bool,
    /// Grid spacing in millimetres (10 mm metric, 25.4 mm US).
    pub grid_spacing: f64,
    /// Active sketch plane, drawn as its own grid unless it is the floor plan.
    pub plane: Option<Frame>,
    /// Draw the active plane's grid (it follows the plane; off hides it).
    pub plane_grid: bool,
    /// Width (along U) and height (along W) of the active plane in mm, centred on its origin;
    /// `None` sizes it to the model. A sized floor plan is drawn too.
    pub plane_size: Option<glam::DVec2>,
    /// Draw the plane gizmo (U, W, N arrows and tilt rings) at the plane's origin.
    pub gizmo: bool,
    /// Where the gizmo is drawn instead of the plane (the section slab's frame).
    pub gizmo_frame: Option<Frame>,
    /// The gizmo also has a ring about `N` (the transform gizmo of the Modify tab).
    pub gizmo_turn: bool,
    /// The gizmo handle under the pointer, drawn highlighted.
    pub gizmo_hover: Option<sketch_core::construction::GizmoHandle>,
    /// Curves as world-space polylines.
    pub curves: &'a [Vec<DVec3>],
    /// Selected elements (outline + tint).
    pub selected: &'a [Element],
    /// Triangles outside an open group or component (ROADMAP §7 M3.12), faded towards the
    /// background.
    pub dimmed: &'a [u32],
    /// Element under the pointer (pre-highlight of what a click would pick).
    pub hovered: Option<Element>,
    /// Light or dark style.
    pub theme: Theme,
    /// Sky and ground with the horizon line.
    pub horizon: bool,
    /// Silhouette lines.
    pub silhouettes: bool,
    /// Soft-selection heat map and radius rings.
    pub soft: Option<SoftOverlay<'a>>,
    /// Selected elsewhere, move preview and slab ghosts.
    pub see_through: SeeThroughOverlay<'a>,
    /// Changes whenever `mesh` or `curves` change; GPU buffers are cached per revision.
    /// `0` disables caching.
    pub revision: u64,
}

impl<'a> Scene<'a> {
    /// A scene with defaults: grid, horizon and silhouettes on, light theme, no section.
    pub fn new(mesh: &'a TriMesh, camera: &'a Camera) -> Self {
        Self {
            mesh,
            camera,
            slab: None,
            mode: SectionMode::Off,
            grid: true,
            grid_spacing: 10.0,
            plane: None,
            plane_grid: true,
            plane_size: None,
            gizmo: false,
            gizmo_frame: None,
            gizmo_turn: false,
            gizmo_hover: None,
            curves: &[],
            selected: &[],
            dimmed: &[],
            hovered: None,
            theme: Theme::Light,
            horizon: true,
            silhouettes: true,
            soft: None,
            see_through: SeeThroughOverlay::default(),
            revision: 0,
        }
    }
}
