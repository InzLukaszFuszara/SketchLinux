// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Construction planes (ROADMAP §3.1, §7 M3.4): planes built from other elements. A construction
//! plane keeps references to its inputs and follows them: it is recomputed after every edit,
//! and flagged as *broken* when an input disappears or no longer gives a plane.

use glam::DVec3;
use serde::{Deserialize, Serialize};
use sketch_core::construction::{self as c, ConstructedPlane};

use crate::model::{DocumentState, Id};
use crate::ops::DocError;
use crate::polymesh::edge_key;

/// An input of a construction: a fixed point or an element the plane follows.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Input {
    /// A fixed point in world coordinates (mm).
    Point(DVec3),
    /// A mesh vertex.
    Vertex {
        /// Owning body.
        body: Id,
        /// Vertex id.
        v: u32,
    },
    /// A mesh edge.
    Edge {
        /// Owning body.
        body: Id,
        /// One end.
        a: u32,
        /// The other end.
        b: u32,
    },
    /// A mesh face.
    Face {
        /// Owning body.
        body: Id,
        /// Face id.
        f: u32,
    },
    /// A sketch plane.
    Plane(Id),
}

/// A distance that is a length or a percent of the plane's scale of 100 % (`[MATH-1.4]`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Distance {
    /// Millimetres.
    Mm(f64),
    /// Percent of the scale of 100 % of the constructed plane.
    Percent(f64),
}

impl Distance {
    /// The distance in mm for a plane with the scale of 100 % `scale`.
    pub fn mm(self, scale: f64) -> Result<f64, DocError> {
        match self {
            Distance::Mm(d) => Ok(d),
            Distance::Percent(p) => Ok(sketch_core::percent_length(p, scale)?),
        }
    }
}

/// How a construction plane is built.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Construction {
    /// Through three points or vertices — `[MATH-2.4]`.
    ThreePoints {
        /// The points.
        points: [Input; 3],
    },
    /// Tangent to a face at a point — `[MATH-2.5]`.
    Tangent {
        /// The face.
        face: Input,
        /// The point the plane passes through.
        point: Input,
    },
    /// Turned about an edge by an angle from the edge's first face — `[MATH-2.6]`.
    AngleToEdge {
        /// The edge.
        edge: Input,
        /// Angle in degrees (right hand about the edge).
        angle: f64,
    },
    /// Midway between two points or two parallel faces — `[MATH-2.7]`.
    MidPlane {
        /// First input.
        a: Input,
        /// Second input.
        b: Input,
    },
    /// Offset from a plane or a face — `[MATH-2.8]`.
    Offset {
        /// A sketch plane or a face.
        base: Input,
        /// Signed distance along the normal.
        distance: Distance,
    },
}

impl Construction {
    /// English name of the construction (message id).
    pub fn label(&self) -> &'static str {
        match self {
            Construction::ThreePoints { .. } => "Three points",
            Construction::Tangent { .. } => "Tangent to face",
            Construction::AngleToEdge { .. } => "Angle to edge",
            Construction::MidPlane { .. } => "Mid-plane",
            Construction::Offset { .. } => "Offset",
        }
    }

    /// The script name of the construction.
    pub fn kind(&self) -> &'static str {
        match self {
            Construction::ThreePoints { .. } => "three_points",
            Construction::Tangent { .. } => "tangent",
            Construction::AngleToEdge { .. } => "angle_to_edge",
            Construction::MidPlane { .. } => "mid_plane",
            Construction::Offset { .. } => "offset",
        }
    }

    /// The inputs the construction refers to.
    pub fn inputs(&self) -> Vec<Input> {
        match self {
            Construction::ThreePoints { points } => points.to_vec(),
            Construction::Tangent { face, point } => vec![*face, *point],
            Construction::AngleToEdge { edge, .. } => vec![*edge],
            Construction::MidPlane { a, b } => vec![*a, *b],
            Construction::Offset { base, .. } => vec![*base],
        }
    }

    /// Computes the plane in `st` for a plane with the scale of 100 % `scale`.
    pub fn compute(&self, st: &DocumentState, scale: f64) -> Result<ConstructedPlane, DocError> {
        let plane = match self {
            Construction::ThreePoints { points: [a, b, c] } => {
                c::three_points(point(st, a)?, point(st, b)?, point(st, c)?)
            }
            Construction::Tangent { face, point: p } => {
                let (_, n) = face_of(st, face)?;
                c::tangent(n, point(st, p)?)
            }
            Construction::AngleToEdge { edge, angle } => {
                let Input::Edge { body, a, b } = *edge else {
                    return Err(DocError::WrongKind);
                };
                let mesh = st.mesh(body).ok_or(DocError::NoSuchElement)?;
                let faces = mesh.edge_faces();
                let first = faces
                    .get(&edge_key(a, b))
                    .and_then(|f| f.first())
                    .ok_or(DocError::NoSuchElement)?;
                let (_, n) = face_of(st, &Input::Face { body, f: *first })?;
                let pa = point(st, &Input::Vertex { body, v: a })?;
                let pb = point(st, &Input::Vertex { body, v: b })?;
                c::angle_to_edge(pa, pb, n, *angle)
            }
            Construction::MidPlane { a, b } => match (a, b) {
                (Input::Face { .. }, Input::Face { .. }) => {
                    let ((p1, n1), (p2, n2)) = (face_of(st, a)?, face_of(st, b)?);
                    c::mid_faces(p1, n1, p2, n2)
                }
                // A face with a point: `point` refuses the face (WrongKind).
                _ => c::mid_points(point(st, a)?, point(st, b)?),
            },
            Construction::Offset { base, distance } => {
                let (o, n) = match base {
                    Input::Plane(id) => {
                        let p = st.planes.get(id).ok_or(DocError::NoSuchElement)?;
                        let f = p.frame();
                        (f.origin, f.n)
                    }
                    Input::Face { .. } => face_of(st, base)?,
                    _ => return Err(DocError::WrongKind),
                };
                c::offset(o, n, distance.mm(scale)?)
            }
        };
        plane.map_err(DocError::Construction)
    }
}

/// A frame picked from geometry (ROADMAP §3.13): origin, unit normal and, for two points, the
/// span that becomes the scale of 100 %.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PickedFrame {
    /// Origin (mm).
    pub origin: DVec3,
    /// Unit normal `N` (its canonical POV is the frame's vector `[MATH-13.1]`).
    pub normal: DVec3,
    /// The distance of two picked points (mm), which sets the scale.
    pub span: Option<f64>,
}

/// The frame of picked geometry: a face (centroid, normal), an edge (first end, direction),
/// two points (the first, the direction to the second, their distance as the span) or three
/// points (their plane `[MATH-2.4]`).
pub fn picked_frame(st: &DocumentState, inputs: &[Input]) -> Result<PickedFrame, DocError> {
    let unit = |v: DVec3| {
        let n = v.normalize_or_zero();
        if n == DVec3::ZERO {
            Err(DocError::Construction(
                sketch_core::construction::ConstructionError::Degenerate,
            ))
        } else {
            Ok(n)
        }
    };
    let frame = match inputs {
        [face @ Input::Face { .. }] => {
            let (origin, n) = face_of(st, face)?;
            PickedFrame {
                origin,
                normal: unit(n)?,
                span: None,
            }
        }
        [Input::Edge { body, a, b }] => {
            let (p, q) = (
                point(st, &Input::Vertex { body: *body, v: *a })?,
                point(st, &Input::Vertex { body: *body, v: *b })?,
            );
            // An edge has no preferred sense: it points up, else to the front, else right,
            // so that its POV matches the presets.
            let d = unit(q - p)?;
            let flip = if d.z != 0.0 {
                d.z.is_sign_negative()
            } else if d.y != 0.0 {
                d.y.is_sign_positive()
            } else {
                d.x.is_sign_negative()
            };
            PickedFrame {
                origin: p,
                normal: if flip { -d } else { d },
                span: None,
            }
        }
        [a, b] => {
            let (p, q) = (point(st, a)?, point(st, b)?);
            PickedFrame {
                origin: p,
                normal: unit(q - p)?,
                span: Some(p.distance(q)),
            }
        }
        [a, b, c] => {
            let plane = c::three_points(point(st, a)?, point(st, b)?, point(st, c)?)
                .map_err(DocError::Construction)?;
            PickedFrame {
                origin: plane.origin,
                normal: plane.normal,
                span: None,
            }
        }
        _ => return Err(DocError::WrongKind),
    };
    Ok(frame)
}

/// The tool frame of picked geometry (ROADMAP §3.13): the picked origin and the canonical POV
/// of the picked normal `[MATH-13.1]`; two points also set the scale to their distance. The
/// lock of `current` is kept.
pub fn picked_tool_frame(
    st: &DocumentState,
    current: crate::model::ToolFrame,
    inputs: &[Input],
) -> Result<crate::model::ToolFrame, DocError> {
    let picked = picked_frame(st, inputs)?;
    let mut f = current.facing(crate::model::FrameSource::Picked, picked.normal)?;
    f.origin = picked.origin;
    if let Some(span) = picked.span {
        f.scale = span;
    }
    Ok(f)
}

/// World position of a point input.
fn point(st: &DocumentState, input: &Input) -> Result<DVec3, DocError> {
    match *input {
        Input::Point(p) => Ok(p),
        Input::Vertex { body, v } => {
            let p = st
                .mesh(body)
                .and_then(|m| m.position(v))
                .ok_or(DocError::NoSuchElement)?;
            Ok(st.world_transform(body).transform_point3(p))
        }
        Input::Plane(id) => Ok(st.planes.get(&id).ok_or(DocError::NoSuchElement)?.origin),
        _ => Err(DocError::WrongKind),
    }
}

/// Centroid and unit normal of a face in world coordinates.
fn face_of(st: &DocumentState, input: &Input) -> Result<(DVec3, DVec3), DocError> {
    let Input::Face { body, f } = *input else {
        return Err(DocError::WrongKind);
    };
    let mesh = st.mesh(body).ok_or(DocError::NoSuchElement)?;
    let face = mesh.face(f).ok_or(DocError::NoSuchElement)?;
    let t = st.world_transform(body);
    let pts: Vec<DVec3> = mesh
        .face_points(face, &mesh.vertex_index())
        .into_iter()
        .map(|p| t.transform_point3(p))
        .collect();
    if pts.is_empty() {
        return Err(DocError::NoSuchElement);
    }
    let centroid = pts.iter().copied().sum::<DVec3>() / pts.len() as f64;
    let n = crate::polymesh::PolyMesh::polygon_area_vector(&pts).normalize_or_zero();
    Ok((centroid, n))
}

/// What a clicked plane origin snapped to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Snap {
    /// A mesh vertex (its exact position).
    Vertex,
    /// A face (where the pointer ray meets the face's plane).
    Face,
    /// Nothing under the pointer: where the ray meets the plane itself.
    Plane,
}

impl Snap {
    /// Script name.
    pub fn name(self) -> &'static str {
        match self {
            Snap::Vertex => "vertex",
            Snap::Face => "face",
            Snap::Plane => "plane",
        }
    }
}

impl DocumentState {
    /// The point a click gives for the origin of `plane` (ROADMAP §7 M3.3): the element under
    /// the pointer (`element`, with the renderer's rough surface point `hit`) or, over empty
    /// space, the point where the pointer `ray` meets the plane. A vertex snaps to its exact
    /// position; a face gives the exact meeting point of the ray and the face's plane.
    pub fn snap_point(
        &self,
        element: Option<crate::model::ElementRef>,
        hit: Option<DVec3>,
        ray: c::Ray,
        plane: Id,
    ) -> Option<(DVec3, Snap)> {
        use crate::model::ElementRef;
        let meet = |o: DVec3, n: DVec3| {
            let den = ray.dir.dot(n);
            (den.abs() > 1e-12).then(|| ray.origin + ray.dir * ((o - ray.origin).dot(n) / den))
        };
        match (element, hit) {
            (Some(ElementRef::Vertex { body, v }), _) => {
                let p = self.mesh(body)?.position(v)?;
                Some((self.world_transform(body).transform_point3(p), Snap::Vertex))
            }
            (Some(ElementRef::Face { body, f }), h) => {
                let (o, n) = self.face_plane(body, f)?;
                meet(o, n).or(h).map(|p| (p, Snap::Face))
            }
            (_, Some(h)) => Some((h, Snap::Face)),
            (_, None) => {
                let frame = self.planes.get(&plane)?.frame();
                meet(frame.origin, frame.n).map(|p| (p, Snap::Plane))
            }
        }
    }

    /// Centroid and unit normal of a face in world coordinates, or `None` if it is gone.
    pub fn face_plane(&self, body: Id, f: u32) -> Option<(DVec3, DVec3)> {
        face_of(self, &Input::Face { body, f }).ok()
    }

    /// Recomputes every construction plane from its inputs, in id order (a construction may
    /// use an older plane). A plane whose inputs are missing or degenerate keeps its last
    /// place and is flagged with the reason.
    pub fn refresh_constructions(&mut self) {
        let ids: Vec<Id> = self
            .planes
            .iter()
            .filter(|(_, p)| p.construction.is_some())
            .map(|(id, _)| *id)
            .collect();
        for id in ids {
            let p = &self.planes[&id];
            let result = p
                .construction
                .as_ref()
                .map(|c| c.compute(self, p.scale))
                .expect("filtered");
            let p = self.planes.get_mut(&id).expect("listed");
            match result.and_then(|c| Ok((c.origin, crate::Plane::angles_of_pov(c.pov()?)?))) {
                Ok((origin, angles)) => {
                    p.origin = origin;
                    p.angles = angles;
                    p.broken = None;
                }
                Err(e) => p.broken = Some(broken_message(&e).to_owned()),
            }
        }
    }
}

/// Message id for a construction plane that cannot be computed.
pub fn broken_message(e: &DocError) -> &'static str {
    match e {
        DocError::NoSuchElement => "An input of the construction plane is missing",
        other => other.message_id(),
    }
}

#[cfg(test)]
mod checks;
