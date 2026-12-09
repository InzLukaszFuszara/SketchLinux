// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exact checks of `.skl` reading, migration and autosaves (ROADMAP §6.2: the nightly mutation
//! run must find these functions covered).

use std::ffi::OsString;
use std::io::Cursor;
use std::time::{Duration, SystemTime};

use glam::DVec3;

use super::*;
use crate::ops::Operation;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("skl-checks-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn with_box() -> Document {
    let mut doc = Document::new();
    let id = doc.fresh_id();
    doc.apply(Operation::AddBody {
        id,
        name: "Box".into(),
        mesh: Arc::new(PolyMesh::cuboid(DVec3::ZERO, DVec3::splat(10.0))),
        parent: None,
    })
    .unwrap();
    doc
}

#[test]
fn entries_are_limited_to_2_gib() {
    assert_eq!(MAX_ENTRY, 2_147_483_648);
}

#[test]
fn messages_of_file_errors() {
    assert_eq!(
        FileError::NotADocument.to_string(),
        "The file is not a SketchLinux document"
    );
    assert_eq!(
        FileError::Newer(3).message_id(),
        "The file was made with a newer version of SketchLinux. Update SketchLinux to open it."
    );
    assert_eq!(
        FileError::Damaged("bad mesh".into()).to_string(),
        "The file is damaged and cannot be opened (bad mesh)"
    );
    assert_eq!(
        FileError::Io("disk full".into()).to_string(),
        "The file cannot be read or written (disk full)"
    );
}

#[test]
fn an_entry_may_be_as_large_as_the_limit_but_no_larger() {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("a.bin", zip::write::SimpleFileOptions::default())
        .unwrap();
    zip.write_all(&[7u8; 100]).unwrap();
    let bytes = zip.finish().unwrap().into_inner();
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    assert_eq!(read_entry_up_to(&mut zip, "a.bin", 100).unwrap().len(), 100);
    assert_eq!(
        read_entry_up_to(&mut zip, "a.bin", 99),
        Err(FileError::Damaged("a.bin is too large".into()))
    );
    assert_eq!(
        read_entry(&mut zip, "b.bin"),
        Err(FileError::Damaged("missing b.bin".into()))
    );
}

#[test]
fn a_thumbnail_is_not_a_mesh() {
    let doc = with_box();
    let bytes = to_bytes(&doc, Some(b"\x89PNG not really")).unwrap();
    let back = from_bytes(&bytes).unwrap();
    assert_eq!(back.state_hash(), doc.state_hash());
    // A mesh entry that is not CBOR is damage.
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut source = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    for i in 0..source.len() {
        let mut f = source.by_index(i).unwrap();
        let name = f.name().unwrap().to_string();
        let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap();
        zip.start_file(&name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(&data).unwrap();
    }
    zip.start_file(
        "meshes/extra.cbor",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    zip.write_all(b"not cbor").unwrap();
    let broken = zip.finish().unwrap().into_inner();
    assert!(matches!(from_bytes(&broken), Err(FileError::Damaged(_))));
}

#[test]
fn only_cbor_entries_in_the_meshes_folder_are_meshes() {
    let doc = with_box();
    let bytes = to_bytes(&doc, None).unwrap();
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut source = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    for i in 0..source.len() {
        let mut f = source.by_index(i).unwrap();
        let name = f.name().unwrap().to_string();
        let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap();
        zip.start_file(&name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(&data).unwrap();
    }
    // Neither is a mesh, so neither is read as one.
    for name in ["meshes/notes.txt", "previews/box.cbor"] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"not cbor").unwrap();
    }
    let extra = zip.finish().unwrap().into_inner();
    assert_eq!(from_bytes(&extra).unwrap().state_hash(), doc.state_hash());
}

#[test]
fn files_open_and_migrate_from_disk() {
    let dir = scratch("open");
    let path = dir.join("box.skl");
    let doc = with_box();
    save(&doc, &path, Some(b"png")).unwrap();
    let back = open(&path).unwrap();
    assert_eq!(back.state_hash(), doc.state_hash());
    assert!(!back.is_dirty());
    assert!(matches!(
        open(&dir.join("missing.skl")),
        Err(FileError::Io(_))
    ));
    // A current file migrates as its own version and keeps its thumbnail.
    let out = dir.join("out.skl");
    assert_eq!(migrate(&path, &out), Ok(FORMAT_VERSION));
    let mut zip = zip::ZipArchive::new(Cursor::new(std::fs::read(&out).unwrap())).unwrap();
    assert_eq!(read_entry(&mut zip, "thumbnail.png").unwrap(), b"png");
    // A version 0 file migrates as version 0 and comes out as version 1.
    let v0 = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../features/reference/files/v0-table.skl"
    );
    assert_eq!(migrate(Path::new(v0), &out), Ok(0));
    assert_eq!(
        manifest(&std::fs::read(&out).unwrap())
            .unwrap()
            .format_version,
        FORMAT_VERSION
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_autosave_directory_follows_xdg() {
    let os = |s: &str| Some(OsString::from(s));
    assert_eq!(
        autosave_dir_in(os("/state"), os("/home/ann")),
        PathBuf::from("/state/sketchlinux/autosave")
    );
    assert_eq!(
        autosave_dir_in(os(""), os("/home/ann")),
        PathBuf::from("/home/ann/.local/state/sketchlinux/autosave")
    );
    assert_eq!(
        autosave_dir_in(None, os("/home/ann")),
        PathBuf::from("/home/ann/.local/state/sketchlinux/autosave")
    );
    assert_eq!(
        autosave_dir_in(None, None),
        std::env::temp_dir().join("sketchlinux").join("autosave")
    );
    assert!(autosave_dir().ends_with("sketchlinux/autosave"));
}

#[test]
fn autosaves_are_written_listed_and_removed() {
    let a = autosave_key();
    let b = autosave_key();
    assert_ne!(a, b);
    assert!(a.starts_with(&format!("{}-", std::process::id())));
    let path = autosave_path(&a);
    assert_eq!(path, autosave_dir().join(format!("{a}.skl")));
    assert_eq!(write_autosave(b"autosave", &a), Ok(true));
    assert_eq!(std::fs::read(&path).unwrap(), b"autosave");
    assert!(autosaves().iter().any(|s| s.path == path));
    remove_autosave(&a);
    assert!(!path.exists());
    assert!(autosaves().iter().all(|s| s.path != path));
    // A write of the removed key still on its way does not bring it back.
    assert_eq!(write_autosave(b"late", &a), Ok(false));
    assert!(!path.exists());
}

#[test]
fn discarded_autosaves_are_removed_and_failures_reported() {
    let dir = scratch("discard");
    let (a, b) = (dir.join("1-a-0.skl"), dir.join("2-b-0.skl"));
    std::fs::write(&a, b"x").unwrap();
    std::fs::write(&b, b"x").unwrap();
    // One already gone (another window discarded it) is no failure.
    std::fs::remove_file(&b).unwrap();
    assert!(remove_autosaves(&[a.clone(), b.clone()]).is_empty());
    assert!(!a.exists());
    // A directory in its place cannot be removed as a file: reported, not ignored.
    std::fs::create_dir(&a).unwrap();
    let failed = remove_autosaves(std::slice::from_ref(&a));
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0].0, a);
}

#[test]
fn only_autosaves_of_ended_processes_are_offered() {
    let dir = scratch("orphans");
    for name in ["10-a-0.skl", "20-b-0.skl", "30-c-0.skl", "notes-x.skl"] {
        std::fs::write(dir.join(name), b"x").unwrap();
    }
    assert_eq!(autosave_pid(&dir.join("10-a-0.skl")), Some(10));
    assert_eq!(autosave_pid(&dir.join("notes-x.skl")), None);
    // Process 10 is this one, 20 is another open window, 30 has ended.
    let mut names: Vec<String> = orphaned_in(&dir, 10, |pid| pid == 20)
        .iter()
        .map(|a| a.path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, ["30-c-0.skl", "notes-x.skl"]);
    // Keys retired in a directory are not written there again.
    remove_autosave_in(&dir, "30-c-0");
    assert!(!dir.join("30-c-0.skl").exists());
    assert_eq!(write_autosave_in(&dir, b"y", "30-c-0"), Ok(false));
    assert_eq!(write_autosave_in(&dir, b"y", "40-d-0"), Ok(true));
}

#[test]
fn autosaves_in_a_directory_newest_first() {
    let dir = scratch("autosaves");
    let now = SystemTime::now();
    for (name, age) in [("old.skl", 60), ("new.skl", 0), ("notes.txt", 0)] {
        let p = dir.join(name);
        std::fs::write(&p, b"x").unwrap();
        std::fs::File::options()
            .write(true)
            .open(&p)
            .unwrap()
            .set_modified(now - Duration::from_secs(age))
            .unwrap();
    }
    let found: Vec<_> = autosaves_in(&dir)
        .into_iter()
        .map(|a| a.path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(found, vec!["new.skl", "old.skl"]);
    assert!(autosaves_in(&dir.join("missing")).is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_scale_left_unset_by_the_migrations_damages_the_file() {
    let ok = DocumentFile {
        base: DocumentState::default(),
        timeline: Timeline::default(),
        parametric: false,
        issued_ids: 0,
    };
    assert_eq!(check_scales(&ok), Ok(()));
    let mut document = ok.clone();
    document.base.pov_scale = crate::model::unset_scale();
    assert!(matches!(
        check_scales(&document),
        Err(FileError::Damaged(_))
    ));
    let mut plane = ok;
    plane.base.planes.values_mut().next().unwrap().scale = 0.0;
    assert!(matches!(check_scales(&plane), Err(FileError::Damaged(_))));
}

#[test]
fn version_1_planes_keep_their_place_as_angles() {
    let v1 = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../features/reference/files/v1-roof.skl"
    );
    let doc = open(Path::new(v1)).unwrap();
    let roof = doc.active_plane();
    assert_eq!(roof.name, "Roof");
    assert!(roof.legacy_pov.is_none());
    // The vector 0; 0; 100 tilted the floor plan by 45° rising towards +X: −45° about Y.
    assert!(
        (roof.angles - glam::DVec3::new(0.0, -45.0, 0.0)).length() < 1e-9,
        "{:?}",
        roof.angles
    );
    let n = roof.frame().n;
    let s = std::f64::consts::FRAC_1_SQRT_2;
    assert!((n - glam::DVec3::new(-s, 0.0, s)).length() < 1e-9);
    assert_eq!(roof.pov(), sketch_core::Pov::new(0.0, 0.0, 100.0));
}

#[test]
fn version_3_section_planes_get_the_turn_of_their_vector_and_the_section_depth() {
    use crate::model::SectionPlane;
    let mut file = DocumentFile {
        base: DocumentState::default(),
        timeline: Timeline::default(),
        parametric: false,
        issued_ids: 0,
    };
    file.base.section.depth = 12.0;
    // As a version 3 file is read: no angles, size or depth yet.
    file.base.section_planes.insert(
        crate::Id(200),
        SectionPlane {
            name: "Cut".into(),
            origin: glam::DVec3::new(0.0, 0.0, 30.0),
            pov: sketch_core::Pov::new(0.0, 0.0, 100.0),
            scale: 100.0,
            angles: glam::DVec3::NAN,
            size: Some(glam::DVec2::new(5.0, 5.0)),
            depth: f64::NAN,
        },
    );
    v3_to_v4(&mut file).unwrap();
    let p = &file.base.section_planes[&crate::Id(200)];
    // The vector 0; 0; 100 tilts the floor plan by 45° rising towards +X: −45° about Y.
    assert!((p.angles - glam::DVec3::new(0.0, -45.0, 0.0)).length() < 1e-9);
    assert_eq!(p.size, None);
    assert_eq!(p.depth, 12.0);
    assert_eq!(p.origin, glam::DVec3::new(0.0, 0.0, 30.0));
}

#[test]
fn version_3_timelines_add_section_planes_with_the_turn_of_their_vector() {
    let v3 = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../features/reference/files/v3-cut.skl"
    );
    let doc = open(Path::new(v3)).unwrap();
    let cut = doc.state().section_planes.values().next().unwrap();
    assert_eq!(cut.name, "Lid cut");
    assert!((cut.angles - glam::DVec3::new(-45.0, 0.0, 0.0)).length() < 1e-9);
    assert_eq!((cut.size, cut.depth), (None, 50.0));
}

#[test]
fn version_5_transforms_cut_the_slice_again_when_the_file_is_opened() {
    let v5 = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../features/reference/files/v5-lift.skl"
    );
    let doc = open(Path::new(v5)).unwrap();
    let st = doc.state();
    let slice = st
        .objects
        .values()
        .find(|o| o.name == "Column slice")
        .expect("the slice");
    assert_eq!(
        slice.transform.translation,
        glam::DVec3::new(500.0, 0.0, 0.0)
    );
    // Saved again, the cut is kept and replays to the same state.
    let dir = scratch("v5-again");
    let path = dir.join("again.skl");
    save(&doc, &path, None).unwrap();
    let again = open(&path).unwrap();
    assert_eq!(
        crate::state_hash(again.state()),
        crate::state_hash(doc.state())
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn version_5_cut_out_replays_the_groups_and_slices() {
    let v5 = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../features/reference/files/v5-cut-out.skl"
    );
    let doc = open(Path::new(v5)).unwrap();
    let st = doc.state();
    for (name, faces) in [("Column slice", 6), ("Wall slice", 1)] {
        let (id, slice) = st
            .objects
            .iter()
            .find(|(_, o)| o.name == name)
            .expect("the slice");
        assert_eq!(st.mesh(*id).unwrap().faces.len(), faces, "{name}");
        let group = &st.objects[&slice.parent.expect("in a group")];
        assert_eq!(group.kind, crate::model::ObjectKind::Group);
    }
    let dir = scratch("v5-cut-out-again");
    let path = dir.join("again.skl");
    save(&doc, &path, None).unwrap();
    let again = open(&path).unwrap();
    assert_eq!(
        crate::state_hash(again.state()),
        crate::state_hash(doc.state())
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn soft_selection_features_are_dropped_when_a_file_is_read() {
    let v4 = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../features/reference/files/v4-soft.skl"
    );
    let doc = open(Path::new(v4)).unwrap();
    let names: Vec<String> = doc
        .timeline()
        .features
        .iter()
        .map(|f| f.op.name())
        .collect();
    assert_eq!(names, ["add_body", "set_plane_origin"]);
    assert_eq!(doc.timeline().marker, 2);
    assert_eq!(doc.active_plane().origin, DVec3::new(0.0, 0.0, 200.0));
    // Saved again, nothing of the soft selection is written.
    let dir = scratch("v4-soft");
    let path = dir.join("again.skl");
    save(&doc, &path, None).unwrap();
    let again = open(&path).unwrap();
    assert_eq!(again.timeline(), doc.timeline());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_marker_stays_after_the_same_features_when_soft_ones_are_dropped() {
    let mut doc = crate::Document::new();
    let feature = |id: u64, op: Operation| crate::document::Feature {
        id: crate::Id(id),
        op,
        suppressed: false,
        error: None,
    };
    let mut file = DocumentFile {
        base: doc.state().clone(),
        timeline: Timeline {
            features: vec![
                feature(1, Operation::ClearSoftSelection),
                feature(
                    2,
                    Operation::SetUnits {
                        unit: sketch_core::Unit::Centimetre,
                    },
                ),
                feature(3, Operation::ClearSoftSelection),
                feature(
                    4,
                    Operation::SetUnits {
                        unit: sketch_core::Unit::Metre,
                    },
                ),
            ],
            marker: 3,
        },
        parametric: false,
        issued_ids: 0,
    };
    drop_soft_selection(&mut file);
    let ids: Vec<u64> = file.timeline.features.iter().map(|f| f.id.0).collect();
    assert_eq!((ids, file.timeline.marker), (vec![2, 4], 1));
    doc = crate::Document::from_parts(file.base, file.timeline);
    assert_eq!(doc.state().unit, sketch_core::Unit::Centimetre);
}
