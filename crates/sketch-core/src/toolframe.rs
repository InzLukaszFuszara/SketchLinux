// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: LGPL-3.0-or-later

//! The tool frame of the modelling tools (ROADMAP §3.13): what the Measurements box
//! accepts for it, and the transforms of Move, Rotate, Scale, Mirror and Array in the frame.
//!
//! Every transform is the world transform conjugated by the frame: with `F = [U W N]` and the
//! origin `o`, a local transform `T` acts on a world point as `x' = o + F·T·Fᵀ·(x − o)`.

use glam::{DAffine3, DMat3, DQuat, DVec3};

use crate::frame::Frame;
use crate::pov::{Pov, PovEntry, PovParseError};
use crate::units::{Unit, parse_length_or_percent};

/// An axis of the tool frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Axis {
    /// In-plane "right" axis `U`.
    U,
    /// In-plane "up" axis `W`.
    W,
    /// Normal `N`.
    N,
}

impl Axis {
    /// Parses `u`, `w` or `n` (any case).
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_lowercase().as_str() {
            "u" => Some(Axis::U),
            "w" => Some(Axis::W),
            "n" => Some(Axis::N),
            _ => None,
        }
    }

    /// API name.
    pub fn name(self) -> &'static str {
        match self {
            Axis::U => "u",
            Axis::W => "w",
            Axis::N => "n",
        }
    }

    /// The unit vector of the axis in `frame`.
    pub fn of(self, frame: &Frame) -> DVec3 {
        match self {
            Axis::U => frame.u,
            Axis::W => frame.w,
            Axis::N => frame.n,
        }
    }

    /// The unit vector of the axis in frame coordinates.
    pub fn local(self) -> DVec3 {
        match self {
            Axis::U => DVec3::X,
            Axis::W => DVec3::Y,
            Axis::N => DVec3::Z,
        }
    }
}

/// What the Measurements box holds for the tool frame (ROADMAP §3.13).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FrameEntry {
    /// Frame coordinates `u; w; n` in mm (percent of the scale already converted).
    Coords(DVec3),
    /// An inline override of the vector: `pov 0 0 100`.
    Pov(Pov),
    /// The scale of 100 % in mm: `100 % = 2 m` or `scale 2 m`.
    Scale(f64),
    /// A new origin in world mm: `origin 0; 0; 3 m`.
    Origin(DVec3),
}

impl FrameEntry {
    /// Parses a Measurements entry for a frame with the scale of 100 % `scale` (mm). Lengths
    /// without a unit are in `unit`; `50 %` is half the scale — `[MATH-1.4]`.
    pub fn parse(text: &str, unit: Unit, scale: f64) -> Result<Self, PovParseError> {
        let lowered = text.trim().to_lowercase();
        if lowered.starts_with("pov") {
            return Ok(FrameEntry::Pov(Pov::parse(&lowered)?));
        }
        let entry = PovEntry::parse(text, unit);
        if let Ok(PovEntry {
            pov: None,
            scale: Some(s),
            ..
        }) = entry
        {
            return Ok(FrameEntry::Scale(s));
        }
        if let Ok(PovEntry {
            pov: None,
            origin: Some(o),
            ..
        }) = entry
        {
            return Ok(FrameEntry::Origin(o));
        }
        let sep = if text.contains(';') { ';' } else { ',' };
        let v: Vec<f64> = text
            .split(sep)
            .map(|p| parse_length_or_percent(p, unit, scale).ok())
            .collect::<Option<_>>()
            .ok_or(PovParseError::Coords)?;
        match v.as_slice() {
            [u, w, n] => Ok(FrameEntry::Coords(DVec3::new(*u, *w, *n))),
            _ => Err(PovParseError::Coords),
        }
    }
}

/// Why a transform cannot be built.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum TransformError {
    /// A value is not a finite number.
    #[error("The values must be finite numbers")]
    NotFinite,
    /// A scale factor is zero.
    #[error("A scale factor cannot be zero")]
    ZeroScale,
    /// An array needs at least two items.
    #[error("An array needs at least two items")]
    TooFew,
}

impl TransformError {
    /// The English message id (translated by the UI).
    pub fn message_id(self) -> &'static str {
        match self {
            TransformError::NotFinite => "The values must be finite numbers",
            TransformError::ZeroScale => "A scale factor cannot be zero",
            TransformError::TooFew => "An array needs at least two items",
        }
    }
}

/// The world transform of a local transform `linear` about the frame's origin:
/// `x' = o + F·linear·Fᵀ·(x − o)`.
fn conjugate(frame: &Frame, linear: DMat3) -> DAffine3 {
    let f = frame.matrix();
    let m = f * linear * f.transpose();
    DAffine3::from_mat3_translation(m, frame.origin - m * frame.origin)
}

/// Move by `d` in frame coordinates (mm): `x' = x + F·d` — `[MATH-13.2]`.
pub fn frame_move(frame: &Frame, d: DVec3) -> Result<DAffine3, TransformError> {
    if !d.is_finite() {
        return Err(TransformError::NotFinite);
    }
    Ok(DAffine3::from_translation(frame.matrix() * d))
}

/// Rotate by `degrees` about the axis through the origin (right hand) — `[MATH-13.3]`:
/// `x' = o + R(a, θ)·(x − o)` with `a` the axis in world coordinates.
pub fn frame_rotate(frame: &Frame, axis: Axis, degrees: f64) -> Result<DAffine3, TransformError> {
    if !degrees.is_finite() {
        return Err(TransformError::NotFinite);
    }
    let local = DMat3::from_quat(DQuat::from_axis_angle(axis.local(), degrees.to_radians()));
    Ok(conjugate(frame, local))
}

/// Scale by the factors along `U`, `W`, `N` about the origin — `[MATH-13.4]`:
/// `x' = o + F·diag(s)·Fᵀ·(x − o)`.
pub fn frame_scale(frame: &Frame, factors: DVec3) -> Result<DAffine3, TransformError> {
    if !factors.is_finite() {
        return Err(TransformError::NotFinite);
    }
    if factors.x == 0.0 || factors.y == 0.0 || factors.z == 0.0 {
        return Err(TransformError::ZeroScale);
    }
    Ok(conjugate(frame, DMat3::from_diagonal(factors)))
}

/// Mirror across the `U–W` plane — `[MATH-13.5]`: `x' = x − 2·((x − o)·N)·N`.
pub fn frame_mirror(frame: &Frame) -> DAffine3 {
    conjugate(frame, DMat3::from_diagonal(DVec3::new(1.0, 1.0, -1.0)))
}

/// The transforms of the copies of a linear array along `axis`: copy `k = 1 … count − 1` is
/// moved by `k · spacing` — `[MATH-13.6]`.
pub fn linear_array(
    frame: &Frame,
    axis: Axis,
    count: usize,
    spacing: f64,
) -> Result<Vec<DAffine3>, TransformError> {
    if count < 2 {
        return Err(TransformError::TooFew);
    }
    (1..count)
        .map(|k| frame_move(frame, axis.local() * spacing * k as f64))
        .collect()
}

/// The transforms of the copies of a circular array about `N` through the origin — copy
/// `k = 1 … count − 1` is turned by `k · φ` with `φ = angle / count` for a full turn (±360°,
/// the last copy would lie on the original) and `φ = angle / (count − 1)` otherwise
/// — `[MATH-13.6]`.
pub fn circular_array(
    frame: &Frame,
    count: usize,
    angle: f64,
) -> Result<Vec<DAffine3>, TransformError> {
    if count < 2 {
        return Err(TransformError::TooFew);
    }
    let full = (angle.abs() - 360.0).abs() < 1e-9;
    let step = angle / if full { count } else { count - 1 } as f64;
    (1..count)
        .map(|k| frame_rotate(frame, Axis::N, step * k as f64))
        .collect()
}

/// Rounds an angle (degrees) to the nearest multiple of `step`; a step of 0 (or less, or not
/// finite) leaves it as it is. Used by a dragged rotation.
pub fn snap_angle(degrees: f64, step: f64) -> f64 {
    if step > 0.0 && step.is_finite() {
        (degrees / step).round() * step
    } else {
        degrees
    }
}

/// Parses a plain number, with a decimal comma or point (`2,5`).
pub fn parse_number(text: &str) -> Option<f64> {
    let t = text.trim().replace(',', ".");
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Parses an angle in degrees, with an optional `°` or `deg`.
pub fn parse_angle(text: &str) -> Option<f64> {
    let t = text.trim();
    let t = t
        .strip_suffix('°')
        .or_else(|| t.strip_suffix("deg"))
        .unwrap_or(t);
    parse_number(t)
}

/// Splits an optional leading axis name off an entry: `u 45` → (`U`, `45`).
pub fn split_axis(text: &str) -> (Option<Axis>, &str) {
    let t = text.trim();
    match t.split_once(char::is_whitespace) {
        Some((a, rest)) if Axis::parse(a).is_some() => (Axis::parse(a), rest.trim()),
        _ => (None, t),
    }
}

#[cfg(test)]
#[path = "toolframe/checks.rs"]
mod checks;
