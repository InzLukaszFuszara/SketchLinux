// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: LGPL-3.0-or-later

//! `SketchLinux::Native` — the geometry kernel (`sketch-core`) exposed to Ruby.
//!
//! Scripts use it for fast local geometry; the verification suite uses it for differential
//! tests against the pure-Ruby oracle (ROADMAP §6.2–6.3).

use glam::{DVec2, DVec3};
use magnus::{Error, RArray, RHash, Ruby, function, prelude::*};
use sketch_core::{CubicBezier, Falloff, Frame, Pov, Slab, SlabMode};

fn arg_error(ruby: &Ruby, message: impl Into<String>) -> Error {
    Error::new(ruby.exception_arg_error(), message.into())
}

fn vec3(ruby: &Ruby, v: Vec<f64>) -> Result<DVec3, Error> {
    match v.as_slice() {
        [x, y, z] => Ok(DVec3::new(*x, *y, *z)),
        _ => Err(arg_error(ruby, "expected an array of 3 numbers")),
    }
}

fn pov(ruby: &Ruby, v: Vec<f64>) -> Result<Pov, Error> {
    let p = vec3(ruby, v)?;
    Ok(Pov::new(p.x, p.y, p.z))
}

/// `Plane.frame([px, py, pz]) → {"u"=>[…], "w"=>[…], "n"=>[…]}` — `[MATH-2.1]`, `[MATH-3.1]`.
fn plane_frame(ruby: &Ruby, p: Vec<f64>) -> Result<RHash, Error> {
    let frame =
        Frame::new(DVec3::ZERO, pov(ruby, p)?).map_err(|e| arg_error(ruby, e.to_string()))?;
    let hash = ruby.hash_new();
    hash.aset("u", frame.u.to_array().to_vec())?;
    hash.aset("w", frame.w.to_array().to_vec())?;
    hash.aset("n", frame.n.to_array().to_vec())?;
    Ok(hash)
}

/// `Pov.canonical([mx, my, mz]) → [px, py, pz]` — `[MATH-13.1]`.
fn pov_canonical(ruby: &Ruby, m: Vec<f64>) -> Result<Vec<f64>, Error> {
    let p =
        Pov::canonical_from_normal(vec3(ruby, m)?).map_err(|e| arg_error(ruby, e.to_string()))?;
    Ok(vec![p.x, p.y, p.z])
}

/// `Slab.contains?(origin, pov, depth, centred, point)` — `[MATH-4.1]`.
fn slab_contains(
    ruby: &Ruby,
    origin: Vec<f64>,
    p: Vec<f64>,
    depth: f64,
    centred: bool,
    point: Vec<f64>,
) -> Result<bool, Error> {
    let mode = if centred {
        SlabMode::Centred
    } else {
        SlabMode::InFront
    };
    let slab = Slab::new(vec3(ruby, origin)?, pov(ruby, p)?, depth, mode)
        .map_err(|e| arg_error(ruby, e.to_string()))?;
    Ok(slab.contains(vec3(ruby, point)?))
}

/// `Falloff.weight(profile, d, r_in, r_out)` — `[MATH-8.1]`.
fn falloff_weight(
    ruby: &Ruby,
    profile: String,
    d: f64,
    r_in: f64,
    r_out: f64,
) -> Result<f64, Error> {
    let f = match profile.as_str() {
        "smoothstep" => Falloff::Smoothstep,
        "cosine" => Falloff::Cosine,
        "gaussian" => Falloff::Gaussian,
        "linear" => Falloff::Linear,
        "constant" => Falloff::Constant,
        other => return Err(arg_error(ruby, format!("unknown falloff profile: {other}"))),
    };
    Ok(f.weight(d, r_in, r_out))
}

fn bezier(ruby: &Ruby, points: RArray) -> Result<CubicBezier, Error> {
    let pts: Vec<Vec<f64>> = points.to_vec()?;
    if pts.len() != 4 || pts.iter().any(|p| p.len() != 2) {
        return Err(arg_error(ruby, "expected 4 control points [s, t]"));
    }
    let p = |i: usize| DVec2::new(pts[i][0], pts[i][1]);
    Ok(CubicBezier::new(p(0), p(1), p(2), p(3)))
}

/// `Bezier.eval(control_points, t) → [s, t]`.
fn bezier_eval(ruby: &Ruby, points: RArray, t: f64) -> Result<Vec<f64>, Error> {
    Ok(bezier(ruby, points)?.eval(t).to_array().to_vec())
}

/// `Bezier.chordal_segments(control_points, eps)` — `[MATH-6.3]`.
fn bezier_chordal(ruby: &Ruby, points: RArray, eps: f64) -> Result<usize, Error> {
    Ok(bezier(ruby, points)?.chordal_segments(eps))
}

/// `Bezier.split(control_points, t) → [left, right]` — `[MATH-5.1]`.
fn bezier_split(ruby: &Ruby, points: RArray, t: f64) -> Result<Vec<Vec<Vec<f64>>>, Error> {
    let (l, r) = bezier(ruby, points)?.split(t);
    let to = |c: CubicBezier| {
        c.p.iter()
            .map(|p| p.to_array().to_vec())
            .collect::<Vec<_>>()
    };
    Ok(vec![to(l), to(r)])
}

/// Defines `SketchLinux::Native` when Ruby requires the extension.
#[magnus::init]
fn init(ruby: &Ruby) -> Result<(), Error> {
    let native = ruby.define_module("SketchLinux")?.define_module("Native")?;
    native.const_set("VERSION", env!("CARGO_PKG_VERSION"))?;

    let plane = native.define_module("Plane")?;
    plane.define_singleton_method("frame", function!(plane_frame, 1))?;
    let pov_mod = native.define_module("Pov")?;
    pov_mod.define_singleton_method("canonical", function!(pov_canonical, 1))?;
    let slab = native.define_module("Slab")?;
    slab.define_singleton_method("contains?", function!(slab_contains, 5))?;
    let falloff = native.define_module("Falloff")?;
    falloff.define_singleton_method("weight", function!(falloff_weight, 4))?;
    let bez = native.define_module("Bezier")?;
    bez.define_singleton_method("eval", function!(bezier_eval, 2))?;
    bez.define_singleton_method("split", function!(bezier_split, 2))?;
    bez.define_singleton_method("chordal_segments", function!(bezier_chordal, 2))?;
    Ok(())
}
