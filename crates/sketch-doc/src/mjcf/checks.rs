// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checks of the MuJoCo physics tags and the MJCF export.

use std::sync::Arc;

use glam::{DAffine3, DMat3, DQuat, DVec3};

use super::*;
use crate::document::Document;
use crate::ops::{DocError, Operation};
use crate::polymesh::PolyMesh;

const ARM: Id = Id(300);
const DEF: Id = Id(301);
const LEFT: Id = Id(302);
const RIGHT: Id = Id(303);
const ROBOT: Id = Id(304);
const BASE: Id = Id(305);

fn cube(size: f64) -> Arc<PolyMesh> {
    Arc::new(PolyMesh::cuboid(DVec3::ZERO, DVec3::splat(size)))
}

/// A robot group holding a base and two instances of an arm component.
fn robot() -> Document {
    let mut doc = Document::new();
    for op in [
        Operation::AddBody {
            id: BASE,
            name: "Base".into(),
            mesh: cube(100.0),
            parent: None,
        },
        Operation::AddBody {
            id: ARM,
            name: "Arm".into(),
            mesh: cube(20.0),
            parent: None,
        },
        Operation::MakeComponent {
            definition: DEF,
            instance: LEFT,
            name: "Arm".into(),
            members: vec![ARM],
        },
        Operation::PlaceInstance {
            id: RIGHT,
            definition: DEF,
            transform: DAffine3::from_rotation_translation(
                DQuat::from_rotation_z(std::f64::consts::FRAC_PI_2),
                DVec3::new(200.0, 0.0, 100.0),
            ),
        },
        Operation::Group {
            id: ROBOT,
            name: "Robot".into(),
            members: vec![BASE, LEFT, RIGHT],
        },
    ] {
        doc.apply(op).unwrap();
    }
    doc
}

fn hinge() -> Joint {
    Joint {
        range: Some([-90.0, 90.0]),
        damping: 0.5,
        ..Joint::new("shoulder", JointKind::Hinge)
    }
}

fn set(doc: &mut Document, object: Id, mjcf: Mjcf) -> Result<(), DocError> {
    doc.apply(Operation::SetMjcf {
        object,
        mjcf: Some(mjcf),
    })
    .map(|_| ())
}

#[test]
fn tags_are_checked() {
    let body = ObjectKind::Body(cube(1.0));
    let ok = |m: Mjcf| m.validate(&body, true);
    assert_eq!(ok(Mjcf::default()), Ok(()));
    assert_eq!(
        ok(Mjcf {
            mass: Some(0.0),
            ..Mjcf::default()
        }),
        Err(MjcfError::NotPositive)
    );
    assert_eq!(
        ok(Mjcf {
            density: Some(f64::NAN),
            ..Mjcf::default()
        }),
        Err(MjcfError::NotPositive)
    );
    assert_eq!(
        ok(Mjcf {
            mass: Some(1.0),
            density: Some(1000.0),
            ..Mjcf::default()
        }),
        Err(MjcfError::MassAndDensity)
    );
    assert_eq!(
        ok(Mjcf {
            friction: Some([1.0, -0.1, 0.0]),
            ..Mjcf::default()
        }),
        Err(MjcfError::Negative)
    );
    for (c, r) in [(1, Ok(())), (2, Err(MjcfError::Condim)), (6, Ok(()))] {
        let m = Mjcf {
            condim: Some(c),
            ..Mjcf::default()
        };
        assert_eq!(ok(m), r);
    }
    assert_eq!(
        ok(Mjcf {
            rgba: Some([1.0, 0.5, 0.0, 1.1]),
            ..Mjcf::default()
        }),
        Err(MjcfError::Colour)
    );
    // Geometry properties belong to bodies.
    let colour = Mjcf {
        rgba: Some([1.0, 0.0, 0.0, 1.0]),
        ..Mjcf::default()
    };
    assert_eq!(
        colour.validate(&ObjectKind::Group, true),
        Err(MjcfError::GeometryOnBody)
    );
    let inertial = |mass: f64, d: DVec3| Mjcf {
        inertial: Some(Inertial {
            pos: DVec3::ZERO,
            mass,
            diag_inertia: d,
        }),
        ..Mjcf::default()
    };
    assert_eq!(
        inertial(1.0, DVec3::ONE).validate(&ObjectKind::Group, false),
        Ok(())
    );
    assert_eq!(
        ok(inertial(1.0, DVec3::new(1.0, 0.0, 1.0))),
        Err(MjcfError::NotPositive)
    );
}

#[test]
fn joints_and_sites_are_checked() {
    let body = ObjectKind::Body(cube(1.0));
    let with = |joints: Vec<Joint>| Mjcf {
        joints,
        ..Mjcf::default()
    };
    assert_eq!(with(vec![hinge()]).validate(&body, false), Ok(()));
    assert_eq!(
        with(vec![hinge(), hinge()]).validate(&body, false),
        Err(MjcfError::Name)
    );
    assert_eq!(
        with(vec![Joint::new(" ", JointKind::Slide)]).validate(&body, false),
        Err(MjcfError::Name)
    );
    let zero_axis = Joint {
        axis: DVec3::ZERO,
        ..hinge()
    };
    assert_eq!(
        with(vec![zero_axis]).validate(&body, false),
        Err(MjcfError::Axis)
    );
    let backwards = Joint {
        range: Some([10.0, 10.0]),
        ..hinge()
    };
    assert_eq!(
        with(vec![backwards]).validate(&body, false),
        Err(MjcfError::Range)
    );
    let negative = Joint {
        stiffness: -1.0,
        ..hinge()
    };
    assert_eq!(
        with(vec![negative]).validate(&body, false),
        Err(MjcfError::Negative)
    );
    // A free joint stands alone, at the top level.
    let free = Joint::new("free", JointKind::Free);
    assert_eq!(with(vec![free.clone()]).validate(&body, true), Ok(()));
    assert_eq!(
        with(vec![free.clone()]).validate(&body, false),
        Err(MjcfError::FreeJoint)
    );
    assert_eq!(
        with(vec![free, hinge()]).validate(&body, true),
        Err(MjcfError::FreeJoint)
    );
    let site = |name: &str, size: f64| Site {
        name: name.into(),
        pos: DVec3::ZERO,
        size,
    };
    let sites = |s: Vec<Site>| Mjcf {
        sites: s,
        ..Mjcf::default()
    };
    assert_eq!(sites(vec![site("tip", 2.0)]).validate(&body, false), Ok(()));
    assert_eq!(
        sites(vec![site("tip", 0.0)]).validate(&body, false),
        Err(MjcfError::NotPositive)
    );
    assert_eq!(
        sites(vec![site("tip", 1.0), site("tip", 1.0)]).validate(&body, false),
        Err(MjcfError::Name)
    );
    assert_eq!(JointKind::parse("ball"), Some(JointKind::Ball));
    assert_eq!(JointKind::parse("weld"), None);
    for k in JointKind::ALL {
        assert_eq!(JointKind::parse(k.name()), Some(k));
    }
}

#[test]
fn tags_are_set_undone_and_cleared() {
    let mut doc = robot();
    let before = doc.state_hash();
    let tags = Mjcf {
        mass: Some(2.5),
        ..Mjcf::default()
    };
    set(&mut doc, BASE, tags.clone()).unwrap();
    assert_eq!(doc.state().objects[&BASE].mjcf.as_deref(), Some(&tags));
    doc.undo().unwrap();
    assert_eq!(doc.state_hash(), before);
    doc.redo().unwrap();
    // Empty tags are no tags.
    set(&mut doc, BASE, Mjcf::default()).unwrap();
    assert!(doc.state().objects[&BASE].mjcf.is_none());
    // Errors leave the document unchanged.
    let hash = doc.state_hash();
    assert_eq!(
        set(&mut doc, ROBOT, tags),
        Err(DocError::Mjcf(MjcfError::GeometryOnBody))
    );
    assert_eq!(
        set(&mut doc, Id(999), Mjcf::default()),
        Err(DocError::NoSuchElement)
    );
    assert_eq!(doc.state_hash(), hash);
    assert_eq!(
        DocError::Mjcf(MjcfError::Condim).message_id(),
        "The contact dimension must be 1, 3, 4 or 6"
    );
}

#[test]
fn actuators_need_their_joints() {
    let mut doc = robot();
    let motor = |joint: &str| MjcfModel {
        actuators: vec![Actuator {
            name: "shoulder motor".into(),
            kind: ActuatorKind::Motor,
            object: ARM,
            joint: joint.into(),
            gear: 1.0,
            ctrlrange: None,
        }],
        ..MjcfModel::default()
    };
    let model = |m: MjcfModel| Operation::SetMjcfModel { model: Some(m) };
    assert_eq!(
        doc.apply(model(motor("shoulder"))).map(|_| ()),
        Err(DocError::Mjcf(MjcfError::MissingJoint))
    );
    set(
        &mut doc,
        ARM,
        Mjcf {
            joints: vec![hinge()],
            ..Mjcf::default()
        },
    )
    .unwrap();
    doc.apply(model(motor("shoulder"))).unwrap();
    // Removing the joint would leave the actuator without one.
    assert_eq!(
        set(&mut doc, ARM, Mjcf::default()),
        Err(DocError::Mjcf(MjcfError::MissingJoint))
    );
    let mut bad = motor("shoulder");
    bad.timestep = 0.0;
    assert_eq!(
        doc.apply(model(bad)).map(|_| ()),
        Err(DocError::Mjcf(MjcfError::NotPositive))
    );
    let mut bad = motor("shoulder");
    bad.actuators[0].kind = ActuatorKind::Position { kp: -1.0 };
    assert!(doc.apply(model(bad)).is_err());
    let mut bad = motor("shoulder");
    bad.actuators[0].gear = 0.0;
    assert!(doc.apply(model(bad)).is_err());
    let mut bad = motor("shoulder");
    bad.actuators[0].ctrlrange = Some([1.0, -1.0]);
    assert!(doc.apply(model(bad)).is_err());
    let mut bad = motor("shoulder");
    bad.meshdir = "../out".into();
    assert!(doc.apply(model(bad)).is_err());
    let mut bad = motor("shoulder");
    bad.actuators.push(bad.actuators[0].clone());
    assert_eq!(
        doc.apply(model(bad)).map(|_| ()),
        Err(DocError::Mjcf(MjcfError::Name))
    );
    doc.apply(Operation::SetMjcfModel { model: None }).unwrap();
    assert!(doc.state().mjcf.is_none());
}

#[test]
fn tags_survive_saving_and_are_left_out_while_unset() {
    let mut doc = robot();
    let plain = crate::file::to_bytes(&doc, None).unwrap();
    let text = String::from_utf8_lossy(&plain).to_string();
    assert!(!text.contains("mjcf"));
    set(
        &mut doc,
        ARM,
        Mjcf {
            density: Some(2700.0),
            friction: Some([0.8, 0.01, 0.001]),
            joints: vec![hinge()],
            sites: vec![Site {
                name: "tip".into(),
                pos: DVec3::new(10.0, 10.0, 20.0),
                size: 2.0,
            }],
            ..Mjcf::default()
        },
    )
    .unwrap();
    doc.apply(Operation::SetMjcfModel {
        model: Some(MjcfModel {
            timestep: 0.001,
            ..MjcfModel::default()
        }),
    })
    .unwrap();
    let bytes = crate::file::to_bytes(&doc, None).unwrap();
    let back = crate::file::from_bytes(&bytes).unwrap();
    assert_eq!(back.state_hash(), doc.state_hash());
    assert_eq!(back.state().mjcf.as_ref().unwrap().timestep, 0.001);
    // Defaults fill in what a file leaves out.
    let m: MjcfModel = ron::from_str("(timestep: 0.004)").unwrap();
    assert_eq!(m.gravity, DVec3::new(0.0, 0.0, -9.81));
    assert_eq!(m.meshdir, "meshes");
    let j: Joint = ron::from_str("(name: \"j\", kind: slide)").unwrap();
    assert_eq!(j, Joint::new("j", JointKind::Slide));
}

/// The attribute `name` of the first element named `who` that has it.
fn attr<'a>(xml: &'a str, who: &str, name: &str) -> Option<&'a str> {
    let line = xml
        .lines()
        .find(|l| l.contains(&format!(" name=\"{who}\"")) && l.contains(&format!(" {name}=\"")))?;
    let start = line.find(&format!(" {name}=\""))? + name.len() + 3;
    let len = line[start..].find('"')?;
    Some(&line[start..start + len])
}

#[test]
fn the_export_nests_bodies_in_metres() {
    let mut doc = robot();
    set(
        &mut doc,
        BASE,
        Mjcf {
            mass: Some(12.0),
            rgba: Some([0.2, 0.2, 0.2, 1.0]),
            contype: Some(1),
            conaffinity: Some(2),
            condim: Some(4),
            friction: Some([1.0, 0.005, 0.0001]),
            ..Mjcf::default()
        },
    )
    .unwrap();
    set(
        &mut doc,
        ARM,
        Mjcf {
            joints: vec![
                hinge(),
                Joint {
                    range: Some([0.0, 50.0]),
                    axis: DVec3::new(0.0, 0.0, 3.0),
                    pos: DVec3::new(0.0, 0.0, 10.0),
                    stiffness: 2.0,
                    ..Joint::new("lift", JointKind::Slide)
                },
            ],
            sites: vec![Site {
                name: "tip".into(),
                pos: DVec3::new(10.0, 10.0, 20.0),
                size: 2.0,
            }],
            ..Mjcf::default()
        },
    )
    .unwrap();
    doc.apply(Operation::SetMjcfModel {
        model: Some(MjcfModel {
            actuators: vec![Actuator {
                name: "shoulder".into(),
                kind: ActuatorKind::Position { kp: 50.0 },
                object: ARM,
                joint: "shoulder".into(),
                gear: 2.0,
                ctrlrange: Some([-1.5, 1.5]),
            }],
            ..MjcfModel::default()
        }),
    })
    .unwrap();
    let out = export(doc.state(), "robot").unwrap();
    let x = &out.xml;
    assert!(x.starts_with("<mujoco model=\"robot\">"));
    assert!(x.contains("<compiler angle=\"degree\" meshdir=\"meshes\" autolimits=\"true\"/>"));
    assert!(x.contains("<option gravity=\"0 0 -9.81\" timestep=\"0.002\"/>"));
    // The group holds the base and both arms; each arm holds its own copy of the definition.
    assert_eq!(attr(x, "Robot", "pos"), Some("0 0 0"));
    assert_eq!(attr(x, "Robot/Base", "pos"), Some("0 0 0"));
    assert_eq!(attr(x, "Robot/Arm", "pos"), Some("0 0 0"));
    assert_eq!(attr(x, "Robot/Arm 2", "pos"), Some("0.2 0 0.1"));
    let q = attr(x, "Robot/Arm 2", "quat").unwrap();
    let q: Vec<f64> = q.split(' ').map(|v| v.parse().unwrap()).collect();
    let r = std::f64::consts::FRAC_1_SQRT_2;
    assert!((q[0] - r).abs() < 1e-12 && (q[3] - r).abs() < 1e-12);
    assert!(attr(x, "Robot/Arm/Arm", "pos").is_some());
    assert!(attr(x, "Robot/Arm 2/Arm", "pos").is_some());
    // Geometry: one mesh per distinct mesh (in the order of the bodies), shared by both arms.
    assert_eq!(out.meshes.len(), 2);
    assert_eq!(out.meshes[0].0, "meshes/mesh1.stl");
    assert_eq!(attr(x, "Robot/Arm/Arm", "mesh"), Some("mesh1"));
    assert_eq!(attr(x, "Robot/Arm 2/Arm", "mesh"), Some("mesh1"));
    assert_eq!(attr(x, "Robot/Base", "mesh"), Some("mesh2"));
    assert_eq!(attr(x, "Robot/Base", "mass"), Some("12"));
    assert_eq!(attr(x, "Robot/Base", "rgba"), Some("0.2 0.2 0.2 1"));
    assert_eq!(attr(x, "Robot/Base", "contype"), Some("1"));
    assert_eq!(attr(x, "Robot/Base", "conaffinity"), Some("2"));
    assert_eq!(attr(x, "Robot/Base", "condim"), Some("4"));
    assert_eq!(attr(x, "Robot/Base", "friction"), Some("1 0.005 0.0001"));
    // Joints in metres (slides) and degrees (hinges), unit axes; sites in metres.
    assert_eq!(attr(x, "Robot/Arm/Arm/shoulder", "type"), Some("hinge"));
    assert_eq!(attr(x, "Robot/Arm/Arm/shoulder", "range"), Some("-90 90"));
    assert_eq!(attr(x, "Robot/Arm/Arm/shoulder", "damping"), Some("0.5"));
    assert_eq!(attr(x, "Robot/Arm/Arm/lift", "range"), Some("0 0.05"));
    assert_eq!(attr(x, "Robot/Arm/Arm/lift", "axis"), Some("0 0 1"));
    assert_eq!(attr(x, "Robot/Arm/Arm/lift", "pos"), Some("0 0 0.01"));
    assert_eq!(attr(x, "Robot/Arm/Arm/lift", "stiffness"), Some("2"));
    assert_eq!(attr(x, "Robot/Arm/Arm/tip", "size"), Some("0.002"));
    assert_eq!(
        attr(x, "Robot/Arm 2/Arm/tip", "pos"),
        Some("0.01 0.01 0.02")
    );
    // One actuator per placement of the joint.
    assert_eq!(attr(x, "shoulder", "joint"), Some("Robot/Arm/Arm/shoulder"));
    assert_eq!(
        attr(x, "shoulder 2", "joint"),
        Some("Robot/Arm 2/Arm/shoulder")
    );
    assert_eq!(attr(x, "shoulder", "kp"), Some("50"));
    assert_eq!(attr(x, "shoulder", "gear"), Some("2"));
    assert_eq!(attr(x, "shoulder", "ctrlrange"), Some("-1.5 1.5"));
    assert!(x.contains("<position name=\"shoulder\""));
    // STL: header, count and 50 bytes per triangle (a cube has 12).
    let stl = &out.meshes[1].1;
    assert_eq!(u32::from_le_bytes(stl[80..84].try_into().unwrap()), 12);
    assert_eq!(stl.len(), 84 + 12 * 50);
}

#[test]
fn bodies_bake_their_scale_and_groups_must_be_rigid() {
    let mut doc = Document::new();
    doc.apply(Operation::AddBody {
        id: Id(400),
        name: "Plate <1> & \"x\"".into(),
        mesh: cube(10.0),
        parent: None,
    })
    .unwrap();
    doc.apply(Operation::SetMjcf {
        object: Id(400),
        mjcf: Some(Mjcf {
            joints: vec![Joint::new("free", JointKind::Free)],
            ..Mjcf::default()
        }),
    })
    .unwrap();
    let mut st = doc.state().clone();
    st.objects.get_mut(&Id(400)).unwrap().transform =
        DAffine3::from_scale(DVec3::new(2.0, 1.0, 1.0)) * DAffine3::from_translation(DVec3::X);
    let out = export(&st, "plate").unwrap();
    // Names are escaped; the translation is the body's position, the scale is in the mesh.
    let name = "Plate &lt;1&gt; &amp; &quot;x&quot;";
    assert!(
        out.xml
            .contains(&format!("<body name=\"{name}\" pos=\"0.002 0 0\">"))
    );
    assert!(
        out.xml
            .contains(&format!("<freejoint name=\"{name}/free\"/>"))
    );
    let stl = &out.meshes[0].1;
    let max_x = stl[84..]
        .chunks(50)
        .flat_map(|t| {
            (0..3).map(move |k| f32::from_le_bytes(t[12 + 12 * k..16 + 12 * k].try_into().unwrap()))
        })
        .fold(f32::MIN, f32::max);
    assert!((max_x - 0.02).abs() < 1e-6);
    // A scaled group cannot be a body.
    let mut st = doc.state().clone();
    st.objects.insert(
        Id(401),
        crate::model::Object {
            name: "Group".into(),
            kind: ObjectKind::Group,
            parent: None,
            transform: DAffine3::from_scale(DVec3::splat(2.0)),
            tags: Default::default(),
            mjcf: None,
        },
    );
    st.objects.get_mut(&Id(400)).unwrap().parent = Some(Id(401));
    assert_eq!(export(&st, "plate"), Err(MjcfError::NotRigid));
    // A deleted joint leaves its actuator without one.
    let mut st = doc.state().clone();
    st.mjcf = Some(MjcfModel {
        actuators: vec![Actuator {
            name: "push".into(),
            kind: ActuatorKind::Velocity { kv: 1.0 },
            object: Id(400),
            joint: "free".into(),
            gear: 1.0,
            ctrlrange: None,
        }],
        ..MjcfModel::default()
    });
    assert!(
        export(&st, "plate")
            .unwrap()
            .xml
            .contains("<velocity name=\"push\"")
    );
    st.objects.get_mut(&Id(400)).unwrap().mjcf = None;
    assert_eq!(export(&st, "plate"), Err(MjcfError::MissingJoint));
}

#[test]
fn mirrored_meshes_keep_their_faces_outward() {
    let mesh = PolyMesh::cuboid(DVec3::ZERO, DVec3::ONE);
    let plain = export::stl_for_tests(&mesh, DMat3::IDENTITY);
    let mirrored = export::stl_for_tests(&mesh, DMat3::from_diagonal(DVec3::new(-1.0, 1.0, 1.0)));
    // Outward normals: the sum of normal · centre-offset is positive both ways.
    let outward = |stl: &[u8], centre: DVec3| {
        stl[84..]
            .chunks(50)
            .map(|t| {
                let f = |k: usize| {
                    let v = |i: usize| {
                        f64::from(f32::from_le_bytes(
                            t[k + 4 * i..k + 4 * i + 4].try_into().unwrap(),
                        ))
                    };
                    DVec3::new(v(0), v(1), v(2))
                };
                f(0).dot(f(12) - centre)
            })
            .sum::<f64>()
    };
    assert!(outward(&plain, DVec3::splat(0.0005)) > 0.0);
    assert!(outward(&mirrored, DVec3::new(-0.0005, 0.0005, 0.0005)) > 0.0);
}
