// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exact checks of the pick methods and the screen-space geometry behind them (ROADMAP §6.2:
//! the nightly mutation run must find these functions covered).

use std::collections::BTreeSet;
use std::sync::Arc;

use glam::{DAffine3, DQuat, DVec3};
use sketch_core::{Camera, Pov, Slab, SlabMode};

use super::*;
use crate::model::{Definition, Object, Tag};
use crate::polymesh::{Face, Vertex};
use crate::selection::{Filter, Similarity};

const EPS: f64 = 1e-9;

// ---------------------------------------------------------------------------------------------
// Fixtures

fn object(name: &str, kind: ObjectKind, parent: Option<Id>) -> Object {
    Object {
        name: name.into(),
        kind,
        parent,
        transform: DAffine3::IDENTITY,
        tags: BTreeSet::new(),
        mjcf: None,
    }
}

fn body(st: &mut DocumentState, id: Id, mesh: PolyMesh, parent: Option<Id>) {
    st.objects
        .insert(id, object("Body", ObjectKind::Body(Arc::new(mesh)), parent));
}

fn cube(min: DVec3, size: f64) -> PolyMesh {
    PolyMesh::cuboid(min, DVec3::splat(size))
}

/// Two separate boxes in one mesh: ids 0–7 and 8–15 (faces 0–5 and 6–11).
fn two_boxes() -> PolyMesh {
    let mut m = cube(DVec3::ZERO, 10.0);
    let b = cube(DVec3::new(50.0, 0.0, 0.0), 10.0);
    m.vertices.extend(b.vertices.iter().map(|v| Vertex {
        id: v.id + 8,
        pos: v.pos,
    }));
    m.faces.extend(b.faces.iter().map(|f| Face {
        id: f.id + 6,
        verts: f.verts.iter().map(|v| v + 8).collect(),
    }));
    m.next_vertex = 16;
    m.next_face = 12;
    m
}

const A: Id = Id(200);

fn one_cube() -> DocumentState {
    let mut st = DocumentState::default();
    body(&mut st, A, cube(DVec3::ZERO, 10.0), None);
    st
}

fn set(items: impl IntoIterator<Item = ElementRef>) -> BTreeSet<ElementRef> {
    items.into_iter().collect()
}

fn faces(body: Id, ids: impl IntoIterator<Item = u32>) -> BTreeSet<ElementRef> {
    set(ids.into_iter().map(|f| ElementRef::Face { body, f }))
}

fn tag(st: &mut DocumentState, id: Id, visible: bool, locked: bool) -> Id {
    st.tags.insert(
        id,
        Tag {
            name: format!("Tag {}", id.0),
            visible,
            locked,
        },
    );
    id
}

// ---------------------------------------------------------------------------------------------
// 2D geometry

#[test]
fn cross_is_the_signed_double_area() {
    assert_eq!(cross([1.0, 2.0], [4.0, 3.0], [2.0, 7.0]), 14.0);
    assert_eq!(cross([2.0, -1.0], [5.0, 4.0], [-3.0, 6.0]), 46.0);
    assert_eq!(cross([3.0, 5.0], [7.0, 2.0], [6.0, 11.0]), 33.0);
}

/// The eight ways of writing the same pair of segments.
fn permutations(p1: P2, p2: P2, q1: P2, q2: P2) -> [(P2, P2, P2, P2); 8] {
    [
        (p1, p2, q1, q2),
        (p2, p1, q1, q2),
        (p1, p2, q2, q1),
        (p2, p1, q2, q1),
        (q1, q2, p1, p2),
        (q2, q1, p1, p2),
        (q1, q2, p2, p1),
        (q2, q1, p2, p1),
    ]
}

fn intersect_all_ways(p1: P2, p2: P2, q1: P2, q2: P2) -> [bool; 8] {
    permutations(p1, p2, q1, q2).map(|(a, b, c, d)| segments_intersect(a, b, c, d))
}

#[test]
fn proper_crossings_intersect_however_written() {
    assert_eq!(
        intersect_all_ways([1.0, 1.0], [7.0, 4.0], [2.0, 6.0], [5.0, -1.0]),
        [true; 8]
    );
}

#[test]
fn segments_on_one_side_do_not_intersect() {
    // q's line would cross p, but q is too short (one side of p's line).
    assert_eq!(
        intersect_all_ways([0.0, -1.0], [0.0, 1.0], [1.0, 0.0], [2.0, 0.0]),
        [false; 8]
    );
    // Both on one side of each other.
    assert_eq!(
        intersect_all_ways([0.0, 0.0], [1.0, 1.0], [3.0, 0.0], [4.0, 2.0]),
        [false; 8]
    );
    // Parallel.
    assert_eq!(
        intersect_all_ways([0.0, 0.0], [4.0, 1.0], [0.0, 2.0], [4.0, 3.0]),
        [false; 8]
    );
}

#[test]
fn a_t_junction_touches_in_one_place_only() {
    // p's first end lies inside q; no other end lies on the other segment.
    assert_eq!(
        intersect_all_ways([3.0, 1.0], [3.5, 5.0], [1.0, 1.0], [6.0, 1.0]),
        [true; 8]
    );
    // The same end just short of q.
    assert_eq!(
        intersect_all_ways([3.0, 1.5], [3.5, 5.0], [1.0, 1.0], [6.0, 1.0]),
        [false; 8]
    );
}

#[test]
fn an_end_exactly_at_the_tolerance_is_off_the_segment() {
    // p's first end lies 1e-12 above q: just outside the tolerance (|d| < 1e-12).
    assert_eq!(
        intersect_all_ways([0.5, 1e-12], [0.5, 1.0], [0.0, 0.0], [1.0, 0.0]),
        [false; 8]
    );
    assert_eq!(
        intersect_all_ways([0.5, 1e-13], [0.5, 1.0], [0.0, 0.0], [1.0, 0.0]),
        [true; 8]
    );
}

#[test]
fn collinear_segments_intersect_only_when_they_overlap() {
    assert_eq!(
        intersect_all_ways([1.0, 1.0], [4.0, 2.5], [3.0, 2.0], [7.0, 4.0]),
        [true; 8]
    );
    assert_eq!(
        intersect_all_ways([1.0, 1.0], [3.0, 2.0], [5.0, 3.0], [7.0, 4.0]),
        [false; 8]
    );
}

#[test]
fn segments_sharing_an_end_touch_in_every_corner_of_its_box() {
    // The shared end S is the corner of both segments' boxes; mirroring the directions puts it
    // at the minimum or maximum of x and y. All points stay positive.
    let s = [5.0, 7.0];
    for (sx, sy) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
        let p2 = [s[0] + sx * 1.0, s[1] + sy * 3.0];
        let q2 = [s[0] + sx * 2.0, s[1] + sy * 1.0];
        assert_eq!(intersect_all_ways(s, p2, s, q2), [true; 8], "{sx} {sy}");
        // The same with q moved away by a hair: no contact.
        let q1 = [s[0] + sx * 1e-6, s[1] - sy * 1e-6];
        let q2 = [q1[0] + sx * 2.0, q1[1] - sy * 1.0];
        assert_eq!(intersect_all_ways(s, p2, q1, q2), [false; 8], "{sx} {sy}");
    }
}

#[test]
fn distances_from_points_to_segments() {
    let (a, b) = ([1.0, 2.0], [5.0, 4.0]);
    let close = |x: f64, y: f64| (x - y).abs() < 1e-12;
    assert!(close(
        point_segment_distance([2.0, 6.0], a, b),
        3.130_495_168_499_705_5
    ));
    assert!(close(point_segment_distance([9.0, 7.0], a, b), 5.0));
    assert!(close(
        point_segment_distance([-2.0, 0.0], a, b),
        3.605_551_275_463_989
    ));
    assert!(close(point_segment_distance([3.0, 3.0], a, b), 0.0));
    // A degenerate segment is a point.
    assert!(close(
        point_segment_distance([4.0, 1.0], [2.0, 3.0], [2.0, 3.0]),
        8f64.sqrt()
    ));
}

#[test]
fn distances_between_segments() {
    assert_eq!(
        segment_distance([0.0, 0.0], [4.0, 4.0], [0.0, 4.0], [4.0, 0.0]),
        0.0
    );
    let d = segment_distance([0.0, 0.0], [4.0, 0.0], [6.0, 3.0], [9.0, 3.0]);
    assert!((d - 13f64.sqrt()).abs() < 1e-12, "{d}");
    let d = segment_distance([0.0, 0.0], [4.0, 0.0], [2.0, 2.5], [3.0, 7.0]);
    assert!((d - 2.5).abs() < 1e-12, "{d}");
}

#[test]
fn points_in_polygons_by_the_even_odd_rule() {
    let tri = [[0.0, 0.0], [10.0, 0.0], [0.0, 10.0]];
    let rev = [[0.0, 0.0], [0.0, 10.0], [10.0, 0.0]];
    for poly in [&tri[..], &rev[..]] {
        assert!(point_in_polygon([4.0, 5.0], poly));
        assert!(point_in_polygon([1.0, 8.5], poly));
        assert!(!point_in_polygon([6.0, 5.0], poly));
        assert!(!point_in_polygon([2.0, 8.5], poly));
        assert!(!point_in_polygon([-1.0, 5.0], poly));
        assert!(!point_in_polygon([4.0, 12.0], poly));
        // On the slanted edge: outside; on the bottom edge: inside (half-open rule).
        assert!(!point_in_polygon([5.0, 5.0], poly));
        assert!(point_in_polygon([2.0, 0.0], poly));
    }
    // A concave polygon: the notch is outside.
    let u = [
        [0.0, 0.0],
        [9.0, 0.0],
        [9.0, 9.0],
        [6.0, 9.0],
        [6.0, 3.0],
        [3.0, 3.0],
        [3.0, 9.0],
        [0.0, 9.0],
    ];
    assert!(point_in_polygon([1.5, 7.0], &u));
    assert!(!point_in_polygon([4.5, 7.0], &u));
    assert!(point_in_polygon([7.5, 7.0], &u));
    assert!(!point_in_polygon([10.5, 7.0], &u));
}

#[test]
fn outlines_of_shapes() {
    let shape = |points: Vec<P2>, closed| Shape { points, closed };
    assert!(shape(vec![], true).segments().is_empty());
    assert!(shape(vec![[1.0, 1.0]], true).segments().is_empty());
    let (a, b, c) = ([1.0, 2.0], [3.0, 4.0], [5.0, 7.0]);
    assert_eq!(shape(vec![a, b], true).segments(), vec![(a, b)]);
    assert_eq!(shape(vec![a, b, c], false).segments(), vec![(a, b), (b, c)]);
    assert_eq!(
        shape(vec![a, b, c], true).segments(),
        vec![(a, b), (b, c), (c, a)]
    );
}

#[test]
fn bounds_with_a_margin() {
    assert_eq!(
        bounds_of(&[[1.0, 5.0], [3.0, 2.0], [2.0, 4.0]], 0.5),
        [0.5, 1.5, 3.5, 5.5]
    );
    assert_eq!(bounds_of(&[[-4.0, 6.0]], 0.0), [-4.0, 6.0, -4.0, 6.0]);
}

#[test]
fn region_names_for_the_history() {
    let rect = |from, to| Region::Rect { from, to };
    assert_eq!(rect([0.0, 0.0], [5.0, 5.0]).how(), "window");
    assert_eq!(rect([5.0, 0.0], [5.0, 9.0]).how(), "window");
    assert_eq!(rect([5.0, 0.0], [1.0, 9.0]).how(), "crossing");
    let points = vec![[0.0, 0.0], [1.0, 1.0]];
    assert_eq!(
        Region::Lasso {
            points: points.clone(),
            crossing: false
        }
        .how(),
        "lasso"
    );
    assert_eq!(
        Region::Touch {
            points: points.clone()
        }
        .how(),
        "touch"
    );
    assert_eq!(
        Region::Paint {
            points,
            radius: 2.0
        }
        .how(),
        "paint"
    );
}

#[test]
fn the_prefilter_answers_only_clear_cases() {
    let window = Prefilter::new(&Region::Rect {
        from: [10.0, 10.0],
        to: [20.0, 20.0],
    });
    let crossing = Prefilter::new(&Region::Rect {
        from: [20.0, 20.0],
        to: [10.0, 10.0],
    });
    let lasso = Prefilter::new(&Region::Lasso {
        points: vec![[10.0, 10.0], [20.0, 10.0], [20.0, 20.0], [10.0, 20.0]],
        crossing: true,
    });
    // Strictly inside a window: hit.
    assert_eq!(window.decide(&[[12.0, 12.0], [18.0, 18.0]]), Some(true));
    assert_eq!(crossing.decide(&[[12.0, 12.0], [18.0, 18.0]]), None);
    assert_eq!(lasso.decide(&[[12.0, 12.0], [18.0, 18.0]]), None);
    // Touching the window from inside on any side: the exact test decides.
    for pts in [
        [[10.0, 12.0], [18.0, 18.0]],
        [[12.0, 10.0], [18.0, 18.0]],
        [[12.0, 12.0], [20.0, 18.0]],
        [[12.0, 12.0], [18.0, 20.0]],
    ] {
        assert_eq!(window.decide(&pts), None, "{pts:?}");
    }
    // Clear of the region's box on any side: miss.
    for pts in [
        [[0.0, 12.0], [9.0, 18.0]],
        [[21.0, 12.0], [30.0, 18.0]],
        [[12.0, 0.0], [18.0, 9.0]],
        [[12.0, 21.0], [18.0, 30.0]],
    ] {
        for p in [&window, &crossing, &lasso] {
            assert_eq!(p.decide(&pts), Some(false), "{pts:?}");
        }
    }
    // Touching the region's box from outside on any side: the exact test decides.
    for pts in [
        [[0.0, 12.0], [10.0, 18.0]],
        [[20.0, 12.0], [30.0, 18.0]],
        [[12.0, 0.0], [18.0, 10.0]],
        [[12.0, 20.0], [18.0, 30.0]],
    ] {
        for p in [&window, &crossing, &lasso] {
            assert_eq!(p.decide(&pts), None, "{pts:?}");
        }
    }
    // Touch and paint grow the box by their radius.
    let touch = Prefilter::new(&Region::Touch {
        points: vec![[10.0, 10.0], [20.0, 10.0]],
    });
    assert_eq!(touch.decide(&[[15.0, 13.9]]), None);
    assert_eq!(touch.decide(&[[15.0, 14.1]]), Some(false));
    let paint = Prefilter::new(&Region::Paint {
        points: vec![[10.0, 10.0]],
        radius: 7.0,
    });
    assert_eq!(paint.decide(&[[3.5, 10.0]]), None);
    assert_eq!(paint.decide(&[[2.5, 10.0]]), Some(false));
}

fn shape(points: &[P2], closed: bool) -> Vec<Shape> {
    vec![Shape {
        points: points.to_vec(),
        closed,
    }]
}

#[test]
fn rectangles_pick_by_window_or_crossing() {
    let half_in = shape(&[[5.0, 5.0], [15.0, 5.0]], false);
    let inside = shape(&[[2.0, 2.0], [8.0, 3.0]], false);
    let window = Region::Rect {
        from: [0.0, 0.0],
        to: [10.0, 10.0],
    };
    let crossing = Region::Rect {
        from: [10.0, 0.0],
        to: [0.0, 10.0],
    };
    assert!(!region_hits(&half_in, &window));
    assert!(region_hits(&half_in, &crossing));
    assert!(region_hits(&inside, &window));
    assert!(region_hits(&inside, &crossing));
    let far = shape(&[[30.0, 30.0], [40.0, 30.0], [35.0, 40.0]], true);
    assert!(!region_hits(&far, &window));
    assert!(!region_hits(&far, &crossing));
}

#[test]
fn lassos_pick_by_window_or_crossing() {
    let tri = vec![[0.0, 0.0], [10.0, 0.0], [0.0, 10.0]];
    let lasso = |crossing| Region::Lasso {
        points: tri.clone(),
        crossing,
    };
    // A vertex inside.
    let vertex = shape(&[[2.0, 2.0]], false);
    assert!(region_hits(&vertex, &lasso(false)));
    assert!(region_hits(&vertex, &lasso(true)));
    // An edge crossing only the closing side of the lasso (from (0, 10) back to (0, 0)).
    let edge = shape(&[[-2.0, 3.0], [-2.0, 4.0], [1.0, 4.0]], false);
    let open_edge = shape(&[[-2.0, 4.0], [1.0, 4.0]], false);
    assert!(region_hits(&open_edge, &lasso(true)));
    assert!(!region_hits(&open_edge, &lasso(false)));
    assert!(region_hits(&edge, &lasso(true)));
    // A face around the lasso.
    let around = shape(&[[-5.0, -5.0], [30.0, -5.0], [-5.0, 30.0]], true);
    assert!(region_hits(&around, &lasso(true)));
    assert!(!region_hits(&around, &lasso(false)));
    // An open polyline around the lasso does not contain it.
    let open_around = shape(&[[-5.0, -5.0], [30.0, -5.0], [-5.0, 30.0]], false);
    assert!(!region_hits(&open_around, &lasso(true)));
    // A face far away.
    let far = shape(&[[30.0, 30.0], [40.0, 30.0], [35.0, 40.0]], true);
    assert!(!region_hits(&far, &lasso(true)));
    // Fewer than three points make no region.
    let two = Region::Lasso {
        points: vec![[0.0, 0.0], [10.0, 10.0]],
        crossing: true,
    };
    assert!(!region_hits(&vertex, &two));
    assert!(!region_hits(
        &shape(&[[5.0, 5.0]], false),
        &Region::Lasso {
            points: vec![[0.0, 0.0], [10.0, 10.0]],
            crossing: false,
        }
    ));
}

#[test]
fn touch_and_paint_hit_what_they_pass_near() {
    let touch = |points: Vec<P2>| Region::Touch { points };
    let paint = |points: Vec<P2>, radius| Region::Paint { points, radius };
    // A single point of a path is a dab.
    let vertex = shape(&[[10.0, 10.0]], false);
    assert!(region_hits(&vertex, &touch(vec![[13.0, 10.0]])));
    assert!(!region_hits(&vertex, &touch(vec![[15.0, 10.0]])));
    assert!(region_hits(&vertex, &paint(vec![[16.0, 10.0]], 6.5)));
    assert!(!region_hits(&vertex, &paint(vec![[16.0, 10.0]], 5.5)));
    // A path segment passing a vertex.
    assert!(region_hits(
        &vertex,
        &touch(vec![[0.0, 13.0], [20.0, 13.0]])
    ));
    assert!(!region_hits(
        &vertex,
        &touch(vec![[0.0, 15.0], [20.0, 15.0]])
    ));
    // An edge whose ends are far from the path but which the path crosses.
    let edge = shape(&[[0.0, 0.0], [0.0, 100.0]], false);
    assert!(region_hits(
        &edge,
        &touch(vec![[-10.0, 50.0], [10.0, 50.0]])
    ));
    assert!(region_hits(&edge, &touch(vec![[3.0, 40.0], [3.0, 60.0]])));
    assert!(!region_hits(&edge, &touch(vec![[5.0, 40.0], [5.0, 60.0]])));
    // A path inside a face, far from its outline.
    let face = shape(
        &[[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]],
        true,
    );
    assert!(region_hits(
        &face,
        &paint(vec![[50.0, 50.0], [52.0, 50.0]], 1.0)
    ));
    assert!(!region_hits(
        &face,
        &paint(vec![[150.0, 50.0], [152.0, 50.0]], 1.0)
    ));
    // An open polyline does not enclose the path.
    let open = shape(
        &[[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]],
        false,
    );
    assert!(!region_hits(
        &open,
        &paint(vec![[50.0, 50.0], [52.0, 50.0]], 1.0)
    ));
}

#[test]
fn dense_vertex_ids_use_a_table() {
    let mut m = cube(DVec3::ZERO, 1.0);
    // 8 vertices: up to 4 · 8 + 64 = 96 ids.
    m.next_vertex = 96;
    assert!(dense_ids(&m));
    m.next_vertex = 97;
    assert!(!dense_ids(&m));
    m.vertices.push(Vertex {
        id: 96,
        pos: DVec3::ZERO,
    });
    m.next_vertex = 100;
    assert!(dense_ids(&m));
    m.next_vertex = 101;
    assert!(!dense_ids(&m));
}

// ---------------------------------------------------------------------------------------------
// Topological picks

#[test]
fn only_bodies_outside_definitions_are_addressable() {
    let mut st = one_cube();
    let (group, in_group) = (Id(300), Id(301));
    st.objects
        .insert(group, object("G", ObjectKind::Group, None));
    body(&mut st, in_group, cube(DVec3::ZERO, 1.0), Some(group));
    let (def, in_def, inst) = (Id(400), Id(401), Id(402));
    st.definitions.insert(
        def,
        Definition {
            name: "D".into(),
            library: None,
        },
    );
    body(&mut st, in_def, cube(DVec3::ZERO, 1.0), Some(def));
    let (sub, in_sub) = (Id(403), Id(404));
    st.objects
        .insert(sub, object("S", ObjectKind::Group, Some(def)));
    body(&mut st, in_sub, cube(DVec3::ZERO, 1.0), Some(sub));
    st.objects.insert(
        inst,
        object("I", ObjectKind::Instance { definition: def }, None),
    );
    assert_eq!(addressable_bodies(&st), vec![A, in_group]);
}

#[test]
fn all_follows_the_filter_the_selection_or_the_top_level() {
    let mut st = one_cube();
    let group = Id(300);
    st.objects
        .insert(group, object("G", ObjectKind::Group, None));
    body(&mut st, Id(301), cube(DVec3::ZERO, 1.0), Some(group));
    let tag_id = tag(&mut st, Id(500), true, false);
    let none = BTreeSet::new();
    let v = all(&st, &Filter::of([Kind::Vertex]), &none);
    assert_eq!(v.len(), 16);
    assert!(v.contains(&ElementRef::Vertex { body: A, v: 7 }));
    assert_eq!(all(&st, &Filter::of([Kind::Edge]), &none).len(), 24);
    assert_eq!(all(&st, &Filter::of([Kind::Face]), &none).len(), 12);
    assert_eq!(
        all(&st, &Filter::of([Kind::Group]), &none),
        set([ElementRef::Object(group)])
    );
    assert_eq!(
        all(&st, &Filter::of([Kind::Body]), &none),
        set([ElementRef::Object(A)])
    );
    assert_eq!(
        all(&st, &Filter::of([Kind::Tag]), &none),
        set([ElementRef::Tag(tag_id)])
    );
    assert_eq!(
        all(&st, &Filter::of([Kind::Plane]), &none),
        set([ElementRef::Plane(crate::model::FLOOR_PLAN)])
    );
    // No filter: the kinds of the selection …
    let current = set([ElementRef::Face { body: A, f: 0 }]);
    assert_eq!(all(&st, &Filter::default(), &current).len(), 12);
    // … or the top-level objects.
    assert_eq!(
        all(&st, &Filter::default(), &none),
        set([ElementRef::Object(A), ElementRef::Object(group)])
    );
}

#[test]
fn connected_stays_on_one_shell() {
    let mut st = DocumentState::default();
    body(&mut st, A, two_boxes(), None);
    let v = connected(&st, &set([ElementRef::Vertex { body: A, v: 12 }]));
    assert_eq!(v, set((8..16).map(|v| ElementRef::Vertex { body: A, v })));
    let e = connected(&st, &set([ElementRef::edge(A, 9, 10)]));
    assert_eq!(e.len(), 12);
    assert!(e.iter().all(|e| e.edge_key().unwrap().0 >= 8));
    let f = connected(&st, &set([ElementRef::Face { body: A, f: 7 }]));
    assert_eq!(f, faces(A, 6..12));
    // Non-mesh elements stay as they are.
    let p = set([ElementRef::Plane(crate::model::FLOOR_PLAN)]);
    assert_eq!(connected(&st, &p), p);
}

#[test]
fn rings_of_neighbours_on_a_box() {
    let st = one_cube();
    let v0 = ElementRef::Vertex { body: A, v: 0 };
    assert_eq!(
        grow(&st, &set([v0])),
        set([0, 1, 3, 4].map(|v| ElementRef::Vertex { body: A, v }))
    );
    // Edge 0–1 touches edges 0–3, 0–4, 1–2 and 1–5.
    assert_eq!(
        grow(&st, &set([ElementRef::edge(A, 0, 1)])),
        set([(0, 1), (0, 3), (0, 4), (1, 2), (1, 5)].map(|(a, b)| ElementRef::edge(A, a, b)))
    );
    // The bottom face touches the four side faces.
    assert_eq!(grow(&st, &faces(A, [0])), faces(A, [0, 2, 3, 4, 5]));
    assert_eq!(shrink(&st, &faces(A, [0, 2, 3, 4, 5])), faces(A, [0]));
}

#[test]
fn faces_within_an_angle_spread_over_smooth_regions() {
    let st = one_cube();
    let bottom = ElementRef::Face { body: A, f: 0 };
    assert_eq!(faces_within_angle(&st, &bottom, 89.0), Some(faces(A, [0])));
    // At 90° the sides join, not the top (180°), even though the sides lead to it.
    assert_eq!(
        faces_within_angle(&st, &bottom, 90.0),
        Some(faces(A, [0, 2, 3, 4, 5]))
    );
    assert_eq!(
        faces_within_angle(&st, &bottom, 180.0),
        Some(faces(A, 0..6))
    );
    assert_eq!(faces_within_angle(&st, &ElementRef::Object(A), 90.0), None);
}

fn group_chain(st: &mut DocumentState, depth: u64, parent: Option<Id>) -> (Id, Id) {
    let top = Id(1000);
    let mut p = parent;
    for k in 0..depth {
        let id = Id(1000 + k);
        st.objects.insert(id, object("G", ObjectKind::Group, p));
        p = Some(id);
    }
    let leaf = Id(5000);
    body(st, leaf, cube(DVec3::ZERO, 1.0), p);
    (top, leaf)
}

#[test]
fn polygons_of_nested_groups_stop_at_32_levels() {
    // Body at depth 32 below the top group: drawn.
    let mut st = DocumentState::default();
    let (top, _) = group_chain(&mut st, 32, None);
    assert_eq!(object_polygons(&st, top).len(), 6);
    // At depth 33: beyond the limit.
    let mut st = DocumentState::default();
    let (top, _) = group_chain(&mut st, 33, None);
    assert!(object_polygons(&st, top).is_empty());
}

#[test]
fn polygons_of_nested_instances_stop_at_32_levels() {
    // Definition k holds an instance of definition k + 1; the last holds a body.
    let build = |levels: u64| {
        let mut st = DocumentState::default();
        for k in 0..levels {
            st.definitions.insert(
                Id(2000 + k),
                Definition {
                    name: "D".into(),
                    library: None,
                },
            );
        }
        for k in 0..levels - 1 {
            st.objects.insert(
                Id(3000 + k),
                object(
                    "I",
                    ObjectKind::Instance {
                        definition: Id(2000 + k + 1),
                    },
                    Some(Id(2000 + k)),
                ),
            );
        }
        body(
            &mut st,
            Id(4000),
            cube(DVec3::ZERO, 1.0),
            Some(Id(2000 + levels - 1)),
        );
        let top = Id(100);
        st.objects.insert(
            top,
            object(
                "I",
                ObjectKind::Instance {
                    definition: Id(2000),
                },
                None,
            ),
        );
        (st, top)
    };
    let (st, top) = build(32);
    assert_eq!(object_polygons(&st, top).len(), 6);
    let (st, top) = build(33);
    assert!(object_polygons(&st, top).is_empty());
}

#[test]
fn polygons_follow_the_placements() {
    let mut st = DocumentState::default();
    let (group, def, inst) = (Id(300), Id(400), Id(401));
    st.objects
        .insert(group, object("G", ObjectKind::Group, None));
    st.objects.get_mut(&group).unwrap().transform =
        DAffine3::from_translation(DVec3::new(100.0, 0.0, 0.0));
    body(&mut st, A, cube(DVec3::ZERO, 10.0), Some(group));
    st.objects.get_mut(&A).unwrap().transform =
        DAffine3::from_translation(DVec3::new(0.0, 20.0, 0.0));
    st.definitions.insert(
        def,
        Definition {
            name: "D".into(),
            library: None,
        },
    );
    body(&mut st, Id(402), cube(DVec3::ZERO, 10.0), Some(def));
    st.objects.get_mut(&Id(402)).unwrap().transform =
        DAffine3::from_translation(DVec3::new(0.0, 0.0, 5.0));
    st.objects.insert(
        inst,
        object("I", ObjectKind::Instance { definition: def }, None),
    );
    st.objects.get_mut(&inst).unwrap().transform =
        DAffine3::from_translation(DVec3::new(-50.0, 0.0, 0.0));
    let lo = |polys: Vec<Vec<DVec3>>| polys.into_iter().flatten().reduce(DVec3::min).unwrap();
    assert_eq!(
        lo(object_polygons(&st, group)),
        DVec3::new(100.0, 20.0, 0.0)
    );
    assert_eq!(lo(object_polygons(&st, inst)), DVec3::new(-50.0, 0.0, 5.0));
}

// ---------------------------------------------------------------------------------------------
// Similarity

fn scaled_cube() -> DocumentState {
    let mut st = one_cube();
    st.objects.get_mut(&A).unwrap().transform = DAffine3::from_scale_rotation_translation(
        DVec3::splat(2.0),
        DQuat::IDENTITY,
        DVec3::new(100.0, 0.0, 0.0),
    );
    st
}

#[test]
fn sizes_in_world_units() {
    let st = scaled_cube();
    let close = |x: Option<f64>, y: f64| x.is_some_and(|x| (x - y).abs() < EPS);
    for f in 0..6 {
        assert!(close(size_of(&st, &ElementRef::Face { body: A, f }), 400.0));
    }
    for (a, b) in st.mesh(A).unwrap().edges() {
        assert!(close(
            size_of(&st, &ElementRef::Edge { body: A, a, b }),
            20.0
        ));
    }
    assert!(close(
        size_of(&st, &ElementRef::Object(A)),
        20.0 * 3f64.sqrt()
    ));
    assert_eq!(size_of(&st, &ElementRef::Vertex { body: A, v: 0 }), None);
    assert_eq!(size_of(&st, &ElementRef::Face { body: A, f: 99 }), None);
}

#[test]
fn similar_elements() {
    let mut st = one_cube();
    let (b, c) = (Id(201), Id(202));
    body(&mut st, b, cube(DVec3::new(50.0, 0.0, 0.0), 20.0), None);
    body(
        &mut st,
        c,
        PolyMesh::cuboid(DVec3::new(-50.0, 0.0, 0.0), DVec3::new(10.0, 11.0, 30.0)),
        None,
    );
    let red = tag(&mut st, Id(500), true, false);
    st.objects.get_mut(&b).unwrap().tags.insert(red);
    let any = Filter::default();
    let seed = ElementRef::Face { body: A, f: 0 };
    // By size: 100 mm² ± 5 %: the box's faces, not the 110 mm² face of c nor the 400 mm² ones.
    let by_size = similar(&st, &seed, Similarity::Size, 0.05, &any).unwrap();
    assert_eq!(by_size, faces(A, 0..6));
    // ± 15 %: the 110 mm² faces (bottom and top of c) join.
    let wider = similar(&st, &seed, Similarity::Size, 0.15, &any).unwrap();
    assert_eq!(wider.len(), 8);
    assert!(wider.contains(&ElementRef::Face { body: c, f: 0 }));
    // By kind and material: every face.
    assert_eq!(
        similar(&st, &seed, Similarity::Kind, 0.0, &any)
            .unwrap()
            .len(),
        18
    );
    assert_eq!(
        similar(&st, &seed, Similarity::Material, 0.0, &any)
            .unwrap()
            .len(),
        18
    );
    // By tag: faces of untagged bodies, or of the tagged one.
    assert_eq!(
        similar(&st, &seed, Similarity::Tag, 0.0, &any)
            .unwrap()
            .len(),
        12
    );
    let tagged = similar(&st, &ElementRef::Object(b), Similarity::Tag, 0.0, &any).unwrap();
    assert_eq!(tagged, set([ElementRef::Object(b)]));
    // A seed that does not exist.
    let gone = ElementRef::Face { body: A, f: 99 };
    assert_eq!(similar(&st, &gone, Similarity::Kind, 0.0, &any), None);
    // By definition: instances only.
    assert_eq!(similar(&st, &seed, Similarity::Definition, 0.0, &any), None);
    let def = Id(400);
    st.definitions.insert(
        def,
        Definition {
            name: "D".into(),
            library: None,
        },
    );
    for i in [401, 402] {
        st.objects.insert(
            Id(i),
            object("I", ObjectKind::Instance { definition: def }, None),
        );
    }
    st.objects.insert(
        Id(403),
        object(
            "I",
            ObjectKind::Instance {
                definition: Id(404),
            },
            None,
        ),
    );
    assert_eq!(
        similar(
            &st,
            &ElementRef::Object(Id(401)),
            Similarity::Definition,
            0.0,
            &any
        ),
        Some(set([
            ElementRef::Object(Id(401)),
            ElementRef::Object(Id(402))
        ]))
    );
    assert_eq!(
        similar(
            &st,
            &ElementRef::Object(A),
            Similarity::Definition,
            0.0,
            &any
        ),
        None
    );
}

// ---------------------------------------------------------------------------------------------
// Screen regions on a real view

const VIEW: [f64; 2] = [800.0, 600.0];
const EVERYWHERE: Region = Region::Rect {
    from: [-1e7, -1e7],
    to: [1e7, 1e7],
};

#[test]
fn a_window_over_the_whole_view_picks_everything_in_front_of_the_camera() {
    let mut st = one_cube();
    let camera = Camera::default();
    let (_, _, back) = camera.axes();
    // A box behind the eye.
    let behind = Id(201);
    body(
        &mut st,
        behind,
        cube(camera.eye() + back * 50.0, 10.0),
        None,
    );
    let picked: BTreeSet<_> = region_pick(&st, &camera, VIEW, &EVERYWHERE, &Filter::default())
        .into_iter()
        .collect();
    assert_eq!(picked.len(), 8 + 12 + 6 + 1, "{picked:?}");
    assert!(picked.contains(&ElementRef::Object(A)));
    assert!(picked.iter().all(|e| e.body().is_none_or(|b| b == A)));
    // In an orthographic view nothing is behind the camera.
    let ortho = Camera {
        orthographic: true,
        ..camera
    };
    let picked = region_pick(&st, &ortho, VIEW, &EVERYWHERE, &Filter::default());
    assert_eq!(picked.len(), 2 * (8 + 12 + 6 + 1));
}

#[test]
fn region_picks_skip_hidden_and_locked_objects_and_follow_the_filter() {
    let mut st = one_cube();
    let (hidden, locked) = (Id(201), Id(202));
    body(
        &mut st,
        hidden,
        cube(DVec3::new(20.0, 0.0, 0.0), 10.0),
        None,
    );
    body(
        &mut st,
        locked,
        cube(DVec3::new(-20.0, 0.0, 0.0), 10.0),
        None,
    );
    let h = tag(&mut st, Id(500), false, false);
    let l = tag(&mut st, Id(501), true, true);
    st.objects.get_mut(&hidden).unwrap().tags.insert(h);
    st.objects.get_mut(&locked).unwrap().tags.insert(l);
    let camera = Camera::default();
    let pick = |filter: Filter| region_pick(&st, &camera, VIEW, &EVERYWHERE, &filter);
    assert_eq!(pick(Filter::default()).len(), 8 + 12 + 6 + 1);
    assert_eq!(pick(Filter::of([Kind::Body])), vec![ElementRef::Object(A)]);
    assert_eq!(pick(Filter::of([Kind::Face])).len(), 6);
    assert_eq!(pick(Filter::of([Kind::Edge])).len(), 12);
    assert_eq!(pick(Filter::of([Kind::Vertex])).len(), 8);
    assert!(pick(Filter::of([Kind::Group])).is_empty());
}

#[test]
fn small_regions_around_one_corner() {
    let st = one_cube();
    let camera = Camera::default();
    let corner = DVec3::new(10.0, 0.0, 10.0);
    let (x, y) = camera.project(corner, VIEW[0], VIEW[1]);
    let near = |from: P2, to: P2| {
        region_pick(
            &st,
            &camera,
            VIEW,
            &Region::Rect { from, to },
            &Filter::default(),
        )
    };
    let v = st
        .mesh(A)
        .unwrap()
        .vertices
        .iter()
        .find(|v| v.pos == corner)
        .unwrap()
        .id;
    // A window around the corner: just the vertex.
    assert_eq!(
        near([x - 2.0, y - 2.0], [x + 2.0, y + 2.0]),
        vec![ElementRef::Vertex { body: A, v }]
    );
    // A crossing box there: the vertex, its 3 edges, its 3 faces, the back face seen through
    // the corner (occluded elements count) and the body.
    let crossing = near([x + 2.0, y - 2.0], [x - 2.0, y + 2.0]);
    assert_eq!(
        crossing,
        vec![
            ElementRef::Vertex { body: A, v },
            ElementRef::edge(A, 1, 5),
            ElementRef::edge(A, 4, 5),
            ElementRef::edge(A, 5, 6),
            ElementRef::Face { body: A, f: 1 },
            ElementRef::Face { body: A, f: 2 },
            ElementRef::Face { body: A, f: 3 },
            ElementRef::Face { body: A, f: 5 },
            ElementRef::Object(A),
        ]
    );
    // A lasso and a touch line.
    let lasso = region_pick(
        &st,
        &camera,
        VIEW,
        &Region::Lasso {
            points: vec![[x - 3.0, y - 3.0], [x + 3.0, y - 3.0], [x, y + 3.0]],
            crossing: false,
        },
        &Filter::of([Kind::Vertex]),
    );
    assert_eq!(lasso, vec![ElementRef::Vertex { body: A, v }]);
    let touch = region_pick(
        &st,
        &camera,
        VIEW,
        &Region::Touch {
            points: vec![[x + 2.0, y - 20.0], [x + 2.0, y + 20.0]],
        },
        &Filter::of([Kind::Vertex]),
    );
    assert_eq!(touch, vec![ElementRef::Vertex { body: A, v }]);
}

#[test]
fn sparse_vertex_ids_pick_the_same() {
    let st = one_cube();
    let camera = Camera::default();
    let dense = region_pick(&st, &camera, VIEW, &EVERYWHERE, &Filter::of([Kind::Face]));
    let mut sparse = st.clone();
    if let Some(m) = sparse.mesh_mut(A) {
        m.next_vertex = 10_000;
        assert!(!dense_ids(m));
    }
    assert_eq!(
        region_pick(
            &sparse,
            &camera,
            VIEW,
            &EVERYWHERE,
            &Filter::of([Kind::Face])
        ),
        dense
    );
    let slab = Slab::new(DVec3::ZERO, Pov::FLOOR_PLAN, 2.0, SlabMode::Centred).unwrap();
    assert_eq!(
        slab_pick(&sparse, &slab, true, &Filter::of([Kind::Face])),
        slab_pick(&st, &slab, true, &Filter::of([Kind::Face]))
    );
}

// ---------------------------------------------------------------------------------------------
// Slabs

#[test]
fn slabs_through_a_box() {
    let mut st = one_cube();
    let empty = Id(300);
    st.objects
        .insert(empty, object("Empty", ObjectKind::Group, None));
    // The lower half: z in [-5, 5].
    let low = Slab::new(DVec3::ZERO, Pov::FLOOR_PLAN, 10.0, SlabMode::Centred).unwrap();
    let pick = |slab: &Slab, crossing, kinds: &[Kind]| -> BTreeSet<ElementRef> {
        slab_pick(&st, slab, crossing, &Filter::of(kinds.iter().copied()))
            .into_iter()
            .collect()
    };
    let bottom = set([0, 1, 2, 3].map(|v| ElementRef::Vertex { body: A, v }));
    assert_eq!(pick(&low, false, &[Kind::Vertex]), bottom);
    assert_eq!(pick(&low, true, &[Kind::Vertex]), bottom);
    assert_eq!(pick(&low, false, &[Kind::Edge]).len(), 4);
    assert_eq!(pick(&low, true, &[Kind::Edge]).len(), 8);
    assert_eq!(pick(&low, false, &[Kind::Face]), faces(A, [0]));
    assert_eq!(pick(&low, true, &[Kind::Face]), faces(A, [0, 2, 3, 4, 5]));
    let objects = [Kind::Body, Kind::Group];
    assert!(pick(&low, false, &objects).is_empty());
    assert_eq!(pick(&low, true, &objects), set([ElementRef::Object(A)]));
    // A slab around the whole box: the body in window mode too (not the empty group).
    let all_of_it = Slab::new(DVec3::ZERO, Pov::FLOOR_PLAN, 30.0, SlabMode::Centred).unwrap();
    assert_eq!(
        pick(&all_of_it, false, &objects),
        set([ElementRef::Object(A)])
    );
    assert_eq!(pick(&all_of_it, false, &[Kind::Face]).len(), 6);
    // Above the box: nothing.
    let above = Slab::new(
        DVec3::new(0.0, 0.0, 50.0),
        Pov::FLOOR_PLAN,
        10.0,
        SlabMode::Centred,
    )
    .unwrap();
    assert!(
        pick(
            &above,
            true,
            &[Kind::Face, Kind::Edge, Kind::Vertex, Kind::Body]
        )
        .is_empty()
    );
    // Hidden or locked: skipped.
    let mut hidden = st.clone();
    let h = tag(&mut hidden, Id(500), false, false);
    hidden.objects.get_mut(&A).unwrap().tags.insert(h);
    assert!(slab_pick(&hidden, &all_of_it, true, &Filter::default()).is_empty());
    let mut locked = st.clone();
    let l = tag(&mut locked, Id(500), true, true);
    locked.objects.get_mut(&A).unwrap().tags.insert(l);
    assert!(slab_pick(&locked, &all_of_it, true, &Filter::default()).is_empty());
}

#[test]
fn slab_picks_record_the_section_slab_on_the_active_plane() {
    let mut st = crate::model::DocumentState::default();
    st.section.depth = 4.0;
    let plane = st.planes.get_mut(&st.active_plane).unwrap();
    plane.origin = DVec3::new(1.0, 2.0, 15.0);
    plane.angles = DVec3::new(90.0, 0.0, 30.0);
    let normal = plane.frame().n;
    let pick = SlabPick::of_section(&st).unwrap();
    assert_eq!(pick.origin, DVec3::new(1.0, 2.0, 15.0));
    assert_eq!(pick.depth, 4.0);
    assert_eq!(pick.placement, SlabMode::Centred);
    let slab = pick.slab().unwrap();
    assert!((slab.frame.n - normal).length() < 1e-9);
    assert_eq!(slab.range(), st.section_slab().unwrap().range());
    assert!((slab.frame.origin - st.section_slab().unwrap().frame.origin).length() < 1e-12);
    let bad = SlabPick {
        pov: Pov::new(-100.0, 0.0, 0.0),
        ..pick
    };
    assert_eq!(bad.slab(), None);
}
