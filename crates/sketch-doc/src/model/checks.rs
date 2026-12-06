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
fn a_section_slab_is_framed_by_its_reference_plane() {
    let st = DocumentState::default();
    let floor = &st.planes[&FLOOR_PLAN];
    let section = Section {
        origin: DVec3::new(1.0, 2.0, 3.0),
        pov: floor.pov,
        height: 5.0,
        depth: 4.0,
        ..Section::default()
    };
    let frame = section.frame().unwrap();
    assert_eq!(frame.origin, DVec3::new(1.0, 2.0, 8.0));
    assert_eq!(frame.n, DVec3::Z);
}
