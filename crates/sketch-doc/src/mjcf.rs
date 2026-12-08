// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Physics tags for MuJoCo (MJCF, the MuJoCo Modeling Language).
//!
//! Objects carry optional [`Mjcf`] tags: the geometry's mass or density, friction, collision
//! filters and colour; an inertial override; joints; and sites. The document carries an
//! optional [`MjcfModel`]: gravity, time step, the mesh folder and the actuators. Both are
//! stored in `.skl` files (format version 1, left out while unset) and exported to an MJCF
//! model by [`export`].
//!
//! Lengths in the tags are millimetres in the object's own frame, like the geometry; masses
//! are kilograms, densities kg/m³, inertias kg·m², angles degrees. The export converts lengths
//! to metres.

use glam::DVec3;
use serde::{Deserialize, Serialize};

use crate::model::{DocumentState, Id, ObjectKind};

mod export;

pub use export::{MjcfExport, export, model_name};

/// What is wrong with physics tags or the model; each has a translatable message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MjcfError {
    /// A mass, density, size, gain or time step is not a positive number.
    NotPositive,
    /// Friction, damping or stiffness is negative (or not a number).
    Negative,
    /// Both the mass and the density are given.
    MassAndDensity,
    /// `condim` is not 1, 3, 4 or 6.
    Condim,
    /// A colour component lies outside 0…1.
    Colour,
    /// Geometry properties are given on a group or instance.
    GeometryOnBody,
    /// A joint, site or actuator has no name or one used twice.
    Name,
    /// A joint axis has zero length.
    Axis,
    /// A range's lower end is not below its upper end.
    Range,
    /// A free joint is not alone or not on a top-level object.
    FreeJoint,
    /// An actuator drives a joint that does not exist.
    MissingJoint,
    /// A group or instance is scaled or sheared, which MJCF bodies cannot be.
    NotRigid,
}

impl MjcfError {
    /// English message, also used as the translation message id.
    pub fn message_id(self) -> &'static str {
        match self {
            MjcfError::NotPositive => {
                "Masses, densities, sizes, gains and the time step must be positive"
            }
            MjcfError::Negative => "Friction, damping and stiffness must not be negative",
            MjcfError::MassAndDensity => "Give either the mass or the density, not both",
            MjcfError::Condim => "The contact dimension must be 1, 3, 4 or 6",
            MjcfError::Colour => "Colour components must lie between 0 and 1",
            MjcfError::GeometryOnBody => {
                "Mass, density, friction, collisions and colour apply to bodies only"
            }
            MjcfError::Name => "Joints, sites and actuators need names, each used only once",
            MjcfError::Axis => "A joint axis must not have zero length",
            MjcfError::Range => "A range needs its lower end below its upper end",
            MjcfError::FreeJoint => {
                "A free joint must be the only joint of an object at the top level"
            }
            MjcfError::MissingJoint => "An actuator drives a joint that does not exist",
            MjcfError::NotRigid => {
                "Groups and components exported to MuJoCo must not be scaled or sheared"
            }
        }
    }
}

/// The kind of a joint (`<joint type="…">`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JointKind {
    /// Turns about the axis; range in degrees.
    Hinge,
    /// Slides along the axis; range in millimetres.
    Slide,
    /// Turns freely about the point; range is the largest angle in degrees.
    Ball,
    /// Moves freely (six degrees of freedom); top-level objects only.
    Free,
}

impl JointKind {
    /// Every kind, in menu order.
    pub const ALL: [JointKind; 4] = [
        JointKind::Hinge,
        JointKind::Slide,
        JointKind::Ball,
        JointKind::Free,
    ];

    /// The MJCF name (`hinge`, `slide`, `ball`, `free`).
    pub fn name(self) -> &'static str {
        match self {
            JointKind::Hinge => "hinge",
            JointKind::Slide => "slide",
            JointKind::Ball => "ball",
            JointKind::Free => "free",
        }
    }

    /// Parses an MJCF name.
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.name() == s)
    }
}

fn axis_z() -> DVec3 {
    DVec3::Z
}

/// A joint of an object: how its body moves relative to its parent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Joint {
    /// Name, unique among the object's joints.
    pub name: String,
    /// Hinge, slide, ball or free.
    pub kind: JointKind,
    /// Where it sits, in millimetres in the object's frame.
    #[serde(default)]
    pub pos: DVec3,
    /// Its axis in the object's frame (hinge and slide).
    #[serde(default = "axis_z")]
    pub axis: DVec3,
    /// Limits: degrees (hinge, ball: `[0, largest angle]`) or millimetres (slide).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<[f64; 2]>,
    /// Damping (N·s/m or N·m·s/rad).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub damping: f64,
    /// Stiffness (N/m or N·m/rad).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub stiffness: f64,
}

impl Joint {
    /// A joint of `kind` at the object's origin, along Z, without limits.
    pub fn new(name: &str, kind: JointKind) -> Self {
        Self {
            name: name.into(),
            kind,
            pos: DVec3::ZERO,
            axis: DVec3::Z,
            range: None,
            damping: 0.0,
            stiffness: 0.0,
        }
    }
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

/// A named point on an object (`<site>`), e.g. for sensors.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Site {
    /// Name, unique among the object's sites.
    pub name: String,
    /// Where it sits, in millimetres in the object's frame.
    #[serde(default)]
    pub pos: DVec3,
    /// Radius of its sphere in millimetres.
    pub size: f64,
}

/// Mass properties given instead of those MuJoCo computes from the geometry (`<inertial>`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Inertial {
    /// Centre of mass, in millimetres in the object's frame.
    #[serde(default)]
    pub pos: DVec3,
    /// Mass in kilograms.
    pub mass: f64,
    /// Principal moments of inertia in kg·m².
    pub diag_inertia: DVec3,
}

/// The physics tags of one object. Every field is optional; MuJoCo's defaults apply to what
/// is left out.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Mjcf {
    /// Mass of a body's geometry in kilograms (instead of the density).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mass: Option<f64>,
    /// Density of a body's geometry in kg/m³ (MuJoCo: 1000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub density: Option<f64>,
    /// Sliding, torsional and rolling friction (MuJoCo: 1, 0.005, 0.0001).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub friction: Option<[f64; 3]>,
    /// Collision type bits (MuJoCo: 1; 0 never collides).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contype: Option<u32>,
    /// Collision affinity bits (MuJoCo: 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conaffinity: Option<u32>,
    /// Contact dimension: 1, 3, 4 or 6 (MuJoCo: 3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condim: Option<u8>,
    /// Colour, red, green, blue and alpha from 0 to 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rgba: Option<[f64; 4]>,
    /// Mass properties given by hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inertial: Option<Inertial>,
    /// Joints to the parent.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub joints: Vec<Joint>,
    /// Named points.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sites: Vec<Site>,
}

fn positive(v: f64) -> Result<(), MjcfError> {
    if v.is_finite() && v > 0.0 {
        Ok(())
    } else {
        Err(MjcfError::NotPositive)
    }
}

fn not_negative(v: f64) -> Result<(), MjcfError> {
    if v.is_finite() && v >= 0.0 {
        Ok(())
    } else {
        Err(MjcfError::Negative)
    }
}

fn range(r: Option<[f64; 2]>) -> Result<(), MjcfError> {
    match r {
        Some([lo, hi]) if !(lo.is_finite() && hi.is_finite() && lo < hi) => Err(MjcfError::Range),
        _ => Ok(()),
    }
}

fn unique_names<'a>(names: impl IntoIterator<Item = &'a str>) -> Result<(), MjcfError> {
    let mut seen = std::collections::BTreeSet::new();
    for n in names {
        if n.trim().is_empty() || !seen.insert(n) {
            return Err(MjcfError::Name);
        }
    }
    Ok(())
}

impl Mjcf {
    /// Whether no tag is set (the object is exported with MuJoCo's defaults).
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Whether any geometry property (mass, density, friction, collisions, colour) is set.
    pub fn has_geometry(&self) -> bool {
        self.mass.is_some()
            || self.density.is_some()
            || self.friction.is_some()
            || self.contype.is_some()
            || self.conaffinity.is_some()
            || self.condim.is_some()
            || self.rgba.is_some()
    }

    /// Checks the tags of an object of `kind` at the top level (`top`) or not.
    pub fn validate(&self, kind: &ObjectKind, top: bool) -> Result<(), MjcfError> {
        if self.has_geometry() && !matches!(kind, ObjectKind::Body(_)) {
            return Err(MjcfError::GeometryOnBody);
        }
        if self.mass.is_some() && self.density.is_some() {
            return Err(MjcfError::MassAndDensity);
        }
        if let Some(m) = self.mass {
            positive(m)?;
        }
        if let Some(d) = self.density {
            positive(d)?;
        }
        if let Some(f) = self.friction {
            f.into_iter().try_for_each(not_negative)?;
        }
        if self.condim.is_some_and(|c| ![1, 3, 4, 6].contains(&c)) {
            return Err(MjcfError::Condim);
        }
        if self
            .rgba
            .is_some_and(|c| c.iter().any(|v| !(0.0..=1.0).contains(v)))
        {
            return Err(MjcfError::Colour);
        }
        if let Some(i) = self.inertial {
            if !i.pos.is_finite() {
                return Err(MjcfError::Range);
            }
            positive(i.mass)?;
            [i.diag_inertia.x, i.diag_inertia.y, i.diag_inertia.z]
                .into_iter()
                .try_for_each(positive)?;
        }
        unique_names(self.joints.iter().map(|j| j.name.as_str()))?;
        for j in &self.joints {
            if !j.pos.is_finite() {
                return Err(MjcfError::Range);
            }
            if !j.axis.is_finite() || j.axis.length() < 1e-12 {
                return Err(MjcfError::Axis);
            }
            range(j.range)?;
            not_negative(j.damping)?;
            not_negative(j.stiffness)?;
            if j.kind == JointKind::Free && (self.joints.len() > 1 || !top) {
                return Err(MjcfError::FreeJoint);
            }
        }
        unique_names(self.sites.iter().map(|s| s.name.as_str()))?;
        for s in &self.sites {
            if !s.pos.is_finite() {
                return Err(MjcfError::Range);
            }
            positive(s.size)?;
        }
        Ok(())
    }
}

/// How an actuator drives its joint (`<motor>`, `<position>`, `<velocity>`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActuatorKind {
    /// A force or torque.
    Motor,
    /// A position servo with gain `kp`.
    Position {
        /// Position gain.
        kp: f64,
    },
    /// A velocity servo with gain `kv`.
    Velocity {
        /// Velocity gain.
        kv: f64,
    },
}

fn one() -> f64 {
    1.0
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_one(v: &f64) -> bool {
    *v == 1.0
}

/// An actuator driving a joint of an object.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Actuator {
    /// Name, unique among the actuators.
    pub name: String,
    /// Motor, position or velocity.
    pub kind: ActuatorKind,
    /// The object that has the joint.
    pub object: Id,
    /// The joint's name.
    pub joint: String,
    /// Gear ratio.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub gear: f64,
    /// Limits of the control input.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ctrlrange: Option<[f64; 2]>,
}

fn gravity() -> DVec3 {
    DVec3::new(0.0, 0.0, -9.81)
}

fn timestep() -> f64 {
    0.002
}

fn meshdir() -> String {
    "meshes".into()
}

/// Model-wide MJCF settings (`<option>`, `<compiler>`) and the actuators.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MjcfModel {
    /// Gravity in m/s².
    #[serde(default = "gravity")]
    pub gravity: DVec3,
    /// Simulation time step in seconds.
    #[serde(default = "timestep")]
    pub timestep: f64,
    /// Folder of the exported meshes, next to the model.
    #[serde(default = "meshdir")]
    pub meshdir: String,
    /// Actuators.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actuators: Vec<Actuator>,
}

impl Default for MjcfModel {
    fn default() -> Self {
        Self {
            gravity: gravity(),
            timestep: timestep(),
            meshdir: meshdir(),
            actuators: Vec::new(),
        }
    }
}

impl MjcfModel {
    /// Checks the settings and that every actuator drives an existing joint.
    pub fn validate(&self, st: &DocumentState) -> Result<(), MjcfError> {
        if !self.gravity.is_finite() {
            return Err(MjcfError::Range);
        }
        positive(self.timestep)?;
        let dir = self.meshdir.trim();
        if dir.is_empty() || dir.contains("..") || dir.starts_with('/') {
            return Err(MjcfError::Name);
        }
        unique_names(self.actuators.iter().map(|a| a.name.as_str()))?;
        for a in &self.actuators {
            match a.kind {
                ActuatorKind::Motor => {}
                ActuatorKind::Position { kp: g } | ActuatorKind::Velocity { kv: g } => {
                    positive(g)?;
                }
            }
            if !a.gear.is_finite() || a.gear == 0.0 {
                return Err(MjcfError::NotPositive);
            }
            range(a.ctrlrange)?;
            let has_joint = st
                .objects
                .get(&a.object)
                .and_then(|o| o.mjcf.as_deref())
                .is_some_and(|m| m.joints.iter().any(|j| j.name == a.joint));
            if !has_joint {
                return Err(MjcfError::MissingJoint);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod checks;
