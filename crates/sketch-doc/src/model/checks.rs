// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exact checks of the document model: kinds, ids, existence, placements and visibility
//! (ROADMAP §6.2: the nightly mutation run must find these functions covered).

use super::*;

const BOX: Id = Id(200);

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

fn with_box() -> DocumentState {
    let mut st = DocumentState::default();
    st.objects.insert(
        BOX,
        object(
            ObjectKind::Body(Arc::new(PolyMesh::cuboid(DVec3::ZERO, DVec3::ONE))),
            None,
        ),
    );
    st
}

#[test]
fn kinds_by_name() {
    for k in Kind::ALL {
        assert_eq!(Kind::parse(k.name()), Some(k));
    }
    assert_eq!(Kind::Edge.name(), "edge");
    assert_eq!(Kind::SelectionSet.name(), "selection_set");
    assert_eq!(Kind::parse(" Vertices "), Some(Kind::Vertex));
    assert_eq!(Kind::parse("bodies"), Some(Kind::Body));
    assert_eq!(Kind::parse("faces"), Some(Kind::Face));
    assert_eq!(Kind::parse("selection sets"), Some(Kind::SelectionSet));
    assert_eq!(Kind::parse("set"), Some(Kind::SelectionSet));
    assert_eq!(Kind::parse("Selection-Set"), Some(Kind::SelectionSet));
    assert_eq!(Kind::parse("curve"), None);
    let mesh: Vec<Kind> = Kind::ALL
        .into_iter()
        .filter(|k| k.is_mesh_element())
        .collect();
    assert_eq!(mesh, vec![Kind::Vertex, Kind::Edge, Kind::Face]);
}

#[test]
fn ids_are_handed_out_above_every_reserved_one() {
    let mut st = DocumentState::default();
    assert_eq!(st.fresh_id(), Id(101));
    assert_eq!(st.fresh_id(), Id(102));
    st.reserve(Id(500));
    assert_eq!(st.fresh_id(), Id(501));
    st.reserve(Id(7));
    assert_eq!(st.fresh_id(), Id(502));
}

#[test]
fn elements_exist_while_their_mesh_holds_them() {
    let st = with_box();
    assert!(st.exists(&ElementRef::Vertex { body: BOX, v: 7 }));
    assert!(!st.exists(&ElementRef::Vertex { body: BOX, v: 8 }));
    assert!(st.exists(&ElementRef::edge(BOX, 1, 0)));
    assert!(!st.exists(&ElementRef::edge(BOX, 0, 6)));
    assert!(st.exists(&ElementRef::Face { body: BOX, f: 5 }));
    assert!(!st.exists(&ElementRef::Face { body: BOX, f: 6 }));
    assert!(!st.exists(&ElementRef::Vertex { body: Id(9), v: 0 }));
    assert!(st.exists(&ElementRef::Plane(FLOOR_PLAN)));
    assert!(!st.exists(&ElementRef::Tag(Id(1))));
    assert!(st.exists(&ElementRef::Feature(Id(1))));
}

#[test]
fn the_existence_index_answers_like_exists() {
    let st = with_box();
    let mut index = st.existence();
    let mut probes = vec![
        ElementRef::Vertex { body: Id(9), v: 0 },
        ElementRef::Plane(FLOOR_PLAN),
        ElementRef::Tag(Id(1)),
        ElementRef::Object(BOX),
        ElementRef::Object(Id(9)),
    ];
    for k in 0..10 {
        probes.push(ElementRef::Vertex { body: BOX, v: k });
        probes.push(ElementRef::Face { body: BOX, f: k });
        for j in 0..10 {
            probes.push(ElementRef::edge(BOX, k, j));
        }
    }
    for e in &probes {
        assert_eq!(index.exists(e), st.exists(e), "{e:?}");
    }
}

#[test]
fn placements_and_tags_come_from_the_ancestors() {
    let mut st = with_box();
    let (outer, inner) = (Id(300), Id(301));
    st.objects.insert(outer, object(ObjectKind::Group, None));
    st.objects
        .insert(inner, object(ObjectKind::Group, Some(outer)));
    st.objects.get_mut(&BOX).unwrap().parent = Some(inner);
    st.objects.get_mut(&outer).unwrap().transform = DAffine3::from_translation(DVec3::X * 10.0);
    st.objects.get_mut(&inner).unwrap().transform = DAffine3::from_scale(DVec3::splat(2.0));
    st.objects.get_mut(&BOX).unwrap().transform = DAffine3::from_translation(DVec3::Y);
    assert_eq!(st.ancestors(BOX), vec![inner, outer]);
    assert!(st.ancestors(outer).is_empty());
    let p = st.world_transform(BOX).transform_point3(DVec3::ONE);
    assert_eq!(p, DVec3::new(12.0, 4.0, 2.0));
    assert_eq!(st.world_transform(Id(9)), DAffine3::IDENTITY);
    // A hidden tag on an ancestor hides the body; a locked one locks it.
    st.tags.insert(
        Id(500),
        Tag {
            name: "Hidden".into(),
            visible: false,
            locked: false,
        },
    );
    st.tags.insert(
        Id(501),
        Tag {
            name: "Shown".into(),
            visible: true,
            locked: true,
        },
    );
    assert!(st.is_visible(BOX));
    st.objects.get_mut(&inner).unwrap().tags.insert(Id(501));
    assert!(st.is_visible(BOX));
    assert!(st.is_locked(BOX));
    st.objects.get_mut(&outer).unwrap().tags.insert(Id(500));
    assert!(!st.is_visible(BOX));
    assert!(st.is_visible(Id(9)));
    assert_eq!(
        st.effective_tags(BOX),
        [Id(500), Id(501)].into_iter().collect()
    );
    // A cycle of parents ends.
    st.objects.get_mut(&outer).unwrap().parent = Some(inner);
    assert_eq!(st.ancestors(BOX), vec![inner, outer]);
}

#[test]
fn memory_of_meshes_and_other_objects() {
    let mut st = with_box();
    let mesh = st.mesh(BOX).unwrap().bytes();
    assert_eq!(st.bytes(), mesh);
    st.objects.insert(Id(300), object(ObjectKind::Group, None));
    assert_eq!(st.bytes(), mesh + 64);
    assert!(st.mesh(Id(300)).is_none());
    assert!(st.mesh_mut(Id(300)).is_none());
}

#[test]
fn scales_missing_from_old_files_are_not_numbers() {
    assert!(unset_scale().is_nan());
}

#[test]
fn the_section_slab_is_centred_on_the_active_plane() {
    let mut st = DocumentState {
        section: Section {
            depth: 4.0,
            ..Section::default()
        },
        ..DocumentState::default()
    };
    let slab = st.section_slab().unwrap();
    assert_eq!(slab.frame.origin, DVec3::ZERO);
    assert_eq!(slab.frame.n, DVec3::Z);
    assert_eq!(slab.range(), (-2.0, 2.0));
    let plane = st.planes.get_mut(&FLOOR_PLAN).unwrap();
    plane.origin = DVec3::new(1.0, 2.0, 8.0);
    plane.angles = DVec3::new(90.0, 0.0, 0.0);
    let frame = plane.frame();
    let slab = st.section_slab().unwrap();
    assert_eq!(slab.frame, frame);
    assert!(slab.contains(DVec3::new(5.0, 2.0 + 1.9, 100.0)));
    assert!(!slab.contains(DVec3::new(5.0, 2.0 + 2.1, 100.0)));
}

#[test]
fn bodies_and_centre_of_elements() {
    let mut st = with_box();
    let group = Id(300);
    st.objects.insert(group, object(ObjectKind::Group, None));
    let mut inner = object(
        ObjectKind::Body(Arc::new(PolyMesh::cuboid(DVec3::ZERO, DVec3::ONE))),
        Some(group),
    );
    inner.transform = DAffine3::from_translation(DVec3::new(10.0, 0.0, 0.0));
    st.objects.insert(Id(301), inner);
    let m = st.mesh(BOX).unwrap().clone();
    let id_at = |p: DVec3| m.vertices.iter().find(|v| v.pos == p).unwrap().id;
    let (o, x) = (id_at(DVec3::ZERO), id_at(DVec3::X));
    let vertex = ElementRef::Vertex { body: BOX, v: o };
    let edge = ElementRef::Edge {
        body: BOX,
        a: o.min(x),
        b: o.max(x),
    };
    assert_eq!(st.bodies_of(&[vertex]), BTreeSet::from([BOX]));
    assert_eq!(
        st.bodies_of(&[ElementRef::Object(group)]),
        BTreeSet::from([Id(301)])
    );
    assert_eq!(
        st.bodies_of(&[ElementRef::Object(BOX)]),
        BTreeSet::from([BOX])
    );
    assert!(st.bodies_of(&[ElementRef::Tag(Id(5))]).is_empty());
    assert!(st.bodies_of(&[]).is_empty());

    assert_eq!(st.centre_of(&[vertex]), Some(DVec3::ZERO));
    assert_eq!(st.centre_of(&[edge]), Some(DVec3::new(0.5, 0.0, 0.0)));
    assert_eq!(
        st.centre_of(&[vertex, edge]),
        Some(DVec3::new(1.0 / 3.0, 0.0, 0.0))
    );
    let bottom = m
        .faces
        .iter()
        .find(|f| f.verts.iter().all(|v| m.position(*v).unwrap().z == 0.0))
        .unwrap();
    assert_eq!(
        st.centre_of(&[ElementRef::Face {
            body: BOX,
            f: bottom.id
        }]),
        Some(DVec3::new(0.5, 0.5, 0.0))
    );
    // A group counts every vertex of its bodies, in world coordinates.
    assert_eq!(
        st.centre_of(&[ElementRef::Object(group)]),
        Some(DVec3::new(10.5, 0.5, 0.5))
    );
    assert_eq!(st.centre_of(&[ElementRef::Tag(Id(5))]), None);
    assert_eq!(
        st.centre_of(&[ElementRef::Vertex { body: BOX, v: 999 }]),
        None
    );
    assert_eq!(
        st.centre_of(&[ElementRef::Face { body: BOX, f: 999 }]),
        None
    );
}

#[test]
fn plane_sizes_are_read_in_any_unit_or_percent() {
    let mm = |w: f64, h: f64| Ok(Some(DVec2::new(w, h)));
    let read = |t: &str| Plane::parse_size(t, Unit::Millimetre, 200.0);
    assert_eq!(read("2 m; 1 m"), mm(2000.0, 1000.0));
    assert_eq!(read("300 × 150"), mm(300.0, 150.0));
    assert_eq!(read("30 cm x 15 cm"), mm(300.0, 150.0));
    // Percent of the plane's scale of 100 % (200 mm here); one length gives a square.
    assert_eq!(read("50 %; 200 %"), mm(100.0, 400.0));
    assert_eq!(read("1 m"), mm(1000.0, 1000.0));
    // Empty or "auto": sized to the model.
    assert_eq!(read(""), Ok(None));
    assert_eq!(read(" Auto "), Ok(None));
    assert!(read("big").is_err());
    assert!(read("1; 2; 3").is_err());
}

#[test]
fn the_view_shows_what_the_cut_or_the_isolated_slab_leaves() {
    let mut st = with_box();
    st.planes.get_mut(&FLOOR_PLAN).unwrap().origin = DVec3::new(0.0, 0.0, 0.5);
    st.section.depth = 0.2;
    let mesh = st.mesh(BOX).unwrap().clone();
    let vertex_at = |z: f64| {
        let v = mesh.vertices.iter().find(|v| v.pos.z == z).unwrap();
        ElementRef::Vertex { body: BOX, v: v.id }
    };
    let (low, high, body) = (vertex_at(0.0), vertex_at(1.0), ElementRef::Object(BOX));
    assert_eq!(st.shown(), Shown::Everything);
    assert!(st.shows(&st.shown(), &high));
    // Highlight and X-ray only dim or show through: everything is still drawn.
    st.section.mode = "x-ray".into();
    assert_eq!(st.shown(), Shown::Everything);
    // Cut hides what lies above the slab's top.
    st.section.mode = "cut".into();
    let shown = st.shown();
    assert!(matches!(shown, Shown::Below(_)));
    assert!(st.shows(&shown, &low) && !st.shows(&shown, &high) && st.shows(&shown, &body));
    // An isolated slab shows only what reaches into it: the box spans it, its corners do not.
    st.section.isolate = true;
    let shown = st.shown();
    assert!(matches!(shown, Shown::Inside(_)));
    assert!(!st.shows(&shown, &low) && !st.shows(&shown, &high) && st.shows(&shown, &body));
    // With no section mode, an active section plane shows its slab.
    st.section = Section {
        depth: 0.2,
        ..Section::default()
    };
    let id = Id(300);
    st.section_planes.insert(
        id,
        SectionPlane {
            name: "Low".into(),
            origin: DVec3::ZERO,
            pov: sketch_core::Pov::new(0.0, 0.0, 0.0),
            scale: 100.0,
            angles: DVec3::ZERO,
            size: None,
            depth: 0.2,
        },
    );
    st.active_section_plane = Some(id);
    let shown = st.shown();
    assert!(st.shows(&shown, &low) && !st.shows(&shown, &high));
    // A hidden tag hides its objects whatever the section.
    st.active_section_plane = None;
    let tag = Id(400);
    st.tags.insert(
        tag,
        Tag {
            name: "Hidden".into(),
            visible: false,
            locked: false,
        },
    );
    st.objects.get_mut(&BOX).unwrap().tags.insert(tag);
    assert!(!st.shows(&Shown::Everything, &low));
}

#[test]
fn the_tool_frame_turns_by_angles_and_sits_at_the_selection() {
    let mut st = with_box();
    st.planes.get_mut(&FLOOR_PLAN).unwrap().angles = DVec3::new(0.0, 0.0, 30.0);
    let start = st.tool_frame();
    // The frame that follows the plane keeps the plane's turn.
    assert_eq!(start.angles(), Some(DVec3::new(0.0, 0.0, 30.0)));
    // Typed angles turn the frame as a plane's: 90° about Y lays N in the floor plan.
    let turned = start.turned(DVec3::new(0.0, 90.0, 0.0)).unwrap();
    assert_eq!(turned.angles, Some(DVec3::new(0.0, 90.0, 0.0)));
    let a = turned.angles().unwrap();
    assert!((a - DVec3::new(0.0, 90.0, 0.0)).length() < 1e-9, "{a}");
    let n = turned.frame().unwrap().n;
    assert!(n.z.abs() < 1e-9 && (n.length() - 1.0).abs() < 1e-9, "{n}");
    assert!(start.turned(DVec3::new(f64::NAN, 0.0, 0.0)).is_err());
    // The selection source puts the origin at the centre of what is selected.
    let at = turned
        .at_selection(&st, &[ElementRef::Object(BOX)])
        .unwrap();
    assert_eq!(at.source, FrameSource::Selection);
    assert!((at.origin - DVec3::splat(0.5)).length() < 1e-9);
    assert_eq!(at.angles, Some(DVec3::new(0.0, 0.0, 30.0)));
    assert!(turned.at_selection(&st, &[]).is_none());
}
