// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checks of the component library: the bundled set, user folders, search, loading, placement
//! and the insert operation (ROADMAP §7 M2).

use super::*;
use crate::model::Object;
use sketch_core::{Frame, Pov};

/// A fresh, empty temporary folder for one test.
fn temp_folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("skl-library-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A document with one box of `size` at `min`.
fn box_document(min: DVec3, size: DVec3) -> Document {
    let mut doc = Document::new();
    let id = doc.fresh_id();
    doc.apply(Operation::AddBody {
        id,
        name: "Box".into(),
        mesh: Arc::new(PolyMesh::cuboid(min, size)),
        parent: None,
    })
    .unwrap();
    doc
}

fn write_box(path: &Path, min: DVec3, size: DVec3) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    file::save(&box_document(min, size), path, None).unwrap();
}

fn item(id: &str) -> LibraryItem {
    find(&bundled(), id).unwrap().clone()
}

#[test]
fn the_bundled_set_has_100_parts_in_seven_categories_in_order() {
    let items = bundled();
    assert_eq!(items.len(), 100);
    let counts: Vec<usize> = CATEGORIES
        .iter()
        .map(|(k, _)| items.iter().filter(|i| i.category == *k).count())
        .collect();
    assert_eq!(counts, [18, 19, 15, 14, 12, 9, 13]);
    // Sorted by category rank, then by name.
    let keys: Vec<(usize, String)> = items
        .iter()
        .map(|i| {
            let rank = CATEGORIES
                .iter()
                .position(|(k, _)| *k == i.category)
                .unwrap();
            (rank, i.name.clone())
        })
        .collect();
    let mut sorted = keys.clone();
    sorted.sort();
    assert_eq!(keys, sorted);
    assert_eq!(items[0].id, "furniture/armchair");
    assert_eq!(items[0].name, "Armchair");
    assert_eq!(items[0].source, Source::Bundled);
    assert_eq!(items[99].id, "buildings/window");
}

#[test]
fn every_bundled_part_loads_and_stands_on_its_origin() {
    for i in bundled() {
        let part = load(&i).unwrap_or_else(|e| panic!("{}: {}", i.id, e.message_id()));
        assert!(!part.bodies.is_empty(), "{}", i.id);
        let (lo, hi) = bounds_of(&part.bodies).unwrap();
        assert!(lo.z.abs() < 1e-9, "{} bottom at {}", i.id, lo.z);
        assert!(((lo.x + hi.x) / 2.0).abs() < 1e-9, "{}", i.id);
        assert!(((lo.y + hi.y) / 2.0).abs() < 1e-9, "{}", i.id);
        assert!((hi - lo - part.size).length() < 1e-9, "{}", i.id);
        assert!(part.size.min_element() > 0.0, "{}", i.id);
    }
}

#[test]
fn bundled_parts_carry_reuse_licence_information() {
    // REUSE.toml annotates `data/**` (and so every library file) as CC-BY-SA-4.0.
    let reuse = include_str!("../../../../REUSE.toml");
    let data = reuse
        .split("[[annotations]]")
        .find(|a| a.contains("\"data/**\""))
        .expect("an annotation for data/**");
    assert!(data.contains("SPDX-License-Identifier = \"CC-BY-SA-4.0\""));
    assert!(
        include_str!("../../../../LICENSES/CC-BY-SA-4.0.txt")
            .contains("Attribution-ShareAlike 4.0")
    );
}

#[test]
fn display_names_and_category_labels() {
    assert_eq!(display_name("cutting_board"), "Cutting board");
    assert_eq!(display_name("bird-house"), "Bird house");
    assert_eq!(display_name("  "), "");
    assert_eq!(display_name("élan"), "Élan");
    assert_eq!(category_label("garden"), "Garden and nature");
    assert_eq!(category_label("my_parts"), "My parts");
}

#[test]
fn a_user_folder_is_scanned_with_categories_from_sub_folders() {
    let dir = temp_folder("scan");
    write_box(&dir.join("loose.skl"), DVec3::ZERO, DVec3::ONE);
    write_box(&dir.join("garden/bird_house.SKL"), DVec3::ZERO, DVec3::ONE);
    write_box(&dir.join("garden/deep/a/b.skl"), DVec3::ZERO, DVec3::ONE);
    write_box(
        &dir.join("garden/deep/a/b/c/too_deep.skl"),
        DVec3::ZERO,
        DVec3::ONE,
    );
    write_box(&dir.join(".hidden/secret.skl"), DVec3::ZERO, DVec3::ONE);
    write_box(&dir.join(".dot.skl"), DVec3::ZERO, DVec3::ONE);
    std::fs::write(dir.join("notes.txt"), "not a part").unwrap();
    let items = scan_folder(&dir);
    let found: Vec<(&str, &str)> = items
        .iter()
        .map(|i| (i.name.as_str(), i.category.as_str()))
        .collect();
    let own = dir.file_name().unwrap().to_string_lossy().into_owned();
    assert_eq!(
        found,
        [
            ("Bird house", "garden"),
            ("B", "garden"),
            ("Loose", own.as_str())
        ]
    );
    let bird = &items[0];
    assert_eq!(bird.source, Source::File(dir.join("garden/bird_house.SKL")));
    assert_eq!(bird.id, dir.join("garden/bird_house.SKL").to_string_lossy());
    assert!(scan_folder(&dir.join("missing")).is_empty());
    // Folders come after the bundled set; the same folder twice gives each part once.
    let all = items_in(&[dir.clone(), dir.clone()]);
    assert_eq!(all.len(), 103);
    assert_eq!(all[100].name, "Bird house");
    std::fs::remove_dir_all(&dir).unwrap();
}

fn items_in(folders: &[PathBuf]) -> Vec<LibraryItem> {
    items(folders)
}

#[test]
fn default_folders_follow_xdg_and_the_environment() {
    let os = |s: &str| Some(std::ffi::OsString::from(s));
    assert_eq!(
        default_folders_in(os("/data"), os("/home/u"), None),
        [PathBuf::from("/data/sketchlinux/library")]
    );
    assert_eq!(
        default_folders_in(
            os(""),
            os("/home/u"),
            os("/a::/b:/home/u/.local/share/sketchlinux/library")
        ),
        [
            PathBuf::from("/home/u/.local/share/sketchlinux/library"),
            PathBuf::from("/a"),
            PathBuf::from("/b"),
        ]
    );
    assert_eq!(
        default_folders_in(None, None, os("/x")),
        [PathBuf::from("/x")]
    );
    assert!(default_folders_in(None, None, None).is_empty());
    // The real environment goes through the same rules.
    assert_eq!(
        default_folders(),
        default_folders_in(
            std::env::var_os("XDG_DATA_HOME"),
            std::env::var_os("HOME"),
            std::env::var_os("SKETCHLINUX_LIBRARY"),
        )
    );
}

#[test]
fn search_matches_names_translations_and_categories() {
    let items = bundled();
    let polish = |s: &str| match s {
        "Cup" => "Filiżanka".to_owned(),
        "Vehicles" => "Pojazdy".to_owned(),
        other => other.to_owned(),
    };
    let ids = |q: &str| -> Vec<String> {
        search(&items, q, &polish)
            .into_iter()
            .map(|i| i.id.clone())
            .collect()
    };
    assert_eq!(ids("  CUP "), ["kitchen/cup"]);
    assert_eq!(ids("filiż"), ["kitchen/cup"]);
    assert_eq!(ids("pojazdy").len(), 9);
    assert_eq!(ids("vehicles").len(), 9);
    assert_eq!(ids("garden and").len(), 12);
    assert_eq!(ids("").len(), 100);
    assert!(ids("no such thing").is_empty());
}

#[test]
fn loading_reports_missing_damaged_and_empty_parts() {
    let missing = LibraryItem {
        id: "furniture/unicorn".into(),
        name: "Unicorn".into(),
        category: "furniture".into(),
        source: Source::Bundled,
    };
    assert_eq!(load(&missing), Err(LibraryError::NoSuchItem));
    assert_eq!(
        LibraryError::NoSuchItem.message_id(),
        "There is no such part in the library"
    );
    let dir = temp_folder("errors");
    let bad = dir.join("bad.skl");
    std::fs::write(&bad, "not a zip").unwrap();
    let damaged = LibraryItem {
        source: Source::File(bad),
        ..missing.clone()
    };
    let err = load(&damaged).unwrap_err();
    assert!(matches!(err, LibraryError::File(_)));
    assert_eq!(err.message_id(), "The file is not a SketchLinux document");
    let empty = dir.join("empty.skl");
    file::save(&Document::new(), &empty, None).unwrap();
    let err = load(&LibraryItem {
        source: Source::File(empty),
        ..missing
    })
    .unwrap_err();
    assert_eq!(err, LibraryError::Empty);
    assert_eq!(err.message_id(), "The library file has no bodies to insert");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_part_is_centred_on_the_bottom_of_its_bounding_box() {
    let doc = box_document(DVec3::new(10.0, -20.0, 5.0), DVec3::new(4.0, 6.0, 8.0));
    let part = part_of(doc.state()).unwrap();
    assert_eq!(part.size, DVec3::new(4.0, 6.0, 8.0));
    assert_eq!(
        bounds_of(&part.bodies),
        Some((DVec3::new(-2.0, -3.0, 0.0), DVec3::new(2.0, 3.0, 8.0)))
    );
    assert_eq!(part.bodies[0].0, "Box");
}

#[test]
fn world_bodies_follow_groups_and_instances_but_not_definitions() {
    let mut st = DocumentState::default();
    let body = |name: &str, parent, x: f64| Object {
        name: name.into(),
        kind: ObjectKind::Body(Arc::new(PolyMesh::cuboid(DVec3::ZERO, DVec3::ONE))),
        parent,
        transform: DAffine3::from_translation(DVec3::new(x, 0.0, 0.0)),
        tags: BTreeSet::new(),
        mjcf: None,
    };
    st.objects.insert(Id(1), body("Loose", None, 100.0));
    st.objects.insert(
        Id(2),
        Object {
            name: "Group".into(),
            kind: ObjectKind::Group,
            parent: None,
            transform: DAffine3::from_translation(DVec3::new(0.0, 10.0, 0.0)),
            tags: BTreeSet::new(),
            mjcf: None,
        },
    );
    st.objects.insert(Id(3), body("In group", Some(Id(2)), 1.0));
    st.definitions.insert(
        Id(4),
        crate::model::Definition {
            name: "Def".into(),
            library: None,
        },
    );
    st.objects
        .insert(Id(5), body("In definition", Some(Id(4)), 2.0));
    st.objects.insert(
        Id(6),
        Object {
            name: "Instance".into(),
            kind: ObjectKind::Instance { definition: Id(4) },
            parent: Some(Id(2)),
            transform: DAffine3::from_translation(DVec3::new(0.0, 0.0, 7.0)),
            tags: BTreeSet::new(),
            mjcf: None,
        },
    );
    let mut placed: Vec<(String, DVec3)> = world_bodies(&st)
        .into_iter()
        .map(|(n, _, t)| (n, t.translation))
        .collect();
    placed.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        placed,
        [
            ("In definition".to_owned(), DVec3::new(2.0, 10.0, 7.0)),
            ("In group".to_owned(), DVec3::new(1.0, 10.0, 0.0)),
            ("Loose".to_owned(), DVec3::new(100.0, 0.0, 0.0)),
        ]
    );
    // Bounds of one object include its parents' transforms.
    assert_eq!(
        world_bounds(&st, Id(6)),
        Some((DVec3::new(2.0, 10.0, 7.0), DVec3::new(3.0, 11.0, 8.0)))
    );
    assert_eq!(
        world_bounds(&st, Id(2)),
        Some((DVec3::new(1.0, 10.0, 0.0), DVec3::new(3.0, 11.0, 8.0)))
    );
    assert_eq!(world_bounds(&st, Id(99)), None);
    // A definition with no bodies has no bounds.
    st.objects.remove(&Id(5));
    assert_eq!(world_bounds(&st, Id(6)), None);
}

#[test]
fn placement_maps_part_axes_to_the_plane_frame() {
    let frame = Frame::new(DVec3::ZERO, Pov::new(0.0, 100.0, 0.0)).unwrap();
    let at = DVec3::new(5.0, 6.0, 7.0);
    let t = placement(&frame, at);
    assert!((t.transform_point3(DVec3::ZERO) - at).length() < 1e-12);
    assert!((t.transform_vector3(DVec3::X) - frame.u).length() < 1e-12);
    assert!((t.transform_vector3(DVec3::Y) - frame.w).length() < 1e-12);
    assert!((t.transform_vector3(DVec3::Z) - frame.n).length() < 1e-12);
}

#[test]
fn inserting_twice_reuses_the_definition_and_undo_removes_everything() {
    let mut doc = Document::new();
    let chair = item("furniture/chair");
    let part = load(&chair).unwrap();
    let at = DAffine3::from_translation(DVec3::new(100.0, 0.0, 0.0));
    let (op, first) = doc.plan_library_insert(&chair, &part, "Krzesło", at);
    let Operation::InsertComponent {
        definition,
        instance,
        ref name,
        ref library,
        ref bodies,
        transform,
    } = op
    else {
        panic!("a first insert makes a definition");
    };
    assert_eq!(
        (instance, name.as_str(), library.as_str()),
        (first, "Krzesło", "furniture/chair")
    );
    assert_eq!(transform, at);
    assert_eq!(bodies.len(), part.bodies.len());
    assert_ne!(definition, instance);
    doc.apply(op.clone()).unwrap();
    let st = doc.state();
    assert_eq!(
        st.definitions[&definition].library.as_deref(),
        Some("furniture/chair")
    );
    assert_eq!(st.definitions[&definition].name, "Krzesło");
    assert_eq!(st.objects[&first].kind, ObjectKind::Instance { definition });
    assert_eq!(st.objects[&first].transform, at);
    assert_eq!(st.objects[&bodies[0].id].parent, Some(definition));
    let (lo, _) = world_bounds(st, first).unwrap();
    assert!((lo.z).abs() < 1e-9);

    let (again, second) = doc.plan_library_insert(&chair, &part, "Krzesło", DAffine3::IDENTITY);
    assert_eq!(
        again,
        Operation::PlaceInstance {
            id: second,
            definition,
            transform: DAffine3::IDENTITY,
        }
    );
    doc.apply(again).unwrap();
    assert_eq!(doc.state().definitions.len(), 1);

    // Another part makes its own definition.
    let mug = item("kitchen/mug");
    let (other, _) = doc.plan_library_insert(&mug, &load(&mug).unwrap(), "Mug", DAffine3::IDENTITY);
    assert!(matches!(other, Operation::InsertComponent { .. }));

    doc.undo().unwrap();
    doc.undo().unwrap();
    assert!(doc.state().objects.is_empty());
    assert!(doc.state().definitions.is_empty());
    // Once the definition is gone, the next insert makes a new one.
    let (fresh, _) = doc.plan_library_insert(&chair, &part, "Chair", DAffine3::IDENTITY);
    assert!(matches!(fresh, Operation::InsertComponent { .. }));
}

#[test]
fn bundled_bytes_name_category_and_stem() {
    assert!(bundled_bytes("kitchen/mug").is_some());
    assert!(bundled_bytes("kitchen/mu").is_none());
    assert!(bundled_bytes("food/mug").is_none());
    assert!(find(&bundled(), "kitchen/teapot").is_some());
    assert!(find(&bundled(), "teapot").is_none());
}

#[test]
fn names_sort_in_polish_alphabetical_order() {
    let mut names = [
        "Materac",
        "Łóżko",
        "lustro",
        "Żaglówka",
        "Źdźbło",
        "Zegar",
        "Ławka",
        "Łopata",
    ];
    names.sort_by_key(|n| sort_key(n));
    assert_eq!(
        names,
        [
            "lustro",
            "Ławka",
            "Łopata",
            "Łóżko",
            "Materac",
            "Zegar",
            "Źdźbło",
            "Żaglówka"
        ]
    );
    assert_eq!(sort_key("Ąćę"), "a~c~e~");
    assert_eq!(sort_key("ńóś"), "n~o~s~");
    assert_eq!(sort_key("Bed"), "bed");
    // "ź" right after "z", "ż" right after "ź".
    assert_eq!(sort_key("Źdźbło żaba"), "z~dz~bl~o z~~aba");
}

/// A body inside `levels` nested groups.
fn nested(levels: u64) -> DocumentState {
    let mut st = DocumentState::default();
    let mut parent = None;
    for i in 0..levels {
        st.objects.insert(
            Id(1000 + i),
            Object {
                name: format!("Group {i}"),
                kind: ObjectKind::Group,
                parent,
                transform: DAffine3::from_translation(DVec3::X),
                tags: BTreeSet::new(),
                mjcf: None,
            },
        );
        parent = Some(Id(1000 + i));
    }
    st.objects.insert(
        Id(1),
        Object {
            name: "Deep".into(),
            kind: ObjectKind::Body(Arc::new(PolyMesh::cuboid(DVec3::ZERO, DVec3::ONE))),
            parent,
            transform: DAffine3::IDENTITY,
            tags: BTreeSet::new(),
            mjcf: None,
        },
    );
    st
}

#[test]
fn bodies_are_placed_up_to_32_groups_deep() {
    let placed = world_bodies(&nested(32));
    assert_eq!(placed.len(), 1);
    // Each group moves it by 1 mm along X.
    assert_eq!(placed[0].2.translation, DVec3::new(32.0, 0.0, 0.0));
    assert!(world_bodies(&nested(33)).is_empty());
    assert!(world_bodies(&nested(40)).is_empty());
    // The bounds of the outermost group follow the same limit.
    assert!(world_bounds(&nested(32), Id(1000)).is_some());
    assert!(world_bounds(&nested(33), Id(1000)).is_none());
}
