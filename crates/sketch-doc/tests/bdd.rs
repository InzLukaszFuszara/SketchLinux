// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fast Rust runner for `@core` scenarios of `features/` (ROADMAP §6.1): the same Gherkin
//! files as the Ruby suite, executed directly against the crates for quick feedback.
#![allow(missing_docs)]

use cucumber::{World, given, then, when};
use glam::DVec3;
use sketch_core::units::{format_length, parse_length, parse_length_or_percent};
use sketch_core::{METRE_PRESETS, Pov, PovEntry, Unit};
use sketch_doc::{DocError, Document, ElementRef, FLOOR_PLAN, Id, Operation};

const TOL: f64 = 1e-4;

#[derive(Debug, Default, World)]
struct CoreWorld {
    doc: Document,
    initial_hash: String,
    error: Option<DocError>,
    message: Option<String>,
    mm: Option<f64>,
    text: String,
    parsed: Option<Pov>,
}

fn close(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() <= TOL)
}

fn axis(s: &str) -> [f64; 3] {
    let v = match &s[1..] {
        "X" => [1.0, 0.0, 0.0],
        "Y" => [0.0, 1.0, 0.0],
        _ => [0.0, 0.0, 1.0],
    };
    if s.starts_with('-') { v.map(|c| -c) } else { v }
}

#[given("a new empty document")]
fn new_document(w: &mut CoreWorld) {
    w.doc = Document::new();
    w.initial_hash = w.doc.state_hash();
}

#[when(regex = r"^I set the sketch plane vector to (\S+) % X, (\S+) % Y, (\S+) % Z$")]
fn set_vector(w: &mut CoreWorld, x: f64, y: f64, z: f64) {
    w.error = w
        .doc
        .apply(Operation::SetPlanePov {
            plane: FLOOR_PLAN,
            pov: Pov::new(x, y, z),
        })
        .err();
}

#[then(regex = r"^the active sketch plane vector should be (\S+) % X, (\S+) % Y, (\S+) % Z$")]
fn vector_is(w: &mut CoreWorld, x: f64, y: f64, z: f64) {
    let p = w.doc.active_plane().pov();
    assert!(close([p.x, p.y, p.z], [x, y, z]));
}

#[then(regex = r"^the sketch plane normal should be approximately \((\S+), (\S+), (\S+)\)$")]
fn normal_is(w: &mut CoreWorld, x: f64, y: f64, z: f64) {
    let n = w.doc.active_plane().frame().n;
    assert!(close(n.to_array(), [x, y, z]), "normal {n:?}");
}

#[then("the plane axes u and w should be the world X and Y axes")]
fn axes_are_world(w: &mut CoreWorld) {
    let f = w.doc.active_plane().frame();
    assert!(close(f.u.to_array(), [1.0, 0.0, 0.0]) && close(f.w.to_array(), [0.0, 1.0, 0.0]));
}

#[then(regex = r"^the plane axis w should point up along ([+-][XYZ])$")]
fn w_points(w: &mut CoreWorld, a: String) {
    assert!(close(w.doc.active_plane().frame().w.to_array(), axis(&a)));
}

#[then(regex = r"^the vector readout should show a tilt of (\S+)° rising towards ([+-][XYZ])$")]
fn tilt_is(w: &mut CoreWorld, angle: f64, a: String) {
    let tilt = w.doc.active_plane().pov().tilt().unwrap();
    assert!((tilt.angle_deg - angle).abs() <= TOL);
    let r = tilt.rising_towards.expect("tilted plane");
    let e = axis(&a);
    assert!(close([r.x, r.y, 0.0], [e[0], e[1], 0.0]));
}

#[when(regex = r"^I place the plane origin at (\S+) % X, (\S+) % Y, (\S+) % Z$")]
#[given(regex = r"^the plane origin is at (\S+) % X, (\S+) % Y, (\S+) % Z$")]
fn place_origin(w: &mut CoreWorld, x: f64, y: f64, z: f64) {
    let plane = w.doc.state().active_plane;
    let origin = DVec3::new(x, y, z) * (w.doc.active_plane().scale / 100.0);
    w.error = w
        .doc
        .apply(Operation::SetPlaneOrigin { plane, origin })
        .err();
}

#[when(regex = r"^I turn the plane by (\S+)° X, (\S+)° Y, (\S+)° Z$")]
fn turn_plane(w: &mut CoreWorld, x: f64, y: f64, z: f64) {
    let plane = w.doc.state().active_plane;
    w.error = w
        .doc
        .apply(Operation::SetPlaneAngles {
            plane,
            angles: DVec3::new(x, y, z),
        })
        .err();
}

#[when(regex = r#"^I type the angles "(.+)"$"#)]
fn type_angles(w: &mut CoreWorld, text: String) {
    match sketch_core::parse_angles(&text) {
        Some(angles) => turn_plane(w, angles.x, angles.y, angles.z),
        None => w.message = Some(sketch_core::PovParseError::Angles.to_string()),
    }
}

#[then(regex = r"^the active plane should be turned by (\S+)° X, (\S+)° Y, (\S+)° Z$")]
fn turned_by(w: &mut CoreWorld, x: f64, y: f64, z: f64) {
    let a = w.doc.active_plane().angles;
    assert!(close(a.to_array(), [x, y, z]), "angles {a:?}");
}

#[then(regex = r"^the plane axis u should be approximately \((\S+), (\S+), (\S+)\)$")]
fn u_is(w: &mut CoreWorld, x: f64, y: f64, z: f64) {
    let u = w.doc.active_plane().frame().u;
    assert!(close(u.to_array(), [x, y, z]), "u {u:?}");
}

#[then("the sketch plane should be unchanged")]
fn unchanged(w: &mut CoreWorld) {
    assert_eq!(w.doc.state_hash(), w.initial_hash);
}

#[when(regex = r#"^I type "(.+)" as the plane vector$"#)]
fn type_vector(w: &mut CoreWorld, text: String) {
    match PovEntry::parse(&text, w.doc.state().unit) {
        Ok(entry) => {
            let plane = w.doc.state().active_plane;
            if let Some(pov) = entry.pov {
                w.error = w.doc.apply(Operation::SetPlanePov { plane, pov }).err();
            }
            if let (None, Some(scale)) = (&w.error, entry.scale) {
                w.error = w.doc.apply(Operation::SetPlaneScale { plane, scale }).err();
            }
        }
        Err(e) => w.message = Some(e.to_string()),
    }
}

fn set_scale(w: &mut CoreWorld, text: &str) {
    let plane = w.doc.state().active_plane;
    let entry = if text.contains('%') {
        PovEntry::parse(text, w.doc.state().unit).expect("a scale")
    } else {
        PovEntry {
            pov: None,
            scale: Some(parse_length(text, w.doc.state().unit).expect("a length")),
            origin: None,
            angles: None,
        }
    };
    w.doc
        .apply(Operation::SetPlaneScale {
            plane,
            scale: entry.scale.expect("a scale"),
        })
        .expect("scale set");
}

#[given(regex = r"^the sketch plane vector is (\S+) % X, (\S+) % Y, (\S+) % Z$")]
fn vector_given(w: &mut CoreWorld, x: f64, y: f64, z: f64) {
    set_vector(w, x, y, z);
    assert!(w.error.is_none());
}

#[when(regex = r#"^I set the scale of 100 % to "(.+)"$"#)]
#[given(regex = r#"^the scale of 100 % of the active plane is "(.+)"$"#)]
fn scale_to(w: &mut CoreWorld, text: String) {
    set_scale(w, &text);
}

#[when(regex = r#"^I set the default scale of 100 % to "(.+)"$"#)]
fn default_scale_to(w: &mut CoreWorld, text: String) {
    let scale = parse_length(&text, w.doc.state().unit).expect("a length");
    w.doc
        .apply(Operation::SetDefaultScale { scale })
        .expect("scale set");
}

#[when(regex = r#"^I choose the metre preset "(.+)"$"#)]
fn preset(w: &mut CoreWorld, label: String) {
    let mm = parse_length(&label, Unit::Metre).expect("a preset");
    assert!(METRE_PRESETS.contains(&mm), "{label} is not a preset");
    set_scale(w, &label);
}

#[then(regex = r"^the scale of 100 % of the active plane should be (\S+) mm$")]
fn scale_is(w: &mut CoreWorld, mm: f64) {
    assert!((w.doc.active_plane().scale - mm).abs() < 1e-9);
}

#[when(regex = r#"^I set the size of the active plane to "(.+)"$"#)]
#[given(regex = r#"^the size of the active plane is "(.+)"$"#)]
fn size_to(w: &mut CoreWorld, text: String) {
    let plane = w.doc.active_plane().clone();
    match sketch_doc::Plane::parse_size(&text, w.doc.state().unit, plane.scale) {
        Ok(size) => {
            let id = w.doc.state().active_plane;
            w.error = w
                .doc
                .apply(Operation::SetPlaneSize { plane: id, size })
                .err();
        }
        Err(_) => w.error = Some(DocError::PlaneSize),
    }
}

#[then(regex = r"^the active plane should be (\S+) mm wide and (\S+) mm high$")]
fn size_is(w: &mut CoreWorld, width: f64, height: f64) {
    let size = w.doc.active_plane().size.expect("a size");
    assert!((size.x - width).abs() < 1e-9 && (size.y - height).abs() < 1e-9);
}

#[then("the active plane should be sized to the model")]
fn sized_to_model(w: &mut CoreWorld) {
    assert_eq!(w.doc.active_plane().size, None);
}

#[then(regex = r"^the default scale of 100 % should be (\S+) mm$")]
fn default_scale_is(w: &mut CoreWorld, mm: f64) {
    assert!((w.doc.state().pov_scale - mm).abs() < 1e-9);
}

#[then(regex = r"^the POV vector should have length (\S+) mm$")]
fn vector_length(w: &mut CoreWorld, length: f64) {
    assert!((w.doc.active_plane().vector().length() - length).abs() <= TOL);
}

#[then(regex = r"^the POV vector should be \((\S+), (\S+), (\S+)\) with length (\S+) mm$")]
fn vector_is_with_length(w: &mut CoreWorld, x: f64, y: f64, z: f64, length: f64) {
    assert!(close(w.doc.active_plane().vector().to_array(), [x, y, z]));
    vector_length(w, length);
}

#[when(regex = r#"^I enter the length "(.+)" in a length field$"#)]
fn length_field(w: &mut CoreWorld, text: String) {
    let scale = w.doc.active_plane().scale;
    match parse_length_or_percent(&text, w.doc.state().unit, scale) {
        Ok(mm) => w.mm = Some(mm),
        Err(e) => w.message = Some(e.to_string()),
    }
}

#[then("the metre presets should be labelled in the UI language")]
fn preset_labels(_w: &mut CoreWorld) {
    let labels: Vec<String> = METRE_PRESETS
        .iter()
        .map(|&mm| format_length(mm, Unit::Metre, 1, false))
        .collect();
    assert_eq!(labels, ["0.1 m", "1 m", "10 m", "100 m"]);
}

#[when(regex = r#"^I enter the length "(.+)" with the default unit "(.+)"$"#)]
fn enter_length(w: &mut CoreWorld, text: String, unit: String) {
    match parse_length(&text, Unit::from_symbol(&unit).expect("unit")) {
        Ok(mm) => w.mm = Some(mm),
        Err(e) => w.message = Some(e.to_string()),
    }
}

#[then(regex = r"^the length should be (\S+) mm$")]
fn length_is(w: &mut CoreWorld, mm: f64) {
    assert!((w.mm.expect("parsed") - mm).abs() < 1e-9);
}

#[when(regex = r#"^I format (\S+) mm in "(.+)" for the "(.+)" language$"#)]
fn format(w: &mut CoreWorld, mm: f64, unit: String, language: String) {
    w.text = format_length(
        mm,
        Unit::from_symbol(&unit).expect("unit"),
        2,
        language == "pl",
    );
}

#[then(regex = r#"^the text should be "(.+)"$"#)]
fn text_is(w: &mut CoreWorld, text: String) {
    assert_eq!(w.text, text);
}

#[then(regex = r#"^I should see the message "(.+)"$"#)]
fn message(w: &mut CoreWorld, text: String) {
    if let Some(m) = &w.message {
        assert_eq!(m, &text);
        return;
    }
    assert_eq!(
        w.error.as_ref().map(DocError::message_id),
        Some(text.as_str())
    );
}

#[when(regex = r#"^I set the document units to "(.+)"$"#)]
fn set_units(w: &mut CoreWorld, unit: String) {
    let unit = Unit::from_symbol(&unit).expect("unit");
    w.doc
        .apply(Operation::SetUnits { unit })
        .expect("units change");
}

#[then(regex = r#"^the document units should be "(.+)"$"#)]
fn units_are(w: &mut CoreWorld, unit: String) {
    assert_eq!(w.doc.state().unit.symbol(), unit);
}

#[then(regex = r#"^the length "(.+)" typed without a unit should be (\S+) mm$"#)]
fn bare_length(w: &mut CoreWorld, text: String, mm: f64) {
    let got = parse_length(&text, w.doc.state().unit).expect("a length");
    assert!((got - mm).abs() < 1e-9);
}

fn plane_named(w: &CoreWorld, name: &str) -> Id {
    w.doc
        .state()
        .planes
        .iter()
        .find(|(_, p)| p.name == name)
        .map(|(id, _)| *id)
        .unwrap_or_else(|| panic!("no plane {name:?}"))
}

fn add_plane(w: &mut CoreWorld, name: String, pov: Pov, origin: DVec3) {
    let id = w.doc.fresh_id();
    let scale = w.doc.state().pov_scale;
    w.doc
        .apply(Operation::AddPlane {
            id,
            name,
            origin,
            pov,
            scale,
            angles: None,
        })
        .expect("plane added");
}

#[when(
    regex = r#"^I add a plane "(.+)" with vector (\S+) % X, (\S+) % Y, (\S+) % Z at \((\S+), (\S+), (\S+)\)$"#
)]
#[allow(clippy::too_many_arguments)]
fn add_plane_at(
    w: &mut CoreWorld,
    name: String,
    x: f64,
    y: f64,
    z: f64,
    ox: f64,
    oy: f64,
    oz: f64,
) {
    add_plane(w, name, Pov::new(x, y, z), DVec3::new(ox, oy, oz));
}

#[given(regex = r#"^a plane "(.+)" with vector (\S+) % X, (\S+) % Y, (\S+) % Z$"#)]
fn a_plane(w: &mut CoreWorld, name: String, x: f64, y: f64, z: f64) {
    add_plane(w, name, Pov::new(x, y, z), DVec3::ZERO);
}

#[when(regex = r#"^I make the plane "(.+)" active$"#)]
#[given(regex = r#"^the plane "(.+)" is active$"#)]
fn activate(w: &mut CoreWorld, name: String) {
    let plane = plane_named(w, &name);
    w.doc
        .apply(Operation::SetActivePlane { plane })
        .expect("activated");
}

#[when(regex = r#"^I delete the plane "(.+)"$"#)]
fn delete_plane(w: &mut CoreWorld, name: String) {
    let plane = plane_named(w, &name);
    w.error = w
        .doc
        .apply(Operation::Delete {
            elements: vec![ElementRef::Plane(plane)],
        })
        .err();
}

#[when(regex = r#"^I rename the plane "(.+)" to "(.+)"$"#)]
fn rename_plane(w: &mut CoreWorld, name: String, new_name: String) {
    let plane = plane_named(w, &name);
    w.doc
        .apply(Operation::Rename {
            element: ElementRef::Plane(plane),
            name: new_name,
        })
        .expect("renamed");
}

#[when(regex = r#"^I drag the origin of the plane "(.+)" up to (\S+) mm in (\d+) steps$"#)]
fn drag_origin(w: &mut CoreWorld, name: String, height: f64, steps: u32) {
    let plane = plane_named(w, &name);
    for i in 1..=steps {
        let origin = DVec3::new(0.0, 0.0, height * f64::from(i) / f64::from(steps));
        w.doc
            .apply_merging(
                Operation::SetPlaneOrigin { plane, origin },
                1000 + u64::from(i) * 16,
            )
            .expect("moved");
    }
    w.doc.end_merge();
}

#[then(
    regex = r#"^the active sketch plane should be "(.+)" with its origin at \((\S+), (\S+), (\S+)\)$"#
)]
fn active_is(w: &mut CoreWorld, name: String, x: f64, y: f64, z: f64) {
    let plane = w.doc.active_plane();
    assert_eq!(plane.name, name);
    assert!(close(plane.origin.to_array(), [x, y, z]));
}

#[then(regex = r"^the document should have (\d+) sketch planes?$")]
fn plane_count(w: &mut CoreWorld, n: usize) {
    assert_eq!(w.doc.state().planes.len(), n);
    assert!(w.doc.state().planes.contains_key(&FLOOR_PLAN));
}

#[then(regex = r#"^the document should have a plane "(.+)"$"#)]
fn has_plane(w: &mut CoreWorld, name: String) {
    plane_named(w, &name);
}

#[then(regex = r#"^the undo history should list "(.+)"$"#)]
fn undo_history(w: &mut CoreWorld, labels: String) {
    assert_eq!(w.doc.undo_labels().join(", "), labels);
}

#[when(regex = r#"^I parse "(.+)" as a vector$"#)]
fn parse_vector(w: &mut CoreWorld, text: String) {
    w.parsed = Some(Pov::parse(&text).expect("a vector"));
}

#[then(regex = r"^the parsed vector should be (\S+) % X, (\S+) % Y, (\S+) % Z$")]
fn parsed_is(w: &mut CoreWorld, x: f64, y: f64, z: f64) {
    let p = w.parsed.expect("parsed");
    assert!(close([p.x, p.y, p.z], [x, y, z]));
}

#[then(regex = r"^the parsed vector should tilt the plane by (\S+)° rising towards ([+-][XYZ])$")]
fn parsed_tilt(w: &mut CoreWorld, angle: f64, a: String) {
    let tilt = w.parsed.expect("parsed").tilt().unwrap();
    assert!((tilt.angle_deg - angle).abs() <= TOL);
    let r = tilt.rising_towards.expect("tilted plane");
    let e = axis(&a);
    assert!(close([r.x, r.y, 0.0], [e[0], e[1], 0.0]));
}

fn main() {
    let features = concat!(env!("CARGO_MANIFEST_DIR"), "/../../features");
    futures::executor::block_on(CoreWorld::cucumber().fail_on_skipped().filter_run_and_exit(
        features,
        |feature, _, scenario| {
            let tagged = |tags: &[String]| tags.iter().any(|t| t == "core");
            (tagged(&feature.tags) || tagged(&scenario.tags))
                && !feature.tags.iter().any(|t| t == "pending")
        },
    ));
}
