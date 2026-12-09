// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exact checks of the drawable scene: buffer maps, open contexts and highlights (ROADMAP
//! §6.2: the nightly mutation run must find these functions covered).

use std::collections::BTreeSet;
use std::sync::Arc;

use glam::DVec3;

use super::*;
use crate::model::{Object, Tag};
use crate::polymesh::PolyMesh;

fn object(kind: ObjectKind, parent: Option<Id>) -> Object {
    Object {
        name: "O".into(),
        kind,
        parent,
        transform: DAffine3::IDENTITY,
        tags: BTreeSet::new(),
        mjcf: None,
    }
}

fn body(min: DVec3) -> ObjectKind {
    ObjectKind::Body(Arc::new(PolyMesh::cuboid(min, DVec3::ONE)))
}

/// Box A at the top level; group G holding box B, moved by 10 along X.
fn doc() -> DocumentState {
    let mut st = DocumentState::default();
    st.objects.insert(Id(200), object(body(DVec3::ZERO), None));
    st.objects.insert(Id(300), object(ObjectKind::Group, None));
    st.objects.get_mut(&Id(300)).unwrap().transform = DAffine3::from_translation(DVec3::X * 10.0);
    st.objects
        .insert(Id(301), object(body(DVec3::Z * 5.0), Some(Id(300))));
    st
}

#[test]
fn buffers_map_back_to_elements() {
    let scene = Scene::build(&doc(), &[]);
    assert_eq!(scene.mesh.positions.len(), 16);
    assert_eq!(scene.mesh.triangles.len(), 24);
    assert_eq!(scene.mesh.edges.len(), 24);
    // The second box's buffers start after the first one's.
    assert_eq!(scene.mesh.triangles[12], [8, 11, 10]);
    assert_eq!(scene.mesh.edges[12], [8, 9]);
    assert_eq!(scene.mesh.positions[8], DVec3::new(10.0, 0.0, 5.0));
    assert_eq!(
        scene.vertices[8],
        ElementRef::Vertex {
            body: Id(301),
            v: 0
        }
    );
    assert_eq!(scene.edges[12], ElementRef::edge(Id(301), 0, 1));
    assert_eq!(
        scene.triangle_faces[12],
        ElementRef::Face {
            body: Id(301),
            f: 0
        }
    );
    // At the root the group is the reported object.
    assert_eq!(scene.triangle_objects[0], Id(200));
    assert_eq!(scene.triangle_objects[12], Id(300));
    assert_eq!(scene.vertex_objects[8], Id(300));
}

#[test]
fn an_open_group_reports_its_children() {
    let scene = Scene::build(&doc(), &[Id(300)]);
    assert_eq!(scene.triangle_objects[12], Id(301));
    assert_eq!(scene.vertex_objects[8], Id(301));
    // Outside the open group objects report themselves.
    assert_eq!(scene.triangle_objects[0], Id(200));
}

#[test]
fn hidden_objects_are_left_out() {
    let mut st = doc();
    st.tags.insert(
        Id(500),
        Tag {
            name: "Hidden".into(),
            visible: false,
            locked: false,
        },
    );
    st.objects.get_mut(&Id(300)).unwrap().tags.insert(Id(500));
    let scene = Scene::build(&st, &[]);
    assert_eq!(scene.mesh.triangles.len(), 12);
    assert!(scene.triangle_objects.iter().all(|o| *o == Id(200)));
}

#[test]
fn highlights_of_selected_elements_and_objects() {
    let scene = Scene::build(&doc(), &[]);
    let sel = |e: &[ElementRef]| scene.highlight(&e.iter().copied().collect());
    assert_eq!(sel(&[]), (vec![], vec![], vec![]));
    assert_eq!(
        sel(&[ElementRef::Face {
            body: Id(200),
            f: 1
        }]),
        (vec![2, 3], vec![], vec![])
    );
    let (tris, _, _) = sel(&[ElementRef::Object(Id(300))]);
    assert_eq!(tris, (12..24).collect::<Vec<u32>>());
    // A body inside a closed group, selected in the outliner, is highlighted too.
    let (tris, _, _) = sel(&[ElementRef::Object(Id(301))]);
    assert_eq!(tris, (12..24).collect::<Vec<u32>>());
    assert_eq!(
        scene.placements,
        vec![vec![Id(200)], vec![Id(300), Id(301)]]
    );
    assert_eq!(
        sel(&[
            ElementRef::Vertex {
                body: Id(301),
                v: 1
            },
            ElementRef::edge(Id(200), 0, 1),
        ]),
        (vec![], vec![9], vec![0])
    );
}

#[test]
fn a_mirrored_placement_keeps_its_faces_outwards() {
    let plain = Scene::build(&doc(), &[]);
    let mut st = doc();
    st.objects.get_mut(&Id(200)).unwrap().transform =
        DAffine3::from_scale(DVec3::new(1.0, 1.0, -1.0));
    let mirrored = Scene::build(&st, &[]);
    let [a, b, c] = plain.mesh.triangles[0];
    assert_eq!(mirrored.mesh.triangles[0], [a, c, b]);
    // The other box is placed normally and keeps its winding.
    assert_eq!(mirrored.mesh.triangles[12], plain.mesh.triangles[12]);
}

#[test]
fn a_click_snaps_to_the_nearest_element_the_filter_allows() {
    use crate::selection::Filter;
    let st = doc();
    let scene = Scene::build(&st, &[]);
    // Seen from above, 100 px per unit, y down: the top face of box A is the square
    // (0, 0)–(100, −100) on screen.
    let project = |p: DVec3| [p.x * 100.0, -p.y * 100.0];
    let top = (0..scene.mesh.triangles.len())
        .find(|&i| {
            scene.triangle_faces[i]
                == ElementRef::Face {
                    body: Id(200),
                    f: 1,
                }
        })
        .unwrap();
    let corner = scene
        .mesh
        .positions
        .iter()
        .position(|p| *p == DVec3::new(1.0, 1.0, 1.0))
        .unwrap();
    let back_top = scene
        .mesh
        .edges
        .iter()
        .position(|e| {
            let ends = e.map(|v| scene.mesh.positions[v as usize]);
            ends.contains(&DVec3::new(1.0, 1.0, 1.0)) && ends.contains(&DVec3::new(0.0, 1.0, 1.0))
        })
        .unwrap();
    let snap = |filter: Filter, kind, index, cursor| {
        scene.snap_to_filter(&st, &filter, kind, index, cursor, &project)
    };
    // Every kind allowed: the pick itself.
    assert_eq!(
        snap(Filter::default(), PickedKind::Face, top, [90.0, -90.0]),
        Some((PickedKind::Face, top))
    );
    // Only vertices: the face's corner nearest to the cursor.
    assert_eq!(
        snap(
            Filter::of([Kind::Vertex]),
            PickedKind::Face,
            top,
            [90.0, -90.0]
        ),
        Some((PickedKind::Vertex, corner))
    );
    // Only edges: the face's side nearest to the cursor.
    assert_eq!(
        snap(
            Filter::of([Kind::Edge]),
            PickedKind::Face,
            top,
            [50.0, -95.0]
        ),
        Some((PickedKind::Edge, back_top))
    );
    // Only edges, on a vertex: an edge meeting there.
    let (k, e) = snap(
        Filter::of([Kind::Edge]),
        PickedKind::Vertex,
        corner,
        [60.0, -99.0],
    )
    .unwrap();
    assert_eq!((k, e), (PickedKind::Edge, back_top));
    // Only faces, on an edge: the face under the cursor that uses the edge.
    let (k, t) = snap(
        Filter::of([Kind::Face]),
        PickedKind::Edge,
        back_top,
        [50.0, -95.0],
    )
    .unwrap();
    assert_eq!(k, PickedKind::Face);
    assert_eq!(
        scene.triangle_faces[t],
        ElementRef::Face {
            body: Id(200),
            f: 1
        }
    );
    // Only objects: nothing to snap to (the object stands for the pick).
    assert_eq!(
        snap(
            Filter::of([Kind::Body]),
            PickedKind::Face,
            top,
            [50.0, -50.0]
        ),
        None
    );
}
