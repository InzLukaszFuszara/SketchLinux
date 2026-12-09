// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: LGPL-3.0-or-later

//! Geometry kernel of SketchLinux.
//!
//! Every public function implements a normative formula from `ROADMAP.md` §3; the formula ID
//! (e.g. `[MATH-2.1]`) is given in its documentation and is verified independently by the
//! pure-Ruby oracle in `verification/`.

pub mod bezier;
pub mod camera;
pub mod construction;
pub mod falloff;
pub mod frame;
pub mod mesh;
pub mod pov;
pub mod section;
pub mod slab;
pub mod toolframe;
pub mod units;

pub use bezier::CubicBezier;
pub use camera::{Camera, CubeView, OrbitMode, StandardView};
pub use falloff::{
    Falloff, ring_radius_at, ring_radius_in_plane, ring_radius_on_ray, soft_distance, soft_ring,
    soft_ring_in_plane,
};
pub use frame::Frame;
pub use mesh::TriMesh;
pub use pov::{
    METRE_PRESETS, Pov, PovEntry, PovError, PovParseError, Tilt, check_scale, default_scale,
    nudge_step, parse_angles, percent_length,
};
pub use slab::{Slab, SlabMode};
pub use toolframe::{Axis, FrameEntry, TransformError};
pub use units::{AngleUnit, Unit, UnitError};

/// Lengths below this value (in model units, millimetres) are treated as zero.
pub const EPSILON: f64 = 1e-12;
