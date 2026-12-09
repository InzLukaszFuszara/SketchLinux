// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exact checks of construction planes, clicked origins and their refresh (ROADMAP §6.2: the
//! nightly mutation run must find these functions covered).

use std::sync::Arc;

use glam::{DAffine3, DVec3};
use sketch_core::Pov;
use sketch_core::construction::{ConstructionError, Ray};

use super::*;
use crate::model::{ElementRef, FLOOR_PLAN, Plane};
use crate::ops::Operation;
use crate::polymesh::PolyMesh;

const BOX: Id = Id(200);

/// A 10 mm box moved to (100, 0, 0).
fn with_box() -> DocumentState {
    let mut st = DocumentState::default();
    Operation::AddBody {
        id: BOX,
        name: "Box".into(),
        mesh: Arc::new(PolyMesh::cuboid(DVec3::ZERO, DVec3::splat(10.0))),
        parent: None,
    }
    .apply(&mut st)
    .unwrap();
    st.objects.get_mut(&BOX).unwrap().transform =
        DAffine3::from_translation(DVec3::new(100.0, 0.0, 0.0));
    st
}

fn v(v: u32) -> Input {
    Input::Vertex { body: BOX, v }
}

fn f(f: u32) -> Input {
    Input::Face { body: BOX, f }
}

fn close(a: DVec3, b: DVec3) -> bool {
    (a - b).length() < 1e-9
}

fn parallel(a: DVec3, b: DVec3) -> bool {
    (a.normalize().dot(b.normalize()).abs() - 1.0).abs() < 1e-9
}

#[test]
fn names_and_inputs() {
    let all = [
        Construction::ThreePoints {
            points: [v(0), v(1), v(2)],
        },
        Construction::Tangent {
            face: f(1),
            point: v(4),
        },
        Construction::AngleToEdge {
            edge: Input::Edge {
                body: BOX,
                a: 0,
                b: 1,
            },
            angle: 30.0,
        },
        Construction::MidPlane { a: f(0), b: f(1) },
        Construction::Offset {
            base: Input::Plane(FLOOR_PLAN),
            distance: Distance::Mm(5.0),
        },
    ];
    let labels: Vec<_> = all.iter().map(Construction::label).collect();
    assert_eq!(
        labels,
        [
            "Three points",
            "Tangent to face",
            "Angle to edge",
            "Mid-plane",
            "Offset"
        ]
    );
    let kinds: Vec<_> = all.iter().map(Construction::kind).collect();
    assert_eq!(
        kinds,
        [
            "three_points",
            "tangent",
            "angle_to_edge",
            "mid_plane",
            "offset"
        ]
    );
    let inputs: Vec<_> = all.iter().map(Construction::inputs).collect();
    assert_eq!(inputs[0], vec![v(0), v(1), v(2)]);
    assert_eq!(inputs[1], vec![f(1), v(4)]);
    assert_eq!(
        inputs[2],
        vec![Input::Edge {
            body: BOX,
            a: 0,
            b: 1
        }]
    );
    assert_eq!(inputs[3], vec![f(0), f(1)]);
    assert_eq!(inputs[4], vec![Input::Plane(FLOOR_PLAN)]);
    assert_eq!(Snap::Vertex.name(), "vertex");
    assert_eq!(Snap::Face.name(), "face");
    assert_eq!(Snap::Plane.name(), "plane");
}

#[test]
fn distances_in_mm_or_percent() {
    assert_eq!(Distance::Mm(7.5).mm(100.0), Ok(7.5));
    assert_eq!(Distance::Percent(50.0).mm(40.0), Ok(20.0));
    assert!(Distance::Percent(50.0).mm(0.0).is_err());
}

#[test]
fn planes_through_points_and_tangent_to_faces() {
    let st = with_box();
    // Vertices 4, 5, 6 of the top: z = 10, moved by 100 along X.
    let p = Construction::ThreePoints {
        points: [v(4), v(5), v(6)],
    }
    .compute(&st, 100.0)
    .unwrap();
    assert!(close(p.origin, DVec3::new(100.0, 0.0, 10.0)), "{p:?}");
    assert!(parallel(p.normal, DVec3::Z));
    // A fixed point and a plane's origin count as points.
    let p = Construction::ThreePoints {
        points: [
            Input::Point(DVec3::new(0.0, 0.0, 3.0)),
            Input::Point(DVec3::new(1.0, 0.0, 3.0)),
            Input::Plane(FLOOR_PLAN),
        ],
    }
    .compute(&st, 100.0)
    .unwrap();
    assert!(parallel(p.normal, DVec3::Y));
    for bad in [
        f(0),
        Input::Edge {
            body: BOX,
            a: 0,
            b: 1,
        },
    ] {
        assert_eq!(
            Construction::ThreePoints {
                points: [v(0), v(1), bad]
            }
            .compute(&st, 100.0),
            Err(DocError::WrongKind)
        );
    }
    for missing in [
        v(99),
        Input::Vertex { body: Id(9), v: 0 },
        Input::Plane(Id(9)),
    ] {
        assert_eq!(
            Construction::ThreePoints {
                points: [v(0), v(1), missing]
            }
            .compute(&st, 100.0),
            Err(DocError::NoSuchElement)
        );
    }
    assert_eq!(
        Construction::ThreePoints {
            points: [v(0), v(1), v(1)]
        }
        .compute(&st, 100.0),
        Err(DocError::Construction(ConstructionError::Collinear))
    );
    // Tangent to the right face (+X) through vertex 6.
    let p = Construction::Tangent {
        face: f(5),
        point: v(6),
    }
    .compute(&st, 100.0)
    .unwrap();
    assert!(close(p.origin, DVec3::new(110.0, 10.0, 10.0)));
    assert!(close(p.normal, DVec3::X));
    assert_eq!(
        Construction::Tangent {
            face: v(0),
            point: v(6)
        }
        .compute(&st, 100.0),
        Err(DocError::WrongKind)
    );
}

#[test]
fn planes_turned_about_edges() {
    let st = with_box();
    let edge = Input::Edge {
        body: BOX,
        a: 0,
        b: 1,
    };
    let at = |angle| {
        Construction::AngleToEdge { edge, angle }
            .compute(&st, 100.0)
            .unwrap()
    };
    // The edge's first face is the bottom (−Z).
    let flat = at(0.0);
    assert!(close(flat.origin, DVec3::new(100.0, 0.0, 0.0)));
    assert!(close(flat.normal, -DVec3::Z));
    assert!(parallel(at(90.0).normal, DVec3::Y));
    assert!(close(at(180.0).normal, DVec3::Z));
    assert_eq!(
        Construction::AngleToEdge {
            edge: f(0),
            angle: 0.0
        }
        .compute(&st, 100.0),
        Err(DocError::WrongKind)
    );
    for missing in [
        Input::Edge {
            body: Id(9),
            a: 0,
            b: 1,
        },
        Input::Edge {
            body: BOX,
            a: 0,
            b: 6,
        },
    ] {
        assert_eq!(
            Construction::AngleToEdge {
                edge: missing,
                angle: 0.0
            }
            .compute(&st, 100.0),
            Err(DocError::NoSuchElement)
        );
    }
}

#[test]
fn mid_planes_and_offsets() {
    let st = with_box();
    let mid = Construction::MidPlane { a: f(0), b: f(1) }
        .compute(&st, 100.0)
        .unwrap();
    assert!(close(mid.origin, DVec3::new(105.0, 5.0, 5.0)));
    assert!(parallel(mid.normal, DVec3::Z));
    let mid = Construction::MidPlane { a: v(0), b: v(1) }
        .compute(&st, 100.0)
        .unwrap();
    assert!(close(mid.origin, DVec3::new(105.0, 0.0, 0.0)));
    assert!(close(mid.normal, DVec3::X));
    for (a, b) in [(f(0), v(1)), (v(1), f(0))] {
        assert_eq!(
            Construction::MidPlane { a, b }.compute(&st, 100.0),
            Err(DocError::WrongKind)
        );
    }
    // Offsets from a plane (by percent of the scale) and from a face.
    let up = Construction::Offset {
        base: Input::Plane(FLOOR_PLAN),
        distance: Distance::Percent(25.0),
    }
    .compute(&st, 40.0)
    .unwrap();
    assert!(close(up.origin, DVec3::new(0.0, 0.0, 10.0)));
    let out = Construction::Offset {
        base: f(5),
        distance: Distance::Mm(3.0),
    }
    .compute(&st, 100.0)
    .unwrap();
    assert!(close(out.origin, DVec3::new(113.0, 5.0, 5.0)));
    assert_eq!(
        Construction::Offset {
            base: v(0),
            distance: Distance::Mm(1.0)
        }
        .compute(&st, 100.0),
        Err(DocError::WrongKind)
    );
    assert_eq!(
        Construction::Offset {
            base: Input::Plane(Id(9)),
            distance: Distance::Mm(1.0)
        }
        .compute(&st, 100.0),
        Err(DocError::NoSuchElement)
    );
}

#[test]
fn faces_give_their_centre_and_normal() {
    let mut st = with_box();
    let (o, n) = st.face_plane(BOX, 1).unwrap();
    assert!(close(o, DVec3::new(105.0, 5.0, 10.0)));
    assert!(close(n, DVec3::Z));
    assert_eq!(st.face_plane(BOX, 9), None);
    assert_eq!(st.face_plane(Id(9), 0), None);
    assert_eq!(face_of(&st, &v(0)), Err(DocError::WrongKind));
    // A face whose vertices are all gone has no centre.
    st.mesh_mut(BOX).unwrap().faces[0].verts = vec![50, 51, 52];
    assert_eq!(face_of(&st, &f(0)), Err(DocError::NoSuchElement));
}

#[test]
fn clicked_origins_snap_to_vertices_faces_and_the_plane() {
    let st = with_box();
    // A ray straight down through (103, 4, ·).
    let down = Ray {
        origin: DVec3::new(103.0, 4.0, 50.0),
        dir: -DVec3::Z,
    };
    let vertex = ElementRef::Vertex { body: BOX, v: 6 };
    assert_eq!(
        st.snap_point(Some(vertex), None, down, FLOOR_PLAN),
        Some((DVec3::new(110.0, 10.0, 10.0), Snap::Vertex))
    );
    assert_eq!(
        st.snap_point(
            Some(ElementRef::Vertex { body: BOX, v: 99 }),
            None,
            down,
            FLOOR_PLAN
        ),
        None
    );
    let top = ElementRef::Face { body: BOX, f: 1 };
    let rough = DVec3::new(103.1, 4.1, 9.9);
    let (p, snap) = st
        .snap_point(Some(top), Some(rough), down, FLOOR_PLAN)
        .unwrap();
    assert!(close(p, DVec3::new(103.0, 4.0, 10.0)), "{p}");
    assert_eq!(snap, Snap::Face);
    // A ray along the face: the renderer's point.
    let along = Ray {
        origin: DVec3::new(103.0, 4.0, 10.0),
        dir: DVec3::X,
    };
    assert_eq!(
        st.snap_point(Some(top), Some(rough), along, FLOOR_PLAN),
        Some((rough, Snap::Face))
    );
    assert_eq!(st.snap_point(Some(top), None, along, FLOOR_PLAN), None);
    // Another element with a surface point, or just the point.
    assert_eq!(
        st.snap_point(Some(ElementRef::Object(BOX)), Some(rough), down, FLOOR_PLAN),
        Some((rough, Snap::Face))
    );
    assert_eq!(
        st.snap_point(None, Some(rough), down, FLOOR_PLAN),
        Some((rough, Snap::Face))
    );
    // A ray of any length meets the plane at the same point; one only 10⁻¹² off it does not.
    let slow = Ray {
        origin: DVec3::new(3.0, 4.0, 10.0),
        dir: DVec3::new(0.0, 0.0, -2.0),
    };
    assert_eq!(
        st.snap_point(None, None, slow, FLOOR_PLAN),
        Some((DVec3::new(3.0, 4.0, 0.0), Snap::Plane))
    );
    let grazing = Ray {
        origin: DVec3::new(3.0, 4.0, 1e-12),
        dir: DVec3::new(1.0, 0.0, -1e-12),
    };
    assert_eq!(st.snap_point(None, None, grazing, FLOOR_PLAN), None);
    // Empty space: where the ray meets the plane.
    let (p, snap) = st.snap_point(None, None, down, FLOOR_PLAN).unwrap();
    assert!(close(p, DVec3::new(103.0, 4.0, 0.0)));
    assert_eq!(snap, Snap::Plane);
    let level = Ray {
        origin: DVec3::new(0.0, 0.0, 5.0),
        dir: DVec3::Y,
    };
    assert_eq!(st.snap_point(None, None, level, FLOOR_PLAN), None);
    assert_eq!(st.snap_point(None, None, down, Id(9)), None);
}

#[test]
fn construction_planes_follow_break_and_recover() {
    let mut st = with_box();
    let plane = |construction| Plane {
        construction: Some(construction),
        ..Plane::floor_plan()
    };
    st.planes.insert(
        Id(10),
        plane(Construction::Offset {
            base: f(1),
            distance: Distance::Mm(2.0),
        }),
    );
    // Built on the first one: refreshed after it, in id order.
    st.planes.insert(
        Id(11),
        plane(Construction::Offset {
            base: Input::Plane(Id(10)),
            distance: Distance::Mm(1.0),
        }),
    );
    st.planes.insert(Id(12), Plane::floor_plan());
    st.refresh_constructions();
    assert!(close(
        st.planes[&Id(10)].origin,
        DVec3::new(105.0, 5.0, 12.0)
    ));
    assert!(close(
        st.planes[&Id(11)].origin,
        DVec3::new(105.0, 5.0, 13.0)
    ));
    assert_eq!(st.planes[&Id(10)].pov(), Pov::FLOOR_PLAN);
    assert_eq!(st.planes[&Id(12)].origin, DVec3::ZERO);
    // The face goes: the plane keeps its place and says why.
    let kept = st.clone();
    Operation::Delete {
        elements: vec![ElementRef::Face { body: BOX, f: 1 }],
    }
    .apply(&mut st)
    .unwrap();
    assert_eq!(st.planes[&Id(10)].origin, kept.planes[&Id(10)].origin);
    assert_eq!(
        st.planes[&Id(10)].broken.as_deref(),
        Some("An input of the construction plane is missing")
    );
    assert_eq!(st.planes[&Id(11)].broken, None);
    // A turned box turns the plane; a fixed input clears the flag.
    st = kept;
    st.planes.get_mut(&Id(10)).unwrap().broken = Some("old".into());
    st.objects.get_mut(&BOX).unwrap().transform =
        DAffine3::from_rotation_x(std::f64::consts::FRAC_PI_2);
    st.refresh_constructions();
    assert_eq!(st.planes[&Id(10)].broken, None);
    assert!(close(
        st.planes[&Id(10)].origin,
        DVec3::new(5.0, -12.0, 5.0)
    ));
    assert_ne!(st.planes[&Id(10)].pov(), Pov::FLOOR_PLAN);
    assert_eq!(
        broken_message(&DocError::WrongKind),
        DocError::WrongKind.message_id()
    );
    assert_eq!(
        broken_message(&DocError::NoSuchElement),
        "An input of the construction plane is missing"
    );
}

fn e(a: u32, b: u32) -> Input {
    Input::Edge { body: BOX, a, b }
}

#[test]
fn picked_frames() {
    let st = with_box();
    let top = picked_frame(&st, &[f(1)]).unwrap();
    assert!(close(top.origin, DVec3::new(105.0, 5.0, 10.0)));
    assert!(close(top.normal, DVec3::Z));
    assert_eq!(top.span, None);
    assert!(close(picked_frame(&st, &[f(2)]).unwrap().normal, -DVec3::Y));
    // Edges point up, else to the front, else right, whichever way they were given.
    for (a, b, n) in [
        (0, 4, DVec3::Z),
        (4, 0, DVec3::Z),
        (0, 1, DVec3::X),
        (1, 0, DVec3::X),
        (0, 3, -DVec3::Y),
        (3, 0, -DVec3::Y),
    ] {
        let p = picked_frame(&st, &[e(a, b)]).unwrap();
        assert!(close(p.normal, n), "{a}-{b}: {:?}", p.normal);
        assert_eq!(p.span, None);
        assert!(close(p.origin, DVec3::new(100.0, 0.0, 0.0)) || a != 0);
    }
    let two = picked_frame(&st, &[v(0), Input::Point(DVec3::new(100.0, 0.0, 30.0))]).unwrap();
    assert!(close(two.origin, DVec3::new(100.0, 0.0, 0.0)));
    assert!(close(two.normal, DVec3::Z));
    assert_eq!(two.span, Some(30.0));
    let down = picked_frame(&st, &[v(4), v(0)]).unwrap();
    assert!(close(down.normal, -DVec3::Z), "two points keep their order");
    let three = picked_frame(&st, &[v(0), v(1), v(4)]).unwrap();
    assert!(parallel(three.normal, DVec3::Y));
    assert_eq!(three.span, None);
    assert!(close(three.origin, DVec3::new(100.0, 0.0, 0.0)));
}

#[test]
fn picked_frames_that_fail() {
    let st = with_box();
    assert_eq!(picked_frame(&st, &[]), Err(DocError::WrongKind));
    assert_eq!(picked_frame(&st, &[v(0)]), Err(DocError::WrongKind));
    assert_eq!(picked_frame(&st, &[f(1), f(2)]), Err(DocError::WrongKind));
    assert_eq!(
        picked_frame(&st, &[v(0), v(0)]),
        Err(DocError::Construction(ConstructionError::Degenerate))
    );
    assert_eq!(
        picked_frame(&st, &[e(0, 0)]),
        Err(DocError::Construction(ConstructionError::Degenerate))
    );
    assert_eq!(
        picked_frame(
            &st,
            &[v(0), v(1), Input::Point(DVec3::new(120.0, 0.0, 0.0))]
        ),
        Err(DocError::Construction(ConstructionError::Collinear))
    );
    assert_eq!(
        picked_frame(&st, &[Input::Face { body: Id(9), f: 1 }]),
        Err(DocError::NoSuchElement)
    );
    assert_eq!(
        picked_frame(
            &st,
            &[Input::Edge {
                body: BOX,
                a: 0,
                b: 99
            }]
        ),
        Err(DocError::NoSuchElement)
    );
}
