// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: LGPL-3.0-or-later

//! `SketchLinux::Native` — the geometry kernel (`sketch-core`) exposed to Ruby.
//!
//! Scripts use it for fast local geometry; the verification suite uses it for differential
//! tests against the pure-Ruby oracle (ROADMAP §6.2–6.3).

use glam::{DQuat, DVec2, DVec3};
use magnus::{Error, RArray, RHash, Ruby, function, prelude::*};
use sketch_core::camera::{drag_quaternion, orientation_after_drag, slerp, sphere_point};
use sketch_core::section::{clip_distances, plane_section};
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

/// `Plane.frame_from_angles([α, β, γ]) → {"u", "w", "n", "angles"}` (degrees; `angles` read
/// back from the frame) — `[MATH-2.9]`.
fn plane_frame_from_angles(ruby: &Ruby, a: Vec<f64>) -> Result<RHash, Error> {
    let frame = Frame::from_angles(DVec3::ZERO, vec3(ruby, a)?)
        .map_err(|e| arg_error(ruby, e.to_string()))?;
    let hash = ruby.hash_new();
    hash.aset("u", frame.u.to_array().to_vec())?;
    hash.aset("w", frame.w.to_array().to_vec())?;
    hash.aset("n", frame.n.to_array().to_vec())?;
    hash.aset("angles", frame.angles().to_array().to_vec())?;
    Ok(hash)
}

/// `Pov.canonical([mx, my, mz]) → [px, py, pz]` — `[MATH-13.1]`.
fn pov_canonical(ruby: &Ruby, m: Vec<f64>) -> Result<Vec<f64>, Error> {
    let p =
        Pov::canonical_from_normal(vec3(ruby, m)?).map_err(|e| arg_error(ruby, e.to_string()))?;
    Ok(vec![p.x, p.y, p.z])
}

/// `Pov.vector([px, py, pz], s) → [x, y, z]` — `[MATH-1.3]`.
fn pov_vector(ruby: &Ruby, p: Vec<f64>, s: f64) -> Result<Vec<f64>, Error> {
    let v = pov(ruby, p)?
        .vector(s)
        .map_err(|e| arg_error(ruby, e.to_string()))?;
    Ok(v.to_array().to_vec())
}

/// `Pov.percent_length(q, s)` — `[MATH-1.4]`.
fn pov_percent_length(ruby: &Ruby, q: f64, s: f64) -> Result<f64, Error> {
    sketch_core::percent_length(q, s).map_err(|e| arg_error(ruby, e.to_string()))
}

/// `Plane.percent_point(origin, pov, [a, b, c], s) → [x, y, z]` — `[MATH-1.4]` in the frame.
fn plane_percent_point(
    ruby: &Ruby,
    origin: Vec<f64>,
    p: Vec<f64>,
    abc: Vec<f64>,
    s: f64,
) -> Result<Vec<f64>, Error> {
    let frame = Frame::new(vec3(ruby, origin)?, pov(ruby, p)?)
        .map_err(|e| arg_error(ruby, e.to_string()))?;
    let x = frame
        .percent_point(vec3(ruby, abc)?, s)
        .map_err(|e| arg_error(ruby, e.to_string()))?;
    Ok(x.to_array().to_vec())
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

/// `Slab.reached_by?(origin, pov, depth, centred, points)` — the crossing test of `[MATH-4.2]`:
/// some part of a connected element with these vertices lies in the slab.
fn slab_reached_by(
    ruby: &Ruby,
    origin: Vec<f64>,
    p: Vec<f64>,
    depth: f64,
    centred: bool,
    points: Vec<Vec<f64>>,
) -> Result<bool, Error> {
    let mode = if centred {
        SlabMode::Centred
    } else {
        SlabMode::InFront
    };
    let slab = Slab::new(vec3(ruby, origin)?, pov(ruby, p)?, depth, mode)
        .map_err(|e| arg_error(ruby, e.to_string()))?;
    let points = points
        .into_iter()
        .map(|q| vec3(ruby, q))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(slab.reached_by(points))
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

/// `Falloff.soft_distance(centre, pov, radii, point)` — `[MATH-8.2]`.
fn falloff_soft_distance(
    ruby: &Ruby,
    centre: Vec<f64>,
    p: Vec<f64>,
    radii: Vec<f64>,
    point: Vec<f64>,
) -> Result<f64, Error> {
    let frame = Frame::new(vec3(ruby, centre)?, pov(ruby, p)?)
        .map_err(|e| arg_error(ruby, e.to_string()))?;
    Ok(sketch_core::soft_distance(
        &frame,
        vec3(ruby, radii)?,
        vec3(ruby, point)?,
    ))
}

/// `Falloff.ring_in_plane(centre, pov, radii, r, plane_point)` — `[MATH-8.3]`: the ring's
/// centre on the plane and its radius in the first axis' units, or nil when the plane misses.
fn falloff_ring_in_plane(
    ruby: &Ruby,
    centre: Vec<f64>,
    p: Vec<f64>,
    radii: Vec<f64>,
    r: f64,
    plane_point: Vec<f64>,
) -> Result<Option<(Vec<f64>, f64)>, Error> {
    let frame = Frame::new(vec3(ruby, centre)?, pov(ruby, p)?)
        .map_err(|e| arg_error(ruby, e.to_string()))?;
    let radii = vec3(ruby, radii)?;
    let ring = sketch_core::soft_ring_in_plane(&frame, radii, r, vec3(ruby, plane_point)?, 4);
    Ok(ring.map(|pts| {
        let c = pts[..4].iter().copied().sum::<DVec3>() / 4.0;
        (c.to_array().to_vec(), (pts[0] - c).length() / radii.x)
    }))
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

fn quat(ruby: &Ruby, q: Vec<f64>) -> Result<DQuat, Error> {
    match q.as_slice() {
        [w, x, y, z] => Ok(DQuat::from_xyzw(*x, *y, *z, *w)),
        _ => Err(arg_error(ruby, "expected a quaternion [w, x, y, z]")),
    }
}

fn quat_out(q: DQuat) -> Vec<f64> {
    vec![q.w, q.x, q.y, q.z]
}

/// `Camera.sphere_point(px, py, width, height, radius)` — `[MATH-14.1]`.
fn camera_sphere_point(px: f64, py: f64, w: f64, h: f64, r: f64) -> Vec<f64> {
    sphere_point(px, py, w, h, r).to_array().to_vec()
}

/// `Camera.drag_quaternion(p0, p1) → [w, x, y, z]` — `[MATH-14.2]`.
fn camera_drag(ruby: &Ruby, p0: Vec<f64>, p1: Vec<f64>) -> Result<Vec<f64>, Error> {
    Ok(quat_out(drag_quaternion(vec3(ruby, p0)?, vec3(ruby, p1)?)))
}

/// `Camera.orientation_after_drag(q_press, p0, p1)` — `[MATH-14.3]`.
fn camera_after_drag(
    ruby: &Ruby,
    q: Vec<f64>,
    p0: Vec<f64>,
    p1: Vec<f64>,
) -> Result<Vec<f64>, Error> {
    Ok(quat_out(orientation_after_drag(
        quat(ruby, q)?,
        vec3(ruby, p0)?,
        vec3(ruby, p1)?,
    )))
}

/// `Camera.slerp(q0, q1, t)` — `[MATH-14.4]`.
fn camera_slerp(ruby: &Ruby, q0: Vec<f64>, q1: Vec<f64>, t: f64) -> Result<Vec<f64>, Error> {
    Ok(quat_out(slerp(quat(ruby, q0)?, quat(ruby, q1)?, t)))
}

/// `Camera.cube_view(x, y, z) → [w, x, y, z]` — `[MATH-14.6]`.
fn camera_cube_view(ruby: &Ruby, x: i64, y: i64, z: i64) -> Result<Vec<f64>, Error> {
    let c = |v: i64| i8::try_from(v).unwrap_or(i8::MAX);
    sketch_core::CubeView::new(c(x), c(y), c(z))
        .map(|v| quat_out(v.orientation()))
        .ok_or_else(|| arg_error(ruby, "components must be -1, 0 or 1 and not all zero"))
}

/// `Camera.pivot_after_orbit(q_press, q, pivot_press, centre) → [x, y, z]` — `[MATH-14.7]`.
fn camera_pivot_after_orbit(
    ruby: &Ruby,
    q_press: Vec<f64>,
    q: Vec<f64>,
    pivot: Vec<f64>,
    centre: Vec<f64>,
) -> Result<Vec<f64>, Error> {
    Ok(sketch_core::camera::pivot_after_orbit(
        quat(ruby, q_press)?,
        quat(ruby, q)?,
        vec3(ruby, pivot)?,
        vec3(ruby, centre)?,
    )
    .to_array()
    .to_vec())
}

/// `Section.plane_section(positions, triangles, normal, offset) → [[ [x,y,z], … ], …]` — `[MATH-15.1]`.
fn section_plane(
    ruby: &Ruby,
    positions: Vec<Vec<f64>>,
    triangles: Vec<Vec<u32>>,
    normal: Vec<f64>,
    offset: f64,
) -> Result<Vec<Vec<Vec<f64>>>, Error> {
    let mut mesh = sketch_core::TriMesh::default();
    for p in positions {
        mesh.positions.push(vec3(ruby, p)?);
    }
    for t in triangles {
        match t.as_slice() {
            [a, b, c] => mesh.triangles.push([*a, *b, *c]),
            _ => return Err(arg_error(ruby, "triangles must have 3 indices")),
        }
    }
    let loops = plane_section(&mesh, vec3(ruby, normal)?, offset);
    Ok(loops
        .into_iter()
        .map(|l| l.into_iter().map(|p| p.to_array().to_vec()).collect())
        .collect())
}

/// `Section.series_offsets(lo, hi, depth) → [t, …]` or nil — `[MATH-15.3]`.
fn section_series_offsets(lo: f64, hi: f64, depth: f64) -> Option<Vec<f64>> {
    sketch_core::section::series_offsets(lo, hi, depth)
}

/// `Section.level_crossing(a, b, fa, fb, level) → [x, y, z]` or nil — `[MATH-15.4]`.
fn section_level_crossing(
    ruby: &Ruby,
    a: Vec<f64>,
    b: Vec<f64>,
    fa: f64,
    fb: f64,
    level: f64,
) -> Result<Option<Vec<f64>>, Error> {
    Ok(
        sketch_core::section::level_crossing(vec3(ruby, a)?, vec3(ruby, b)?, fa, fb, level)
            .map(|x| x.to_array().to_vec()),
    )
}

/// `Section.clip_distances(origin, pov, depth, centred, point) → [top, bottom]` — `[MATH-15.2]`.
fn section_clip(
    ruby: &Ruby,
    origin: Vec<f64>,
    p: Vec<f64>,
    depth: f64,
    centred: bool,
    point: Vec<f64>,
) -> Result<Vec<f64>, Error> {
    let mode = if centred {
        SlabMode::Centred
    } else {
        SlabMode::InFront
    };
    let slab = Slab::new(vec3(ruby, origin)?, pov(ruby, p)?, depth, mode)
        .map_err(|e| arg_error(ruby, e.to_string()))?;
    let (top, bottom) = clip_distances(&slab, vec3(ruby, point)?);
    Ok(vec![top, bottom])
}

/// `Camera.zoom_at(pivot, orientation, distance, fov_y_deg, factor, px, py, w, h)
/// → [pivot, distance]` — `[MATH-14.5]`.
#[allow(clippy::too_many_arguments)]
fn camera_zoom_at(
    ruby: &Ruby,
    pivot: Vec<f64>,
    q: Vec<f64>,
    distance: f64,
    fov: f64,
    factor: f64,
    pxy: Vec<f64>,
    viewport: Vec<f64>,
) -> Result<(Vec<f64>, f64), Error> {
    let mut cam = sketch_core::Camera {
        pivot: vec3(ruby, pivot)?,
        orientation: quat(ruby, q)?,
        distance,
        fov_y_deg: fov,
        ..sketch_core::Camera::default()
    };
    cam.zoom_at(factor, pxy[0], pxy[1], viewport[0], viewport[1]);
    Ok((cam.pivot.to_array().to_vec(), cam.distance))
}

fn curve_list(ruby: &Ruby, curves: RArray) -> Result<Vec<CubicBezier>, Error> {
    curves
        .into_iter()
        .map(|c| {
            bezier(
                ruby,
                RArray::from_value(c).ok_or_else(|| arg_error(ruby, "curve must be an array"))?,
            )
        })
        .collect()
}

/// Packs `f64` values as little-endian bytes into a Ruby String (one allocation, one copy).
fn packed(ruby: &Ruby, values: &[f64]) -> magnus::RString {
    let mut bytes = Vec::with_capacity(values.len() * 8);
    for v in values {
        bytes.extend_from_slice(&v.to_le_bytes());
    }
    ruby.str_from_slice(&bytes)
}

/// `Bezier.sample_many_packed(curves, chordal_tolerance) → String` of little-endian `f64`
/// pairs `s, t` (unpack with `"E*"`): every curve sampled by the chordal bound `[MATH-6.3]`.
fn bezier_sample_many(ruby: &Ruby, curves: RArray, eps: f64) -> Result<magnus::RString, Error> {
    let cs = curve_list(ruby, curves)?;
    let counts: Vec<usize> = cs.iter().map(|c| c.chordal_segments(eps)).collect();
    let mut values = Vec::with_capacity(counts.iter().map(|n| (n + 1) * 2).sum());
    for (c, n) in cs.iter().zip(counts) {
        for i in 0..=n {
            let p = c.eval(i as f64 / n as f64);
            values.push(p.x);
            values.push(p.y);
        }
    }
    Ok(packed(ruby, &values))
}

/// `Section.total_length_packed(positions_packed, triangles_packed, normal, offset)` — total length
/// of the section outline `[MATH-15.1]`; positions as packed `f64` triples, triangles as packed `u32`.
fn section_total_length(
    ruby: &Ruby,
    positions: magnus::RString,
    triangles: magnus::RString,
    normal: Vec<f64>,
    offset: f64,
) -> Result<f64, Error> {
    // SAFETY: the byte slices are copied before any Ruby code can run.
    let (pb, tb) = unsafe { (positions.as_slice().to_vec(), triangles.as_slice().to_vec()) };
    let f: Vec<f64> = pb
        .chunks_exact(8)
        .map(|c| f64::from_le_bytes(c.try_into().unwrap()))
        .collect();
    let t: Vec<u32> = tb
        .chunks_exact(4)
        .map(|c| u32::from_le_bytes(c.try_into().unwrap()))
        .collect();
    let mesh = sketch_core::TriMesh {
        positions: f
            .chunks_exact(3)
            .map(|p| DVec3::new(p[0], p[1], p[2]))
            .collect(),
        triangles: t.chunks_exact(3).map(|i| [i[0], i[1], i[2]]).collect(),
        edges: Vec::new(),
    };
    Ok(plane_section(&mesh, vec3(ruby, normal)?, offset)
        .iter()
        .map(|l| sketch_core::section::polyline_length(l))
        .sum())
}

/// `Units.parse(text, unit_symbol) → mm` — uses `[MATH-16.1]`.
fn units_parse(ruby: &Ruby, text: String, unit: String) -> Result<f64, Error> {
    let u = sketch_core::Unit::from_symbol(&unit).ok_or_else(|| arg_error(ruby, "unknown unit"))?;
    sketch_core::units::parse_length(&text, u).map_err(|e| arg_error(ruby, e.to_string()))
}

/// `Units.mm_per_unit(unit_symbol)` — `[MATH-16.1]`.
fn units_factor(ruby: &Ruby, unit: String) -> Result<f64, Error> {
    Ok(sketch_core::Unit::from_symbol(&unit)
        .ok_or_else(|| arg_error(ruby, "unknown unit"))?
        .mm_per_unit())
}

/// `Units.format(mm, unit_symbol, decimals, decimal_comma)`.
fn units_format(
    ruby: &Ruby,
    mm: f64,
    unit: String,
    decimals: usize,
    comma: bool,
) -> Result<String, Error> {
    let u = sketch_core::Unit::from_symbol(&unit).ok_or_else(|| arg_error(ruby, "unknown unit"))?;
    Ok(sketch_core::units::format_length(mm, u, decimals, comma))
}

fn constructed(
    ruby: &Ruby,
    r: Result<
        sketch_core::construction::ConstructedPlane,
        sketch_core::construction::ConstructionError,
    >,
) -> Result<RHash, Error> {
    let c = r.map_err(|e| arg_error(ruby, e.message_id()))?;
    let hash = ruby.hash_new();
    hash.aset("origin", c.origin.to_array().to_vec())?;
    hash.aset("normal", c.normal.to_array().to_vec())?;
    let p = c.pov().map_err(|e| arg_error(ruby, e.to_string()))?;
    hash.aset("pov", vec![p.x, p.y, p.z])?;
    Ok(hash)
}

/// `Construction.three_points(a, b, c) → {"origin", "normal", "pov"}` — `[MATH-2.4]`.
fn construction_three_points(
    ruby: &Ruby,
    a: Vec<f64>,
    b: Vec<f64>,
    c: Vec<f64>,
) -> Result<RHash, Error> {
    use sketch_core::construction::three_points;
    constructed(
        ruby,
        three_points(vec3(ruby, a)?, vec3(ruby, b)?, vec3(ruby, c)?),
    )
}

/// `Construction.tangent(face_normal, point)` — `[MATH-2.5]`.
fn construction_tangent(ruby: &Ruby, n: Vec<f64>, p: Vec<f64>) -> Result<RHash, Error> {
    use sketch_core::construction::tangent;
    constructed(ruby, tangent(vec3(ruby, n)?, vec3(ruby, p)?))
}

/// `Construction.angle_to_edge(a, b, reference_normal, degrees)` — `[MATH-2.6]`.
fn construction_angle_to_edge(
    ruby: &Ruby,
    a: Vec<f64>,
    b: Vec<f64>,
    m0: Vec<f64>,
    deg: f64,
) -> Result<RHash, Error> {
    use sketch_core::construction::angle_to_edge;
    constructed(
        ruby,
        angle_to_edge(vec3(ruby, a)?, vec3(ruby, b)?, vec3(ruby, m0)?, deg),
    )
}

/// `Construction.mid_points(a, b)` — `[MATH-2.7]`.
fn construction_mid_points(ruby: &Ruby, a: Vec<f64>, b: Vec<f64>) -> Result<RHash, Error> {
    use sketch_core::construction::mid_points;
    constructed(ruby, mid_points(vec3(ruby, a)?, vec3(ruby, b)?))
}

/// `Construction.mid_faces(p1, n1, p2, n2)` — `[MATH-2.7]`.
fn construction_mid_faces(
    ruby: &Ruby,
    p1: Vec<f64>,
    n1: Vec<f64>,
    p2: Vec<f64>,
    n2: Vec<f64>,
) -> Result<RHash, Error> {
    use sketch_core::construction::mid_faces;
    constructed(
        ruby,
        mid_faces(
            vec3(ruby, p1)?,
            vec3(ruby, n1)?,
            vec3(ruby, p2)?,
            vec3(ruby, n2)?,
        ),
    )
}

/// `Construction.offset(origin, normal, distance)` — `[MATH-2.8]`.
fn construction_offset(ruby: &Ruby, o: Vec<f64>, n: Vec<f64>, d: f64) -> Result<RHash, Error> {
    use sketch_core::construction::offset;
    constructed(ruby, offset(vec3(ruby, o)?, vec3(ruby, n)?, d))
}

/// `Gizmo.axis_parameter(origin, axis, ray_origin, ray_dir) → t | nil` — `[MATH-3.2]`.
fn gizmo_axis_parameter(
    ruby: &Ruby,
    o: Vec<f64>,
    a: Vec<f64>,
    ro: Vec<f64>,
    rd: Vec<f64>,
) -> Result<Option<f64>, Error> {
    use sketch_core::construction::{Ray, axis_parameter};
    let ray = Ray {
        origin: vec3(ruby, ro)?,
        dir: vec3(ruby, rd)?,
    };
    Ok(axis_parameter(vec3(ruby, o)?, vec3(ruby, a)?, ray))
}

/// `Gizmo.ring_angle(origin, axis, [press_origin, press_dir], [now_origin, now_dir]) → degrees
/// | nil` — `[MATH-3.3]`.
fn gizmo_ring_angle(
    ruby: &Ruby,
    o: Vec<f64>,
    a: Vec<f64>,
    press: Vec<Vec<f64>>,
    now: Vec<Vec<f64>>,
) -> Result<Option<f64>, Error> {
    use sketch_core::construction::{Ray, ring_angle};
    let ray = |r: Vec<Vec<f64>>| -> Result<Ray, Error> {
        let mut it = r.into_iter();
        match (it.next(), it.next()) {
            (Some(origin), Some(dir)) => Ok(Ray {
                origin: vec3(ruby, origin)?,
                dir: vec3(ruby, dir)?,
            }),
            _ => Err(arg_error(ruby, "a ray is [origin, direction]")),
        }
    };
    Ok(ring_angle(
        vec3(ruby, o)?,
        vec3(ruby, a)?,
        ray(press)?,
        ray(now)?,
    ))
}

/// `Gizmo.scale_factor(size, distance) → k | nil` — `[MATH-3.4]`: the factor an arrow of the
/// transform gizmo scales by when dragged `distance` along its axis.
fn gizmo_scale_factor(size: f64, distance: f64) -> Option<f64> {
    sketch_core::construction::arrow_scale_factor(size, distance)
}

/// `Camera.look_at_plane(pov, back_now) → [w, x, y, z]` — `[MATH-14.9]`: the view onto the
/// plane from the side of the camera's current back axis `back_now`.
fn camera_look_at_plane(ruby: &Ruby, p: Vec<f64>, back_now: Vec<f64>) -> Result<Vec<f64>, Error> {
    let frame =
        Frame::new(DVec3::ZERO, pov(ruby, p)?).map_err(|e| arg_error(ruby, e.to_string()))?;
    Ok(quat_out(sketch_core::camera::look_at_plane_from(
        &frame,
        vec3(ruby, back_now)?,
    )))
}

/// `ToolFrame.transform(origin, pov, kind, args, point) → [[x, y, z], …]` — the point moved by a
/// tool in the frame: `move` `[u, w, n]` `[MATH-13.2]`, `rotate` `[axis, degrees]` `[MATH-13.3]`,
/// `scale` `[su, sw, sn]` `[MATH-13.4]`, `mirror` `[]` `[MATH-13.5]`, `linear_array`
/// `[axis, count, spacing]` and `circular_array` `[count, angle]` `[MATH-13.6]` (one point per
/// copy). Axes are 0 = U, 1 = W, 2 = N.
fn tool_frame_transform(
    ruby: &Ruby,
    origin: Vec<f64>,
    p: Vec<f64>,
    kind: String,
    args: Vec<f64>,
    point: Vec<f64>,
) -> Result<Vec<Vec<f64>>, Error> {
    use sketch_core::toolframe as tf;
    let frame = Frame::new(vec3(ruby, origin)?, pov(ruby, p)?)
        .map_err(|e| arg_error(ruby, e.to_string()))?;
    let axis = |i: f64| match i as i64 {
        0 => Ok(tf::Axis::U),
        1 => Ok(tf::Axis::W),
        2 => Ok(tf::Axis::N),
        _ => Err(arg_error(ruby, "axis must be 0, 1 or 2")),
    };
    let bad = |e: tf::TransformError| arg_error(ruby, e.to_string());
    let transforms = match (kind.as_str(), args.as_slice()) {
        ("move", [u, w, n]) => vec![tf::frame_move(&frame, DVec3::new(*u, *w, *n)).map_err(bad)?],
        ("rotate", [a, deg]) => vec![tf::frame_rotate(&frame, axis(*a)?, *deg).map_err(bad)?],
        ("scale", [u, w, n]) => vec![tf::frame_scale(&frame, DVec3::new(*u, *w, *n)).map_err(bad)?],
        ("mirror", []) => vec![tf::frame_mirror(&frame)],
        ("linear_array", [a, count, spacing]) => {
            tf::linear_array(&frame, axis(*a)?, *count as usize, *spacing).map_err(bad)?
        }
        ("circular_array", [count, angle]) => {
            tf::circular_array(&frame, *count as usize, *angle).map_err(bad)?
        }
        _ => return Err(arg_error(ruby, format!("unknown transform: {kind}"))),
    };
    let x = vec3(ruby, point)?;
    Ok(transforms
        .iter()
        .map(|t| t.transform_point3(x).to_array().to_vec())
        .collect())
}

/// Defines `SketchLinux::Native` when Ruby requires the extension.
#[magnus::init]
fn init(ruby: &Ruby) -> Result<(), Error> {
    let native = ruby.define_module("SketchLinux")?.define_module("Native")?;
    native.const_set("VERSION", env!("CARGO_PKG_VERSION"))?;

    let plane = native.define_module("Plane")?;
    plane.define_singleton_method("frame", function!(plane_frame, 1))?;
    plane.define_singleton_method("frame_from_angles", function!(plane_frame_from_angles, 1))?;
    let pov_mod = native.define_module("Pov")?;
    pov_mod.define_singleton_method("canonical", function!(pov_canonical, 1))?;
    pov_mod.define_singleton_method("vector", function!(pov_vector, 2))?;
    pov_mod.define_singleton_method("percent_length", function!(pov_percent_length, 2))?;
    plane.define_singleton_method("percent_point", function!(plane_percent_point, 4))?;
    let tool_frame = native.define_module("ToolFrame")?;
    tool_frame.define_singleton_method("transform", function!(tool_frame_transform, 5))?;
    let slab = native.define_module("Slab")?;
    slab.define_singleton_method("contains?", function!(slab_contains, 5))?;
    slab.define_singleton_method("reached_by?", function!(slab_reached_by, 5))?;
    let falloff = native.define_module("Falloff")?;
    falloff.define_singleton_method("weight", function!(falloff_weight, 4))?;
    falloff.define_singleton_method("soft_distance", function!(falloff_soft_distance, 4))?;
    falloff.define_singleton_method("ring_in_plane", function!(falloff_ring_in_plane, 5))?;
    let bez = native.define_module("Bezier")?;
    bez.define_singleton_method("eval", function!(bezier_eval, 2))?;
    bez.define_singleton_method("split", function!(bezier_split, 2))?;
    bez.define_singleton_method("chordal_segments", function!(bezier_chordal, 2))?;
    bez.define_singleton_method("sample_many_packed", function!(bezier_sample_many, 2))?;
    let cam = native.define_module("Camera")?;
    cam.define_singleton_method("sphere_point", function!(camera_sphere_point, 5))?;
    cam.define_singleton_method("drag_quaternion", function!(camera_drag, 2))?;
    cam.define_singleton_method("orientation_after_drag", function!(camera_after_drag, 3))?;
    cam.define_singleton_method("slerp", function!(camera_slerp, 3))?;
    cam.define_singleton_method("zoom_at", function!(camera_zoom_at, 7))?;
    cam.define_singleton_method("cube_view", function!(camera_cube_view, 3))?;
    cam.define_singleton_method("pivot_after_orbit", function!(camera_pivot_after_orbit, 4))?;
    cam.define_singleton_method("look_at_plane", function!(camera_look_at_plane, 2))?;
    let con = native.define_module("Construction")?;
    con.define_singleton_method("three_points", function!(construction_three_points, 3))?;
    con.define_singleton_method("tangent", function!(construction_tangent, 2))?;
    con.define_singleton_method("angle_to_edge", function!(construction_angle_to_edge, 4))?;
    con.define_singleton_method("mid_points", function!(construction_mid_points, 2))?;
    con.define_singleton_method("mid_faces", function!(construction_mid_faces, 4))?;
    con.define_singleton_method("offset", function!(construction_offset, 3))?;
    let gizmo = native.define_module("Gizmo")?;
    gizmo.define_singleton_method("axis_parameter", function!(gizmo_axis_parameter, 4))?;
    gizmo.define_singleton_method("ring_angle", function!(gizmo_ring_angle, 4))?;
    gizmo.define_singleton_method("scale_factor", function!(gizmo_scale_factor, 2))?;
    let units = native.define_module("Units")?;
    units.define_singleton_method("parse", function!(units_parse, 2))?;
    units.define_singleton_method("mm_per_unit", function!(units_factor, 1))?;
    units.define_singleton_method("format", function!(units_format, 4))?;
    let sec = native.define_module("Section")?;
    sec.define_singleton_method("series_offsets", function!(section_series_offsets, 3))?;
    sec.define_singleton_method("level_crossing", function!(section_level_crossing, 5))?;
    sec.define_singleton_method("plane_section", function!(section_plane, 4))?;
    sec.define_singleton_method("clip_distances", function!(section_clip, 5))?;
    sec.define_singleton_method("total_length_packed", function!(section_total_length, 4))?;
    Ok(())
}
