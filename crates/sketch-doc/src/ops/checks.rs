// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exact checks of every operation, its errors and the lineage it reports (ROADMAP §6.2: the
//! nightly mutation run must find these functions covered).

use super::*;
use crate::construct::{Distance, Input};
use crate::model::Kind;

const BOX: Id = Id(200);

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
    st
}

fn add_body(st: &mut DocumentState, id: Id, parent: Option<Id>) -> Result<Lineage, DocError> {
    Operation::AddBody {
        id,
        name: format!("Body {}", id.0),
        mesh: Arc::new(PolyMesh::cuboid(DVec3::ZERO, DVec3::ONE)),
        parent,
    }
    .apply(st)
}

fn face(f: u32) -> ElementRef {
    ElementRef::Face { body: BOX, f }
}

fn vertex(v: u32) -> ElementRef {
    ElementRef::Vertex { body: BOX, v }
}

fn sorted(mut v: Vec<ElementRef>) -> Vec<ElementRef> {
    v.sort();
    v
}

#[test]
fn script_names_of_operations_and_variants() {
    let mv = Operation::Move {
        elements: Vec::new(),
        delta: DVec3::ZERO,
        via: Vec::new(),
    };
    assert_eq!(mv.name(), "move");
    let split = Operation::SplitEdge {
        body: BOX,
        a: 0,
        b: 1,
        t: 0.5,
    };
    assert_eq!(split.name(), "split_edge");
    assert_eq!(
        variant_name(Some(serde_json::Value::String("all".into()))),
        "all"
    );
    assert_eq!(
        variant_name(Some(serde_json::json!({ "grow": {} }))),
        "grow"
    );
    assert_eq!(variant_name(Some(serde_json::json!({}))), "");
    assert_eq!(variant_name(Some(serde_json::json!(3))), "");
    assert_eq!(variant_name(None), "");
}

#[test]
fn continuous_edits_merge_only_with_their_own_kind() {
    let a = vec![ElementRef::Object(Id(1))];
    let b = vec![ElementRef::Object(Id(2))];
    let mv = |e: &Vec<ElementRef>, d: DVec3| Operation::Move {
        elements: e.clone(),
        delta: d,
        via: Vec::new(),
    };
    assert_eq!(mv(&b, DVec3::Y).merge_after(&mv(&a, DVec3::X)), None);
    let pov = |plane| Operation::SetPlanePov {
        plane,
        pov: Pov::FLOOR_PLAN,
    };
    assert_eq!(pov(Id(5)).merge_after(&pov(Id(5))), Some(pov(Id(5))));
    assert_eq!(pov(Id(6)).merge_after(&pov(Id(5))), None);
    let origin = |plane, x| Operation::SetPlaneOrigin {
        plane,
        origin: DVec3::X * x,
    };
    assert_eq!(
        origin(Id(5), 2.0).merge_after(&origin(Id(5), 1.0)),
        Some(origin(Id(5), 2.0))
    );
    assert_eq!(origin(Id(6), 2.0).merge_after(&origin(Id(5), 1.0)), None);
    let scale = |plane, scale| Operation::SetPlaneScale { plane, scale };
    assert_eq!(
        scale(Id(5), 20.0).merge_after(&scale(Id(5), 10.0)),
        Some(scale(Id(5), 20.0))
    );
    assert_eq!(scale(Id(6), 20.0).merge_after(&scale(Id(5), 10.0)), None);
    let default = |scale| Operation::SetDefaultScale { scale };
    assert_eq!(default(2.0).merge_after(&default(1.0)), Some(default(2.0)));
    let section = |depth| Operation::SetSection {
        section: Section {
            depth,
            ..Section::default()
        },
    };
    assert_eq!(section(2.0).merge_after(&section(1.0)), Some(section(2.0)));
    let rename = |element, name: &str| Operation::Rename {
        element,
        name: name.into(),
    };
    let t = ElementRef::Tag(Id(7));
    assert_eq!(
        rename(t, "b").merge_after(&rename(t, "a")),
        Some(rename(t, "b"))
    );
    assert_eq!(
        rename(ElementRef::Tag(Id(8)), "b").merge_after(&rename(t, "a")),
        None
    );
    // Different kinds never merge.
    assert_eq!(section(2.0).merge_after(&default(1.0)), None);
    assert_eq!(default(1.0).merge_after(&section(2.0)), None);
    assert_eq!(pov(Id(5)).merge_after(&origin(Id(5), 1.0)), None);
}

#[test]
fn bodies_go_into_groups_and_definitions_only() {
    let mut st = with_box();
    let (group, def) = (Id(300), Id(301));
    Operation::Group {
        id: group,
        name: "G".into(),
        members: vec![BOX],
    }
    .apply(&mut st)
    .unwrap();
    assert_eq!(
        add_body(&mut st, Id(400), Some(group)),
        Ok(Lineage::default())
    );
    assert_eq!(st.objects[&Id(400)].parent, Some(group));
    st.definitions.insert(
        def,
        Definition {
            name: "D".into(),
            library: None,
        },
    );
    assert!(add_body(&mut st, Id(401), Some(def)).is_ok());
    assert_eq!(
        add_body(&mut st, Id(402), Some(BOX)),
        Err(DocError::WrongKind)
    );
    assert_eq!(
        add_body(&mut st, Id(403), Some(Id(999))),
        Err(DocError::NoSuchElement)
    );
    assert!(!st.objects.contains_key(&Id(402)));
    // Ids brought by operations are never handed out again.
    assert_eq!(st.fresh_id(), Id(402));
}

#[test]
fn deleting_a_group_reports_its_children() {
    let mut st = with_box();
    add_body(&mut st, Id(201), None).unwrap();
    Operation::Group {
        id: Id(300),
        name: "G".into(),
        members: vec![BOX, Id(201)],
    }
    .apply(&mut st)
    .unwrap();
    let l = Operation::Delete {
        elements: vec![ElementRef::Object(Id(300))],
    }
    .apply(&mut st)
    .unwrap();
    assert_eq!(
        sorted(l.removed),
        sorted(vec![
            ElementRef::Object(BOX),
            ElementRef::Object(Id(201)),
            ElementRef::Object(Id(300))
        ])
    );
    assert!(st.objects.is_empty());
}

#[test]
fn deleting_mesh_elements_deletes_the_faces_using_them() {
    // An edge: its two faces.
    let mut st = with_box();
    let l = Operation::Delete {
        elements: vec![ElementRef::edge(BOX, 0, 1)],
    }
    .apply(&mut st)
    .unwrap();
    let m = st.mesh(BOX).unwrap();
    assert_eq!(m.faces.len(), 4);
    assert!(m.face(0).is_none() && m.face(2).is_none());
    assert!(l.removed.contains(&face(0)) && l.removed.contains(&face(2)));
    assert!(l.removed.contains(&ElementRef::edge(BOX, 0, 1)));
    assert_eq!(l.removed.len(), 2 + 1);
    // A vertex: its three faces, the vertex and its three edges.
    let mut st = with_box();
    let l = Operation::Delete {
        elements: vec![vertex(0)],
    }
    .apply(&mut st)
    .unwrap();
    assert_eq!(st.mesh(BOX).unwrap().faces.len(), 3);
    assert_eq!(
        sorted(l.removed),
        sorted(vec![
            face(0),
            face(2),
            face(4),
            vertex(0),
            ElementRef::edge(BOX, 0, 1),
            ElementRef::edge(BOX, 0, 3),
            ElementRef::edge(BOX, 0, 4),
        ])
    );
    // A face: only that face.
    let mut st = with_box();
    let l = Operation::Delete {
        elements: vec![face(1)],
    }
    .apply(&mut st)
    .unwrap();
    assert_eq!(l.removed, vec![face(1)]);
    assert_eq!(st.mesh(BOX).unwrap().faces.len(), 5);
    // Missing elements and other kinds.
    let mut st = with_box();
    let delete = |e| Operation::Delete { elements: vec![e] };
    assert_eq!(delete(face(9)).apply(&mut st), Err(DocError::NoSuchElement));
    assert_eq!(
        delete(ElementRef::Face {
            body: Id(999),
            f: 0
        })
        .apply(&mut st),
        Err(DocError::NoSuchElement)
    );
    assert_eq!(
        delete(ElementRef::Tag(Id(500))).apply(&mut st),
        Err(DocError::WrongKind)
    );
    assert_eq!(
        delete(ElementRef::Set(Id(500))).apply(&mut st),
        Err(DocError::WrongKind)
    );
}

#[test]
fn deleting_planes() {
    let mut st = with_box();
    Operation::AddPlane {
        id: Id(10),
        name: "Wall".into(),
        origin: DVec3::ZERO,
        pov: Pov::FLOOR_PLAN,
        scale: 100.0,
        angles: None,
    }
    .apply(&mut st)
    .unwrap();
    Operation::SetActivePlane { plane: Id(10) }
        .apply(&mut st)
        .unwrap();
    let delete = |id| Operation::Delete {
        elements: vec![ElementRef::Plane(id)],
    };
    assert_eq!(delete(FLOOR_PLAN).apply(&mut st), Err(DocError::FloorPlan));
    assert_eq!(delete(Id(11)).apply(&mut st), Err(DocError::NoSuchElement));
    let l = delete(Id(10)).apply(&mut st).unwrap();
    assert_eq!(l.removed, vec![ElementRef::Plane(Id(10))]);
    assert_eq!(st.active_plane, FLOOR_PLAN);
    assert!(!st.planes.contains_key(&Id(10)));
}

#[test]
fn moving_objects_and_elements_in_world_coordinates() {
    let mut st = with_box();
    // The box in a group turned by 90° about Z: a world move along X is a local move along -Y.
    Operation::Group {
        id: Id(300),
        name: "G".into(),
        members: vec![BOX],
    }
    .apply(&mut st)
    .unwrap();
    st.objects.get_mut(&Id(300)).unwrap().transform =
        DAffine3::from_rotation_z(std::f64::consts::FRAC_PI_2);
    Operation::Move {
        elements: vec![ElementRef::Object(BOX)],
        delta: DVec3::X * 5.0,
        via: Vec::new(),
    }
    .apply(&mut st)
    .unwrap();
    let t = st.objects[&BOX].transform.translation;
    assert!((t - DVec3::new(0.0, -5.0, 0.0)).length() < 1e-9, "{t}");
    let world = st.world_transform(BOX).transform_point3(DVec3::ZERO);
    assert!((world - DVec3::X * 5.0).length() < 1e-9, "{world}");
    // Vertices and edges move in the same world frame.
    Operation::Move {
        elements: vec![vertex(0), ElementRef::edge(BOX, 6, 7)],
        delta: DVec3::Z * 2.0,
        via: Vec::new(),
    }
    .apply(&mut st)
    .unwrap();
    let m = st.mesh(BOX).unwrap();
    assert_eq!(m.position(0), Some(DVec3::new(0.0, 0.0, 2.0)));
    assert_eq!(m.position(6), Some(DVec3::new(10.0, 10.0, 12.0)));
    assert_eq!(m.position(7), Some(DVec3::new(0.0, 10.0, 12.0)));
    assert_eq!(m.position(5), Some(DVec3::new(10.0, 0.0, 10.0)));
    assert_eq!(
        Operation::Move {
            elements: vec![ElementRef::Tag(Id(1))],
            delta: DVec3::X,
            via: Vec::new(),
        }
        .apply(&mut st),
        Err(DocError::WrongKind)
    );
    assert_eq!(
        Operation::Move {
            elements: vec![face(99)],
            delta: DVec3::X,
            via: Vec::new(),
        }
        .apply(&mut st),
        Err(DocError::NoSuchElement)
    );
}

#[test]
fn locked_and_missing_elements_cannot_be_edited() {
    let mut st = with_box();
    assert_eq!(check_editable(&st, &face(0)), Ok(()));
    assert_eq!(check_editable(&st, &ElementRef::Object(BOX)), Ok(()));
    assert_eq!(check_editable(&st, &face(99)), Err(DocError::NoSuchElement));
    assert_eq!(
        check_editable(&st, &ElementRef::Object(Id(999))),
        Err(DocError::NoSuchElement)
    );
    assert_eq!(
        check_editable(
            &st,
            &ElementRef::Vertex {
                body: Id(999),
                v: 0
            }
        ),
        Err(DocError::NoSuchElement)
    );
    assert_eq!(
        check_editable(&st, &ElementRef::Plane(FLOOR_PLAN)),
        Err(DocError::WrongKind)
    );
    st.tags.insert(
        Id(500),
        Tag {
            name: "Lock".into(),
            visible: true,
            locked: true,
        },
    );
    st.objects.get_mut(&BOX).unwrap().tags.insert(Id(500));
    assert_eq!(check_editable(&st, &face(0)), Err(DocError::Locked));
    assert_eq!(
        Operation::SplitEdge {
            body: BOX,
            a: 0,
            b: 1,
            t: 0.5
        }
        .apply(&mut st),
        Err(DocError::Locked)
    );
}

#[test]
fn split_edges_must_exist() {
    let mut st = with_box();
    let split = |a, b, t| Operation::SplitEdge { body: BOX, a, b, t };
    assert_eq!(
        split(0, 6, 0.5).apply(&mut st),
        Err(DocError::NoSuchElement)
    );
    split(1, 0, 2.0).apply(&mut st).unwrap();
    // Clamped to the end: the new vertex sits on vertex 0.
    assert_eq!(st.mesh(BOX).unwrap().position(8), Some(DVec3::ZERO));
}

#[test]
fn merging_vertices_reports_what_became_of_the_edges() {
    let mut st = with_box();
    let merge = |keep, remove| Operation::MergeVertices {
        body: BOX,
        keep,
        remove,
    };
    assert_eq!(merge(0, 99).apply(&mut st), Err(DocError::NoSuchElement));
    assert_eq!(merge(99, 0).apply(&mut st), Err(DocError::NoSuchElement));
    // Merge 1 into 0: edge 0–1 collapses; 1–2 becomes 0–2 (new), 1–5 becomes 0–5 (new).
    let l = merge(0, 1).apply(&mut st).unwrap();
    assert_eq!(l.merged[0], (vec![vertex(0), vertex(1)], vertex(0)));
    let mut merged: Vec<_> = l.merged[1..].to_vec();
    merged.sort_by_key(|(old, _)| old[0]);
    assert_eq!(
        merged,
        vec![
            (
                vec![ElementRef::edge(BOX, 1, 2)],
                ElementRef::edge(BOX, 0, 2)
            ),
            (
                vec![ElementRef::edge(BOX, 1, 5)],
                ElementRef::edge(BOX, 0, 5)
            ),
        ]
    );
    assert!(l.removed.contains(&ElementRef::edge(BOX, 0, 1)));
    assert!(st.mesh(BOX).unwrap().position(1).is_none());
}

#[test]
fn merging_the_corners_of_a_lone_triangle_removes_every_edge() {
    let mut st = DocumentState::default();
    let tri = sketch_core::TriMesh {
        positions: vec![DVec3::ZERO, DVec3::X, DVec3::Y],
        triangles: vec![[0, 1, 2]],
        edges: Vec::new(),
    };
    Operation::AddBody {
        id: BOX,
        name: "Triangle".into(),
        mesh: Arc::new(PolyMesh::from_trimesh(&tri)),
        parent: None,
    }
    .apply(&mut st)
    .unwrap();
    // The face vanishes, so 1–2 does not live on as 0–2: nothing holds that edge any more.
    let l = Operation::MergeVertices {
        body: BOX,
        keep: 0,
        remove: 1,
    }
    .apply(&mut st)
    .unwrap();
    assert_eq!(l.merged, vec![(vec![vertex(0), vertex(1)], vertex(0))]);
    let edges = [(0, 1), (0, 2), (1, 2)].map(|(a, b)| ElementRef::edge(BOX, a, b));
    for e in &edges {
        assert!(l.removed.contains(e), "{e:?}");
    }
    assert!(l.removed.contains(&face(0)));
}

#[test]
fn groups_need_one_parent_and_dissolve_into_it() {
    let mut st = with_box();
    add_body(&mut st, Id(201), None).unwrap();
    add_body(&mut st, Id(202), None).unwrap();
    let group = |id, members: Vec<Id>| Operation::Group {
        id,
        name: "G".into(),
        members,
    };
    group(Id(300), vec![BOX, Id(201)]).apply(&mut st).unwrap();
    // Members inside a group: the new group goes into it.
    group(Id(301), vec![Id(201)]).apply(&mut st).unwrap();
    assert_eq!(st.objects[&Id(301)].parent, Some(Id(300)));
    assert_eq!(
        group(Id(302), vec![BOX, Id(202)]).apply(&mut st),
        Err(DocError::WrongKind)
    );
    assert_eq!(
        group(Id(302), vec![]).apply(&mut st),
        Err(DocError::NoSuchElement)
    );
    assert_eq!(
        group(Id(302), vec![Id(999)]).apply(&mut st),
        Err(DocError::NoSuchElement)
    );
    assert_eq!(
        group(Id(302), vec![BOX, Id(999)]).apply(&mut st),
        Err(DocError::NoSuchElement)
    );
    // Ungrouping keeps world placements.
    st.objects.get_mut(&Id(300)).unwrap().transform = DAffine3::from_translation(DVec3::X * 7.0);
    let l = Operation::Ungroup { group: Id(300) }
        .apply(&mut st)
        .unwrap();
    assert_eq!(l.removed, vec![ElementRef::Object(Id(300))]);
    assert_eq!(st.objects[&BOX].parent, None);
    assert_eq!(st.objects[&BOX].transform.translation, DVec3::X * 7.0);
    assert_eq!(
        Operation::Ungroup { group: BOX }.apply(&mut st),
        Err(DocError::WrongKind)
    );
    assert_eq!(
        Operation::Ungroup { group: Id(300) }.apply(&mut st),
        Err(DocError::NoSuchElement)
    );
}

#[test]
fn components_and_their_errors() {
    let mut st = with_box();
    assert_eq!(
        Operation::PlaceInstance {
            id: Id(301),
            definition: Id(300),
            transform: DAffine3::IDENTITY
        }
        .apply(&mut st),
        Err(DocError::NoSuchElement)
    );
    assert_eq!(
        Operation::MakeUnique {
            instance: BOX,
            definition: Id(400),
            copies: vec![]
        }
        .apply(&mut st),
        Err(DocError::WrongKind)
    );
    assert_eq!(
        Operation::MakeUnique {
            instance: Id(999),
            definition: Id(400),
            copies: vec![]
        }
        .apply(&mut st),
        Err(DocError::NoSuchElement)
    );
    Operation::MakeComponent {
        definition: Id(300),
        instance: Id(301),
        name: "Part".into(),
        members: vec![BOX],
    }
    .apply(&mut st)
    .unwrap();
    assert_eq!(st.objects[&BOX].parent, Some(Id(300)));
    assert_eq!(st.objects[&Id(301)].name, "Part");
    // Copies beyond the ids given get fresh ids.
    Operation::MakeUnique {
        instance: Id(301),
        definition: Id(400),
        copies: vec![],
    }
    .apply(&mut st)
    .unwrap();
    assert_eq!(st.children(Some(Id(400))).len(), 1);
    assert_eq!(st.definitions[&Id(400)].name, "Part");
}

#[test]
fn renaming_every_kind() {
    let mut st = with_box();
    Operation::CreateTag {
        id: Id(500),
        name: "T".into(),
    }
    .apply(&mut st)
    .unwrap();
    Operation::CreateSet {
        id: Id(600),
        name: "S".into(),
        recipe: SetRecipe::Static { elements: vec![] },
    }
    .apply(&mut st)
    .unwrap();
    let rename = |element| Operation::Rename {
        element,
        name: "New".into(),
    };
    for e in [
        ElementRef::Object(BOX),
        ElementRef::Tag(Id(500)),
        ElementRef::Set(Id(600)),
        ElementRef::Plane(FLOOR_PLAN),
    ] {
        rename(e).apply(&mut st).unwrap();
    }
    assert_eq!(st.objects[&BOX].name, "New");
    assert_eq!(st.tags[&Id(500)].name, "New");
    assert_eq!(st.sets[&Id(600)].name, "New");
    assert_eq!(st.planes[&FLOOR_PLAN].name, "New");
    for e in [
        ElementRef::Object(Id(9)),
        ElementRef::Tag(Id(9)),
        ElementRef::Set(Id(9)),
        ElementRef::Plane(Id(9)),
    ] {
        assert_eq!(rename(e).apply(&mut st), Err(DocError::NoSuchElement));
    }
    assert_eq!(rename(face(0)).apply(&mut st), Err(DocError::WrongKind));
    // Tags: assignment, visibility, locking.
    assert_eq!(
        Operation::SetTags {
            objects: vec![BOX],
            tags: vec![Id(9)]
        }
        .apply(&mut st),
        Err(DocError::NoSuchElement)
    );
    assert_eq!(
        Operation::SetTags {
            objects: vec![Id(9)],
            tags: vec![Id(500)]
        }
        .apply(&mut st),
        Err(DocError::NoSuchElement)
    );
    Operation::SetTagVisible {
        tag: Id(500),
        visible: false,
    }
    .apply(&mut st)
    .unwrap();
    assert!(!st.tags[&Id(500)].visible);
    assert_eq!(
        Operation::SetTagVisible {
            tag: Id(9),
            visible: false
        }
        .apply(&mut st),
        Err(DocError::NoSuchElement)
    );
    let l = Operation::DeleteSet { set: Id(600) }
        .apply(&mut st)
        .unwrap();
    assert_eq!(l.removed, vec![ElementRef::Set(Id(600))]);
    assert_eq!(
        Operation::DeleteSet { set: Id(600) }.apply(&mut st),
        Err(DocError::NoSuchElement)
    );
}

#[test]
fn planes_check_their_inputs() {
    let mut st = with_box();
    let add = |origin, pov, scale| Operation::AddPlane {
        id: Id(10),
        name: "P".into(),
        origin,
        pov,
        scale,
        angles: None,
    };
    let zero = Pov::new(-100.0, 0.0, 0.0);
    assert!(matches!(
        add(DVec3::ZERO, zero, 100.0).apply(&mut st),
        Err(DocError::Pov(_))
    ));
    assert!(matches!(
        add(DVec3::ZERO, Pov::FLOOR_PLAN, 0.0).apply(&mut st),
        Err(DocError::Pov(PovError::Scale))
    ));
    assert_eq!(
        add(DVec3::new(f64::NAN, 0.0, 0.0), Pov::FLOOR_PLAN, 100.0).apply(&mut st),
        Err(DocError::NotFinite)
    );
    add(DVec3::X, Pov::FLOOR_PLAN, 100.0)
        .apply(&mut st)
        .unwrap();
    assert_eq!(
        Operation::SetPlaneOrigin {
            plane: Id(10),
            origin: DVec3::splat(f64::INFINITY)
        }
        .apply(&mut st),
        Err(DocError::NotFinite)
    );
    assert_eq!(
        Operation::SetPlaneOrigin {
            plane: Id(11),
            origin: DVec3::ZERO
        }
        .apply(&mut st),
        Err(DocError::NoSuchElement)
    );
    assert_eq!(
        Operation::SetActivePlane { plane: Id(11) }.apply(&mut st),
        Err(DocError::NoSuchElement)
    );
    assert!(matches!(
        Operation::SetPlaneScale {
            plane: Id(10),
            scale: -1.0
        }
        .apply(&mut st),
        Err(DocError::Pov(PovError::Scale))
    ));
    Operation::SetPlaneScale {
        plane: Id(10),
        scale: 250.0,
    }
    .apply(&mut st)
    .unwrap();
    assert_eq!(st.planes[&Id(10)].scale, 250.0);
    let size = |s| Operation::SetPlaneSize {
        plane: Id(10),
        size: s,
    };
    for bad in [
        DVec2::new(0.0, 1.0),
        DVec2::new(1.0, -1.0),
        DVec2::new(f64::NAN, 1.0),
    ] {
        assert_eq!(size(Some(bad)).apply(&mut st), Err(DocError::PlaneSize));
    }
    size(Some(DVec2::new(300.0, 200.0))).apply(&mut st).unwrap();
    assert_eq!(st.planes[&Id(10)].size, Some(DVec2::new(300.0, 200.0)));
    assert_eq!(
        size(None).merge_after(&size(Some(DVec2::ONE))),
        Some(size(None))
    );
    size(None).apply(&mut st).unwrap();
    assert_eq!(st.planes[&Id(10)].size, None);
    assert_eq!(
        Operation::SetPlaneSize {
            plane: Id(99),
            size: None
        }
        .apply(&mut st),
        Err(DocError::NoSuchElement)
    );
    Operation::SetDefaultScale { scale: 40.0 }
        .apply(&mut st)
        .unwrap();
    assert_eq!(st.pov_scale, 40.0);
    // Construction planes follow their inputs until moved by hand.
    Operation::AddConstructionPlane {
        id: Id(12),
        name: "Above".into(),
        construction: Construction::Offset {
            base: Input::Plane(Id(10)),
            distance: Distance::Mm(5.0),
        },
        scale: 100.0,
    }
    .apply(&mut st)
    .unwrap();
    assert_eq!(st.planes[&Id(12)].origin, DVec3::new(1.0, 0.0, 5.0));
    Operation::SetPlaneOrigin {
        plane: Id(10),
        origin: DVec3::Z,
    }
    .apply(&mut st)
    .unwrap();
    assert_eq!(st.planes[&Id(12)].origin, DVec3::new(0.0, 0.0, 6.0));
    Operation::SetConstruction {
        plane: Id(12),
        construction: Construction::Offset {
            base: Input::Plane(Id(10)),
            distance: Distance::Mm(2.0),
        },
    }
    .apply(&mut st)
    .unwrap();
    assert_eq!(st.planes[&Id(12)].origin, DVec3::new(0.0, 0.0, 3.0));
    assert_eq!(
        Operation::SetConstruction {
            plane: Id(10),
            construction: Construction::Offset {
                base: Input::Plane(FLOOR_PLAN),
                distance: Distance::Mm(2.0),
            },
        }
        .apply(&mut st),
        Err(DocError::WrongKind)
    );
    Operation::SetPlanePov {
        plane: Id(12),
        pov: Pov::FLOOR_PLAN,
    }
    .apply(&mut st)
    .unwrap();
    assert!(st.planes[&Id(12)].construction.is_none());
}

#[test]
fn section_settings_are_checked() {
    let mut st = with_box();
    let set = |section: Section| Operation::SetSection { section }.apply(&mut st.clone());
    let ok = Section {
        mode: "cut".into(),
        ..Section::default()
    };
    assert!(set(ok.clone()).is_ok());
    assert!(
        set(Section {
            depth: 0.0,
            ..ok.clone()
        })
        .is_ok()
    );
    for bad in [
        Section {
            mode: "sideways".into(),
            ..ok.clone()
        },
        Section {
            depth: f64::INFINITY,
            ..ok.clone()
        },
        Section {
            depth: -1.0,
            ..ok.clone()
        },
    ] {
        assert_eq!(set(bad.clone()), Err(DocError::WrongKind), "{bad:?}");
    }
    Operation::SetSection {
        section: ok.clone(),
    }
    .apply(&mut st)
    .unwrap();
    assert_eq!(st.section, ok);
    let _ = Kind::Body;
}

#[test]
fn soft_selection_settings_are_checked() {
    let st = with_box();
    let set = |soft: SoftSelection| Operation::SetSoftSelection { soft }.apply(&mut st.clone());
    let ok = SoftSelection {
        r_in: 2.0,
        r_out: 6.0,
        ..SoftSelection::default()
    };
    assert!(set(ok.clone()).is_ok());
    // Equal radii (a hard edge) and a zero inner radius are allowed.
    for fine in [
        SoftSelection {
            r_in: 6.0,
            ..ok.clone()
        },
        SoftSelection {
            r_in: 0.0,
            r_out: 0.0,
            ..ok.clone()
        },
    ] {
        assert!(set(fine.clone()).is_ok(), "{fine:?}");
    }
    for bad in [
        SoftSelection {
            r_in: -0.5,
            ..ok.clone()
        },
        SoftSelection {
            r_in: 7.0,
            ..ok.clone()
        },
        SoftSelection {
            r_in: f64::NAN,
            ..ok.clone()
        },
        SoftSelection {
            r_out: f64::INFINITY,
            ..ok.clone()
        },
        SoftSelection {
            centre: DVec3::new(f64::NAN, 0.0, 0.0),
            ..ok.clone()
        },
        SoftSelection {
            radii: DVec3::new(1.0, 0.0, 1.0),
            ..ok.clone()
        },
        SoftSelection {
            radii: DVec3::new(1.0, 1.0, f64::INFINITY),
            ..ok.clone()
        },
    ] {
        assert_eq!(set(bad.clone()), Err(DocError::WrongKind), "{bad:?}");
    }
    let mut st = st;
    Operation::SetSoftSelection { soft: ok.clone() }
        .apply(&mut st)
        .unwrap();
    assert_eq!(st.soft, Some(ok));
    let clear = Operation::ClearSoftSelection;
    clear.apply(&mut st).unwrap();
    assert_eq!(st.soft, None);
    assert_eq!(clear.apply(&mut st), Err(DocError::NoSuchElement));
    assert_eq!(clear.label(), "Turn off soft selection");
    assert_eq!(clear.name(), "clear_soft_selection");
    assert_eq!(clear.merge_after(&clear), None);
}

#[test]
fn soft_selection_edits_merge_and_have_a_label() {
    let a = Operation::SetSoftSelection {
        soft: SoftSelection::default(),
    };
    let b = Operation::SetSoftSelection {
        soft: SoftSelection {
            r_out: 50.0,
            ..SoftSelection::default()
        },
    };
    assert_eq!(b.merge_after(&a), Some(b.clone()));
    assert_eq!(b.label(), "Change soft selection");
    assert_eq!(b.name(), "set_soft_selection");
    let section = Operation::SetSection {
        section: Section::default(),
    };
    assert_eq!(b.merge_after(&section), None);
    assert_eq!(section.merge_after(&b), None);
}

#[test]
fn soft_weights_of_the_box() {
    let mut st = with_box();
    assert!(st.soft_weights(None).is_empty());
    st.soft = Some(SoftSelection {
        centre: DVec3::ZERO,
        r_in: 5.0,
        r_out: 15.0,
        profile: sketch_core::Falloff::Linear,
        ..SoftSelection::default()
    });
    let w = st.soft_weights(None);
    assert_eq!(w.len(), 8);
    let at = |p: DVec3| {
        let m = st.mesh(BOX).unwrap();
        let v = m.vertices.iter().find(|v| v.pos == p).unwrap().id;
        w.iter()
            .find(|(e, _)| *e == ElementRef::Vertex { body: BOX, v })
            .unwrap()
            .1
    };
    assert_eq!(at(DVec3::ZERO), 1.0);
    assert_eq!(at(DVec3::new(10.0, 0.0, 0.0)), 0.5);
    assert_eq!(at(DVec3::new(10.0, 10.0, 10.0)), 0.0);
    // Only the bodies asked for.
    let none = BTreeSet::from([Id(999)]);
    assert!(st.soft_weights(Some(&none)).is_empty());
    let boxed = BTreeSet::from([BOX]);
    assert_eq!(st.soft_weights(Some(&boxed)), w);
}

#[test]
fn soft_weights_follow_placement_and_skip_definitions() {
    let mut st = DocumentState {
        soft: Some(SoftSelection {
            r_in: 0.5,
            r_out: 0.5,
            ..SoftSelection::default()
        }),
        ..DocumentState::default()
    };
    add_body(&mut st, Id(201), None).unwrap();
    st.objects.get_mut(&Id(201)).unwrap().transform =
        glam::DAffine3::from_translation(DVec3::new(100.0, 0.0, 0.0));
    st.definitions.insert(
        Id(400),
        crate::model::Definition {
            name: "D".into(),
            library: None,
        },
    );
    add_body(&mut st, Id(202), Some(Id(400))).unwrap();
    let w = st.soft_weights(None);
    // Body 201 is moved away, so all its weights are 0; body 202 is in a definition.
    assert_eq!(w.len(), 8);
    assert!(w.iter().all(
        |(e, w)| *w == 0.0 && matches!(e, ElementRef::Vertex { body, .. } if *body == Id(201))
    ));
    st.objects.get_mut(&Id(201)).unwrap().transform = glam::DAffine3::IDENTITY;
    assert_eq!(
        st.soft_weights(None)
            .iter()
            .filter(|(_, w)| *w == 1.0)
            .count(),
        1
    );
}

fn add_section_plane(st: &mut DocumentState, id: Id, z: f64) -> Result<Lineage, DocError> {
    Operation::AddSectionPlane {
        id,
        name: format!("Section {}", id.0),
        origin: DVec3::new(0.0, 0.0, z),
        pov: Pov::FLOOR_PLAN,
        scale: 100.0,
        angles: None,
        size: None,
        depth: None,
    }
    .apply(st)
}

#[test]
fn section_planes_are_added_activated_moved_and_removed() {
    let mut st = with_box();
    add_section_plane(&mut st, Id(500), 5.0).unwrap();
    assert_eq!(st.active_section_plane, Some(Id(500)));
    assert!(st.next_id >= 500);
    add_section_plane(&mut st, Id(501), 7.0).unwrap();
    assert_eq!(st.active_section_plane, Some(Id(501)));
    let p = &st.section_planes[&Id(500)];
    assert_eq!(
        (p.name.as_str(), p.origin.z, p.scale),
        ("Section 500", 5.0, 100.0)
    );
    assert_eq!(p.slab().unwrap().range(), (0.0, 0.0));
    assert_eq!(p.frame().unwrap().n, DVec3::Z);

    let activate = |plane| Operation::SetActiveSectionPlane { plane };
    activate(Some(Id(500))).apply(&mut st).unwrap();
    assert_eq!(st.active_section_plane, Some(Id(500)));
    activate(None).apply(&mut st).unwrap();
    assert_eq!(st.active_section_plane, None);
    assert_eq!(
        activate(Some(Id(999))).apply(&mut st),
        Err(DocError::NoSuchElement)
    );

    let edit = |plane, z: f64, pov| Operation::EditSectionPlane {
        plane,
        origin: DVec3::new(0.0, 0.0, z),
        pov,
    };
    edit(Id(500), 8.0, Pov::FRONT).apply(&mut st).unwrap();
    assert_eq!(st.section_planes[&Id(500)].origin.z, 8.0);
    assert_eq!(st.section_planes[&Id(500)].pov, Pov::FRONT);
    assert_eq!(
        edit(Id(999), 1.0, Pov::FLOOR_PLAN).apply(&mut st),
        Err(DocError::NoSuchElement)
    );
    assert!(
        edit(Id(500), f64::NAN, Pov::FLOOR_PLAN)
            .apply(&mut st)
            .is_err()
    );
    assert!(
        edit(Id(500), 1.0, Pov::new(f64::NAN, 0.0, 0.0))
            .apply(&mut st)
            .is_err()
    );

    // Removing the active one leaves none active; removing another keeps it.
    activate(Some(Id(501))).apply(&mut st).unwrap();
    Operation::RemoveSectionPlane { plane: Id(500) }
        .apply(&mut st)
        .unwrap();
    assert_eq!(st.active_section_plane, Some(Id(501)));
    Operation::RemoveSectionPlane { plane: Id(501) }
        .apply(&mut st)
        .unwrap();
    assert_eq!(st.active_section_plane, None);
    assert!(st.section_planes.is_empty());
    assert_eq!(
        Operation::RemoveSectionPlane { plane: Id(501) }.apply(&mut st),
        Err(DocError::NoSuchElement)
    );
}

#[test]
fn section_plane_inputs_are_checked() {
    let mut st = with_box();
    let add = |origin: DVec3, pov: Pov, scale: f64| Operation::AddSectionPlane {
        id: Id(500),
        name: "S".into(),
        origin,
        pov,
        scale,
        angles: None,
        size: None,
        depth: None,
    };
    let before = st.clone();
    assert!(
        add(DVec3::NAN, Pov::FLOOR_PLAN, 100.0)
            .apply(&mut st)
            .is_err()
    );
    assert!(
        add(DVec3::ZERO, Pov::new(f64::NAN, 0.0, 0.0), 100.0)
            .apply(&mut st)
            .is_err()
    );
    assert!(
        add(DVec3::ZERO, Pov::FLOOR_PLAN, 0.0)
            .apply(&mut st)
            .is_err()
    );
    assert_eq!(st, before);
}

#[test]
fn section_plane_edits_merge_and_have_labels() {
    let edit = |plane, z: f64| Operation::EditSectionPlane {
        plane: Id(plane),
        origin: DVec3::new(0.0, 0.0, z),
        pov: Pov::FLOOR_PLAN,
    };
    assert_eq!(edit(5, 2.0).merge_after(&edit(5, 1.0)), Some(edit(5, 2.0)));
    assert_eq!(edit(5, 2.0).merge_after(&edit(6, 1.0)), None);
    let labels = [
        (
            Operation::AddSectionPlane {
                id: Id(1),
                name: String::new(),
                origin: DVec3::ZERO,
                pov: Pov::FLOOR_PLAN,
                scale: 1.0,
                angles: None,
                size: None,
                depth: None,
            },
            "Add section plane",
            "add_section_plane",
        ),
        (edit(5, 1.0), "Move section plane", "edit_section_plane"),
        (
            Operation::SetActiveSectionPlane { plane: None },
            "Switch section plane",
            "set_active_section_plane",
        ),
        (
            Operation::RemoveSectionPlane { plane: Id(5) },
            "Remove section plane",
            "remove_section_plane",
        ),
    ];
    for (op, label, name) in labels {
        assert_eq!(op.label(), label);
        assert_eq!(op.name(), name);
    }
}

#[test]
fn the_tool_frame_follows_the_plane_until_set_or_locked() {
    use crate::model::{FrameSource, ToolFrame};
    let mut st = DocumentState::default();
    let plane = st.active_plane;
    st.planes.get_mut(&plane).unwrap().angles =
        crate::Plane::angles_of_pov(sketch_core::Pov::new(0.0, 0.0, 50.0)).unwrap();
    st.planes.get_mut(&plane).unwrap().scale = 250.0;
    let f = st.tool_frame();
    assert_eq!(f.source, FrameSource::Plane);
    assert_eq!(f.pov, sketch_core::Pov::new(0.0, 0.0, 50.0));
    assert_eq!(f.scale, 250.0);
    assert!(!f.locked);
    let typed = ToolFrame {
        source: FrameSource::Typed,
        origin: DVec3::new(1.0, 2.0, 3.0),
        pov: sketch_core::Pov::new(0.0, 0.0, 100.0),
        scale: 40.0,
        locked: false,
    };
    let op = Operation::SetToolFrame { frame: Some(typed) };
    assert_eq!(op.label(), "Change tool frame");
    assert_eq!(op.name(), "set_tool_frame");
    op.apply(&mut st).unwrap();
    assert_eq!(st.tool_frame(), typed);
    // A stored plane frame is followed while unlocked, kept while locked.
    let snapshot = ToolFrame {
        source: FrameSource::Plane,
        ..typed
    };
    Operation::SetToolFrame {
        frame: Some(snapshot),
    }
    .apply(&mut st)
    .unwrap();
    assert_eq!(st.tool_frame().pov, sketch_core::Pov::new(0.0, 0.0, 50.0));
    let locked = ToolFrame {
        locked: true,
        ..snapshot
    };
    Operation::SetToolFrame {
        frame: Some(locked),
    }
    .apply(&mut st)
    .unwrap();
    assert_eq!(st.tool_frame(), locked);
    Operation::SetToolFrame { frame: None }
        .apply(&mut st)
        .unwrap();
    assert_eq!(st.tool_frame.as_ref(), None);
    // Invalid frames are refused and leave the state as it was.
    let before = st.clone();
    for bad in [
        ToolFrame {
            scale: 0.0,
            ..typed
        },
        ToolFrame {
            scale: f64::NAN,
            ..typed
        },
        ToolFrame {
            pov: sketch_core::Pov::new(f64::NAN, 0.0, 0.0),
            ..typed
        },
        ToolFrame {
            origin: DVec3::new(f64::INFINITY, 0.0, 0.0),
            ..typed
        },
    ] {
        assert!(
            Operation::SetToolFrame { frame: Some(bad) }
                .apply(&mut st)
                .is_err()
        );
        assert_eq!(st, before);
    }
    // Consecutive changes merge into the last one.
    let a = Operation::SetToolFrame { frame: Some(typed) };
    let b = Operation::SetToolFrame { frame: None };
    assert_eq!(b.merge_after(&a), Some(b.clone()));
    assert_eq!(
        b.merge_after(&Operation::SetSection {
            section: Default::default()
        }),
        None
    );
}

#[test]
fn frame_sources() {
    use crate::model::FrameSource;
    for s in FrameSource::ALL {
        assert_eq!(FrameSource::parse(s.name()), Some(s));
        assert!(!s.label().is_empty());
    }
    assert_eq!(FrameSource::parse("nope"), None);
    let labels: std::collections::BTreeSet<_> =
        FrameSource::ALL.iter().map(|s| s.label()).collect();
    assert_eq!(labels.len(), 5);
    assert_eq!(FrameSource::Picked.label(), "Picked geometry");
}

fn world_frame() -> crate::model::ToolFrame {
    crate::model::ToolFrame {
        source: crate::model::FrameSource::World,
        origin: DVec3::ZERO,
        pov: Pov::FLOOR_PLAN,
        scale: 100.0,
        locked: false,
    }
}

fn transform(
    elements: Vec<ElementRef>,
    kind: TransformKind,
    copy: bool,
    ids: Vec<Id>,
) -> Operation {
    Operation::Transform {
        elements,
        frame: world_frame(),
        kind,
        copy,
        ids,
        via: Vec::new(),
        cut: None,
    }
}

fn origin_of(st: &DocumentState, id: Id) -> DVec3 {
    st.world_transform(id).translation
}

#[test]
fn transform_kinds_and_their_copies() {
    let mv = TransformKind::Move { by: DVec3::X };
    let rot = TransformKind::Rotate {
        axis: Axis::N,
        degrees: 90.0,
    };
    let sc = TransformKind::Scale {
        factors: DVec3::ONE,
    };
    let lin = TransformKind::LinearArray {
        axis: Axis::U,
        count: 3,
        spacing: 5.0,
    };
    let circ = TransformKind::CircularArray {
        count: 4,
        angle: 360.0,
    };
    let labels: Vec<_> = [mv, rot, sc, TransformKind::Mirror, lin, circ]
        .iter()
        .map(|k| k.label())
        .collect();
    assert_eq!(
        labels,
        [
            "Move",
            "Rotate",
            "Scale",
            "Mirror",
            "Linear array",
            "Circular array"
        ]
    );
    assert!(
        lin.is_array() && circ.is_array() && !mv.is_array() && !TransformKind::Mirror.is_array()
    );
    assert_eq!((mv.copies(false), mv.copies(true)), (0, 1));
    assert_eq!((lin.copies(false), lin.copies(true)), (2, 2));
    assert_eq!(circ.copies(false), 3);
    let f = world_frame().frame().unwrap();
    assert_eq!(lin.transforms(&f).unwrap().len(), 2);
    assert_eq!(mv.transforms(&f).unwrap().len(), 1);
    assert_eq!(transform(vec![], mv, false, vec![]).name(), "transform");
    assert_eq!(transform(vec![], rot, false, vec![]).label(), "Rotate");
}

#[test]
fn transforms_move_objects_and_mesh_vertices() {
    let mut st = with_box();
    transform(
        vec![ElementRef::Object(BOX)],
        TransformKind::Move {
            by: DVec3::new(1.0, 2.0, 3.0),
        },
        false,
        vec![],
    )
    .apply(&mut st)
    .unwrap();
    assert_eq!(origin_of(&st, BOX), DVec3::new(1.0, 2.0, 3.0));
    // A face moves only its own vertices, in the body's local coordinates.
    let m = st.mesh(BOX).unwrap();
    let top = m
        .faces
        .iter()
        .find(|f| f.verts.iter().all(|v| m.position(*v).unwrap().z == 10.0))
        .unwrap()
        .id;
    transform(
        vec![face(top)],
        TransformKind::Scale {
            factors: DVec3::new(1.0, 1.0, 2.0),
        },
        false,
        vec![],
    )
    .apply(&mut st)
    .unwrap();
    let m = st.mesh(BOX).unwrap();
    let zs: BTreeSet<i64> = m.vertices.iter().map(|v| v.pos.z as i64).collect();
    // World z of the top was 13; doubled about the world origin it is 26, i.e. 23 locally.
    assert_eq!(zs, BTreeSet::from([0, 23]));
    // An edge brings both its ends; a lone vertex itself.
    let v0 = m.vertices.iter().find(|v| v.pos == DVec3::ZERO).unwrap().id;
    transform(
        vec![vertex(v0)],
        TransformKind::Move { by: DVec3::X },
        false,
        vec![],
    )
    .apply(&mut st)
    .unwrap();
    assert!(st.mesh(BOX).unwrap().position(v0).unwrap() == DVec3::X);
    // Tags and missing faces cannot be transformed; an invalid frame or factor is refused.
    let before = st.clone();
    assert_eq!(
        transform(
            vec![ElementRef::Tag(Id(1))],
            TransformKind::Mirror,
            false,
            vec![]
        )
        .apply(&mut st),
        Err(DocError::WrongKind)
    );
    assert_eq!(
        transform(vec![face(999)], TransformKind::Mirror, false, vec![]).apply(&mut st),
        Err(DocError::NoSuchElement)
    );
    assert_eq!(
        transform(
            vec![ElementRef::Object(BOX)],
            TransformKind::Scale {
                factors: DVec3::ZERO
            },
            false,
            vec![]
        )
        .apply(&mut st),
        Err(DocError::Transform(TransformError::ZeroScale))
    );
    let mut bad = transform(
        vec![ElementRef::Object(BOX)],
        TransformKind::Mirror,
        false,
        vec![],
    );
    if let Operation::Transform { frame, .. } = &mut bad {
        frame.pov = Pov::new(-100.0, 0.0, 0.0);
    }
    assert_eq!(bad.apply(&mut st), Err(DocError::WrongKind));
    assert_eq!(st, before);
}

#[test]
fn copies_get_the_given_ids_and_keep_the_subtree() {
    let mut st = with_box();
    let group = Id(300);
    Operation::Group {
        id: group,
        name: "G".into(),
        members: vec![BOX],
    }
    .apply(&mut st)
    .unwrap();
    assert_eq!(subtree_size(&st, group), 2);
    assert_eq!(subtree_size(&st, BOX), 1);
    let mv = TransformKind::Move {
        by: DVec3::new(0.0, 20.0, 0.0),
    };
    let el = vec![ElementRef::Object(group)];
    // Copies need whole objects, exactly the ids they use, and ids not in use.
    let before = st.clone();
    assert_eq!(
        transform(vec![face(1)], mv, true, vec![Id(400)]).apply(&mut st),
        Err(DocError::CopyNeedsObjects)
    );
    assert_eq!(
        transform(vec![ElementRef::Object(Id(999))], mv, true, vec![Id(400)]).apply(&mut st),
        Err(DocError::NoSuchElement)
    );
    assert_eq!(
        transform(el.clone(), mv, true, vec![Id(400)]).apply(&mut st),
        Err(DocError::WrongKind)
    );
    assert_eq!(
        transform(el.clone(), mv, true, vec![Id(400), BOX]).apply(&mut st),
        Err(DocError::WrongKind)
    );
    assert_eq!(st, before);
    transform(el.clone(), mv, true, vec![Id(400), Id(401)])
        .apply(&mut st)
        .unwrap();
    assert_eq!(st.objects[&Id(401)].parent, Some(Id(400)));
    assert_eq!(st.objects[&Id(400)].parent, None);
    assert_eq!(origin_of(&st, Id(401)), DVec3::new(0.0, 20.0, 0.0));
    assert_eq!(origin_of(&st, BOX), DVec3::ZERO);
    assert!(st.next_id >= 401);
    // An array makes count − 1 copies, each further along.
    let lin = TransformKind::LinearArray {
        axis: Axis::U,
        count: 3,
        spacing: 15.0,
    };
    transform(
        vec![ElementRef::Object(BOX)],
        lin,
        false,
        vec![Id(500), Id(501)],
    )
    .apply(&mut st)
    .unwrap();
    assert_eq!(origin_of(&st, Id(500)), DVec3::new(15.0, 0.0, 0.0));
    assert_eq!(origin_of(&st, Id(501)), DVec3::new(30.0, 0.0, 0.0));
    // A copy inside a group stays in the group.
    assert_eq!(st.objects[&Id(500)].parent, Some(group));
}

#[test]
fn dragged_transforms_merge() {
    let el = vec![ElementRef::Object(BOX)];
    let m = |kind| transform(el.clone(), kind, false, vec![]);
    let mv = |x: f64| m(TransformKind::Move { by: DVec3::X * x });
    assert_eq!(mv(1.0).merge_after(&mv(2.0)), Some(mv(3.0)));
    let rot = |axis, d| m(TransformKind::Rotate { axis, degrees: d });
    assert_eq!(
        rot(Axis::U, 10.0).merge_after(&rot(Axis::U, 20.0)),
        Some(rot(Axis::U, 30.0))
    );
    assert_eq!(rot(Axis::U, 10.0).merge_after(&rot(Axis::W, 20.0)), None);
    let sc = |k: f64| {
        m(TransformKind::Scale {
            factors: DVec3::splat(k),
        })
    };
    assert_eq!(sc(2.0).merge_after(&sc(3.0)), Some(sc(6.0)));
    assert_eq!(mv(1.0).merge_after(&sc(3.0)), None);
    assert_eq!(
        m(TransformKind::Mirror).merge_after(&m(TransformKind::Mirror)),
        None
    );
    // Copies, other elements or another frame do not merge.
    let copy = transform(
        el.clone(),
        TransformKind::Move { by: DVec3::X },
        true,
        vec![Id(9)],
    );
    assert_eq!(copy.merge_after(&mv(1.0)), None);
    assert_eq!(mv(1.0).merge_after(&copy), None);
    let other = transform(
        vec![face(1)],
        TransformKind::Move { by: DVec3::X },
        false,
        vec![],
    );
    assert_eq!(mv(1.0).merge_after(&other), None);
    let mut moved = mv(1.0);
    if let Operation::Transform { frame, .. } = &mut moved {
        frame.origin = DVec3::X;
    }
    assert_eq!(mv(1.0).merge_after(&moved), None);
}

#[test]
fn typed_transform_values() {
    let mut f = world_frame();
    f.scale = 200.0;
    let p = |tool, text| {
        TransformKind::parse(
            tool,
            text,
            Unit::Millimetre,
            sketch_core::AngleUnit::Degree,
            &f,
        )
    };
    assert_eq!(
        p("move", "1; 2; 3"),
        Ok(TransformKind::Move {
            by: DVec3::new(1.0, 2.0, 3.0)
        })
    );
    assert_eq!(
        p("move", "10 %"),
        Ok(TransformKind::Move {
            by: DVec3::new(0.0, 0.0, 20.0)
        })
    );
    // V of a zero POV with 200 mm: 200 mm along N.
    assert_eq!(
        p("move", " v "),
        Ok(TransformKind::Move {
            by: DVec3::new(0.0, 0.0, 200.0)
        })
    );
    assert_eq!(p("move", "POV"), p("move", "v"));
    assert!(p("move", "1; 2").is_err() && p("move", "a; b; c").is_err());
    assert_eq!(
        p("rotate", "45°"),
        Ok(TransformKind::Rotate {
            axis: Axis::N,
            degrees: 45.0
        })
    );
    assert_eq!(
        p("rotate", "U -22,5"),
        Ok(TransformKind::Rotate {
            axis: Axis::U,
            degrees: -22.5
        })
    );
    assert!(p("rotate", "x 45").is_err());
    assert_eq!(
        p("scale", "2"),
        Ok(TransformKind::Scale {
            factors: DVec3::splat(2.0)
        })
    );
    assert_eq!(
        p("scale", "2; 1; 0,5"),
        Ok(TransformKind::Scale {
            factors: DVec3::new(2.0, 1.0, 0.5)
        })
    );
    assert!(p("scale", "2; 1").is_err());
    assert_eq!(p("mirror", "anything"), Ok(TransformKind::Mirror));
    assert_eq!(
        p("array", "5; 20 mm"),
        Ok(TransformKind::LinearArray {
            axis: Axis::U,
            count: 5,
            spacing: 20.0
        })
    );
    assert_eq!(
        p("array", "n 3; 50 %"),
        Ok(TransformKind::LinearArray {
            axis: Axis::N,
            count: 3,
            spacing: 100.0
        })
    );
    assert_eq!(
        p("array", "6; 360°"),
        Ok(TransformKind::CircularArray {
            count: 6,
            angle: 360.0
        })
    );
    assert_eq!(
        p("array", "6; 90deg"),
        Ok(TransformKind::CircularArray {
            count: 6,
            angle: 90.0
        })
    );
    for bad in ["5", "x; 5 mm", "5; nope", "5; x°"] {
        assert!(p("array", bad).is_err(), "{bad}");
    }
    assert_eq!(p("pen", "1"), Err("Choose a tool"));
}

#[test]
fn frames_from_a_source_or_a_direction() {
    use crate::model::{FrameSource, ToolFrame};
    let mut st = with_box();
    st.pov_scale = 250.0;
    let typed = ToolFrame {
        source: FrameSource::Typed,
        origin: DVec3::splat(5.0),
        pov: Pov::new(0.0, 0.0, 100.0),
        scale: 40.0,
        locked: true,
    };
    let plane = typed.with_source(&st, FrameSource::Plane);
    let active = &st.planes[&st.active_plane];
    assert_eq!(plane.source, FrameSource::Plane);
    assert_eq!(
        (plane.origin, plane.pov, plane.scale, plane.locked),
        (active.origin, active.pov(), active.scale, true)
    );
    let world = typed.with_source(&st, FrameSource::World);
    assert_eq!(world.source, FrameSource::World);
    assert_eq!(
        (world.origin, world.pov, world.scale),
        (DVec3::ZERO, Pov::FLOOR_PLAN, 250.0)
    );
    let view = typed.with_source(&st, FrameSource::View);
    assert_eq!(
        view,
        ToolFrame {
            source: FrameSource::View,
            ..typed
        }
    );
    // Facing the front: the canonical POV of −Y, origin and scale kept.
    let front = typed.facing(FrameSource::View, -DVec3::Y).unwrap();
    assert_eq!(front.source, FrameSource::View);
    assert_eq!(front.pov, Pov::canonical_from_normal(-DVec3::Y).unwrap());
    assert_eq!((front.origin, front.scale), (typed.origin, typed.scale));
    assert!(typed.facing(FrameSource::View, DVec3::ZERO).is_err());
}

#[test]
fn circular_arrays_and_edges_in_place() {
    let f = world_frame().frame().unwrap();
    let circ = TransformKind::CircularArray {
        count: 4,
        angle: 360.0,
    };
    assert_eq!(circ.transforms(&f).unwrap().len(), 3);
    let nan = TransformKind::CircularArray {
        count: 4,
        angle: f64::NAN,
    };
    assert_eq!(nan.transforms(&f), Err(TransformError::NotFinite));
    let nan = TransformKind::LinearArray {
        axis: Axis::U,
        count: 4,
        spacing: f64::NAN,
    };
    assert_eq!(nan.transforms(&f), Err(TransformError::NotFinite));
    // An edge moves both of its ends and nothing else.
    let mut st = with_box();
    let m = st.mesh(BOX).unwrap();
    let id = |p: DVec3| m.vertices.iter().find(|v| v.pos == p).unwrap().id;
    let (a, b, c) = (id(DVec3::ZERO), id(DVec3::Z * 10.0), id(DVec3::X * 10.0));
    transform(
        vec![ElementRef::edge(BOX, a, b)],
        TransformKind::Move { by: DVec3::Y },
        false,
        vec![],
    )
    .apply(&mut st)
    .unwrap();
    let m = st.mesh(BOX).unwrap();
    assert_eq!(m.position(a), Some(DVec3::Y));
    assert_eq!(m.position(b), Some(DVec3::new(0.0, 1.0, 10.0)));
    assert_eq!(m.position(c), Some(DVec3::X * 10.0));
}

fn insert_component(definition: Id, instance: Id, body: Id) -> Operation {
    Operation::InsertComponent {
        definition,
        instance,
        name: "Chair".into(),
        library: "furniture/chair".into(),
        bodies: vec![LibraryBody {
            id: body,
            name: "Seat".into(),
            mesh: Arc::new(PolyMesh::cuboid(DVec3::ZERO, DVec3::ONE)),
            transform: DAffine3::from_translation(DVec3::X),
        }],
        transform: DAffine3::from_translation(DVec3::Z * 5.0),
    }
}

#[test]
fn insert_component_makes_a_library_definition_and_one_instance() {
    let mut st = with_box();
    let op = insert_component(Id(300), Id(301), Id(302));
    assert_eq!(op.label(), "Insert component");
    op.apply(&mut st).unwrap();
    let d = &st.definitions[&Id(300)];
    assert_eq!(
        (d.name.as_str(), d.library.as_deref()),
        ("Chair", Some("furniture/chair"))
    );
    let body = &st.objects[&Id(302)];
    assert_eq!((body.name.as_str(), body.parent), ("Seat", Some(Id(300))));
    assert_eq!(body.transform.translation, DVec3::X);
    let inst = &st.objects[&Id(301)];
    assert_eq!(
        inst.kind,
        ObjectKind::Instance {
            definition: Id(300)
        }
    );
    assert_eq!((inst.name.as_str(), inst.parent), ("Chair", None));
    assert_eq!(inst.transform.translation, DVec3::Z * 5.0);
    // The ids are reserved: the highest one is the last id in use.
    assert!(st.next_id == 302);
}

#[test]
fn insert_component_refuses_bad_ids_bodies_and_transforms() {
    let refused = |op: Operation| {
        let mut st = with_box();
        let before = st.clone();
        assert_eq!(op.apply(&mut st), Err(DocError::WrongKind));
        assert_eq!(st, before);
    };
    // Ids used already (an object, a definition) or twice.
    refused(insert_component(BOX, Id(301), Id(302)));
    refused(insert_component(Id(300), BOX, Id(302)));
    refused(insert_component(Id(300), Id(301), BOX));
    refused(insert_component(Id(300), Id(300), Id(302)));
    refused(insert_component(Id(300), Id(301), Id(301)));
    let mut st = with_box();
    insert_component(Id(300), Id(301), Id(302))
        .apply(&mut st)
        .unwrap();
    assert_eq!(
        insert_component(Id(300), Id(401), Id(402)).apply(&mut st),
        Err(DocError::WrongKind)
    );
    // No bodies, a transform that is not finite, a broken mesh.
    let mut op = insert_component(Id(300), Id(301), Id(302));
    if let Operation::InsertComponent { bodies, .. } = &mut op {
        bodies.clear();
    }
    refused(op);
    let mut op = insert_component(Id(300), Id(301), Id(302));
    if let Operation::InsertComponent { transform, .. } = &mut op {
        transform.translation.x = f64::NAN;
    }
    refused(op);
    let mut op = insert_component(Id(300), Id(301), Id(302));
    if let Operation::InsertComponent { bodies, .. } = &mut op {
        let mut mesh = PolyMesh::cuboid(DVec3::ZERO, DVec3::ONE);
        mesh.faces[0].verts.push(9999);
        bodies[0].mesh = Arc::new(mesh);
    }
    refused(op);
}

fn slab_cut(pieces: Vec<SlabPiece>, whole: Vec<Id>) -> SlabCut {
    SlabCut {
        normal: DVec3::Z,
        origin: DVec3::new(0.0, 0.0, 5.0),
        range: (-2.0, 2.0),
        pieces,
        whole,
        keep: false,
    }
}

fn piece(body: Id, piece: Id) -> SlabPiece {
    SlabPiece {
        body,
        piece,
        name: "Box slice".into(),
    }
}

fn cutting(cut: SlabCut, copy: bool) -> Operation {
    let Operation::Transform {
        elements,
        frame,
        kind,
        ids,
        via,
        ..
    } = transform(
        vec![ElementRef::Face { body: BOX, f: 0 }],
        TransformKind::Move { by: DVec3::X },
        copy,
        vec![],
    )
    else {
        unreachable!()
    };
    Operation::Transform {
        elements,
        frame,
        kind,
        copy,
        ids,
        via,
        cut: Some(cut),
    }
}

#[test]
fn a_transform_with_a_cut_moves_the_slice_and_the_selection_follows_it() {
    let mut st = with_box();
    let lineage = cutting(slab_cut(vec![piece(BOX, Id(300))], vec![]), false)
        .apply(&mut st)
        .unwrap();
    assert_eq!(origin_of(&st, Id(300)), DVec3::X);
    assert_eq!(origin_of(&st, BOX), DVec3::ZERO);
    assert_eq!(st.objects[&Id(300)].name, "Box slice");
    assert_eq!(
        lineage.split,
        vec![(
            ElementRef::Face { body: BOX, f: 0 },
            vec![ElementRef::Object(Id(300))]
        )]
    );
    assert_eq!(
        slab_cut(vec![piece(BOX, Id(300))], vec![Id(7)]).results(),
        [ElementRef::Object(Id(300)), ElementRef::Object(Id(7))]
    );
    // A slab that misses the body after an earlier edit cuts nothing.
    let mut st = with_box();
    let mut far = slab_cut(vec![piece(BOX, Id(300))], vec![]);
    far.origin.z = 100.0;
    cutting(far, false).apply(&mut st).unwrap();
    assert!(!st.objects.contains_key(&Id(300)));
    assert_eq!(origin_of(&st, BOX), DVec3::ZERO);
    // A slab around the whole body moves it whole.
    let mut around = slab_cut(vec![piece(BOX, Id(300))], vec![]);
    around.range = (-20.0, 20.0);
    cutting(around, false).apply(&mut st).unwrap();
    assert!(!st.objects.contains_key(&Id(300)));
    assert_eq!(origin_of(&st, BOX), DVec3::X);
}

#[test]
fn a_transform_with_a_bad_cut_changes_nothing() {
    let st = with_box();
    let refused = |cut: SlabCut, copy: bool| {
        let mut s = st.clone();
        let r = cutting(cut, copy).apply(&mut s);
        assert_eq!(s, st);
        r.err()
    };
    let ok = || slab_cut(vec![piece(BOX, Id(300))], vec![]);
    let mut c = ok();
    c.normal = DVec3::new(0.0, 0.0, 2.0);
    assert_eq!(refused(c, false), Some(DocError::WrongKind));
    let mut c = ok();
    c.range = (2.0, -2.0);
    assert_eq!(refused(c, false), Some(DocError::WrongKind));
    let mut c = ok();
    c.origin.x = f64::NAN;
    assert_eq!(refused(c, false), Some(DocError::WrongKind));
    // The new object's id is in use, or one body is cut twice.
    assert_eq!(
        refused(slab_cut(vec![piece(BOX, BOX)], vec![]), false),
        Some(DocError::WrongKind)
    );
    assert_eq!(
        refused(
            slab_cut(vec![piece(BOX, Id(300)), piece(BOX, Id(301))], vec![]),
            false
        ),
        Some(DocError::WrongKind)
    );
    // Missing bodies and copies.
    assert_eq!(
        refused(slab_cut(vec![piece(Id(9), Id(300))], vec![]), false),
        Some(DocError::NoSuchElement)
    );
    assert_eq!(
        refused(slab_cut(vec![], vec![Id(9)]), false),
        Some(DocError::NoSuchElement)
    );
    assert_eq!(refused(ok(), true), Some(DocError::WrongKind));
    // A locked body is not cut.
    let mut locked = st.clone();
    Operation::CreateTag {
        id: Id(500),
        name: "Locked".into(),
    }
    .apply(&mut locked)
    .unwrap();
    Operation::SetTags {
        objects: vec![BOX],
        tags: vec![Id(500)],
    }
    .apply(&mut locked)
    .unwrap();
    Operation::SetTagLocked {
        tag: Id(500),
        locked: true,
    }
    .apply(&mut locked)
    .unwrap();
    assert_eq!(
        cutting(ok(), false).apply(&mut locked).err(),
        Some(DocError::Locked)
    );
}

#[test]
fn a_copy_with_a_cut_keeps_the_body_whole_and_moves_a_copy_of_the_slice() {
    let mut st = with_box();
    let mut cut = slab_cut(vec![piece(BOX, Id(300))], vec![]);
    cut.keep = true;
    let lineage = cutting(cut.clone(), true).apply(&mut st).unwrap();
    assert_eq!(st.mesh(BOX).unwrap().faces.len(), 6);
    assert_eq!(origin_of(&st, Id(300)), DVec3::X);
    let zs: Vec<f64> = st
        .mesh(Id(300))
        .unwrap()
        .vertices
        .iter()
        .map(|v| v.pos.z)
        .collect();
    assert!(zs.iter().all(|z| (3.0..=7.0).contains(z)));
    assert_eq!(lineage.split[0].1, [ElementRef::Object(Id(300))]);
    // A slab around the whole body copies it whole.
    let mut st = with_box();
    let mut around = cut.clone();
    around.range = (-20.0, 20.0);
    cutting(around, true).apply(&mut st).unwrap();
    assert_eq!(st.mesh(Id(300)).unwrap().faces.len(), 6);
    assert_eq!(origin_of(&st, BOX), DVec3::ZERO);
    // The copy flag and the cut must agree.
    let mut s = with_box();
    assert_eq!(
        cutting(cut, false).apply(&mut s).err(),
        Some(DocError::WrongKind)
    );
}

#[test]
fn a_drag_after_a_cut_merges_into_the_cut() {
    let cut = cutting(slab_cut(vec![piece(BOX, Id(300))], vec![]), false);
    let next = transform(
        vec![ElementRef::Object(Id(300))],
        TransformKind::Move { by: DVec3::X },
        false,
        vec![],
    );
    let Some(Operation::Transform {
        kind: TransformKind::Move { by },
        cut: Some(_),
        elements,
        ..
    }) = next.merge_after(&cut)
    else {
        panic!("not merged")
    };
    assert_eq!(by, DVec3::new(2.0, 0.0, 0.0));
    assert_eq!(elements, [ElementRef::Face { body: BOX, f: 0 }]);
    // Another element, or a second cut, starts a new step.
    let other = transform(
        vec![ElementRef::Object(BOX)],
        TransformKind::Move { by: DVec3::X },
        false,
        vec![],
    );
    assert!(other.merge_after(&cut).is_none());
    assert!(cut.merge_after(&cut).is_none());
}
