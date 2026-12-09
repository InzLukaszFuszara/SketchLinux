// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The steps of the `@mujoco` scenarios: the document is exported to MJCF, the model is loaded
//! into MuJoCo (the official library unpacked by `scripts/fetch-mujoco.sh`) and simulated, and
//! the steps check what MuJoCo makes of the masses, joints and units.

use std::collections::BTreeMap;
use std::sync::Arc;

use cucumber::{World, given, then, when};
use glam::{DAffine3, DVec3};
use mujoco_rs::prelude::*;
use sketch_doc::mjcf::{Joint, JointKind, Mjcf};
use sketch_doc::{Document, Id, Operation, PolyMesh};

/// Numbers the export folders: scenarios run concurrently in one process.
static EXPORTS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// What a load or a simulation left behind (MuJoCo's model borrows into its data, so the
/// world keeps plain numbers).
#[derive(Debug, Default)]
struct Run {
    /// Body name → mass (kg).
    mass: BTreeMap<String, f64>,
    /// Body name → (position at the start, position at the end), in metres.
    moved: BTreeMap<String, (DVec3, DVec3)>,
    /// Joint name → first position coordinate at the end (radians for hinges).
    joints: BTreeMap<String, f64>,
    /// Degrees of freedom.
    dofs: usize,
}

#[derive(Debug, Default, World)]
struct PhysicsWorld {
    doc: Document,
    next: u64,
    /// The last body added.
    body: Option<Id>,
    run: Run,
}

impl PhysicsWorld {
    fn id(&mut self) -> Id {
        self.next += 1;
        Id(1000 + self.next)
    }

    fn add_box(&mut self, name: &str, min: DVec3, max: DVec3) -> Id {
        let id = self.id();
        self.doc
            .apply(Operation::AddBody {
                id,
                name: name.into(),
                mesh: Arc::new(PolyMesh::cuboid(min, max)),
                parent: None,
            })
            .unwrap();
        self.body = Some(id);
        id
    }

    fn tag(&mut self, object: Id, mjcf: Mjcf) {
        self.doc
            .apply(Operation::SetMjcf {
                object,
                mjcf: Some(mjcf),
            })
            .unwrap();
    }

    /// Exports the document into a fresh temporary folder and loads it into MuJoCo; with
    /// `seconds`, steps the simulation that long.
    fn load(&mut self, seconds: Option<f64>) {
        let export = sketch_doc::mjcf::export(self.doc.state(), "model").unwrap();
        let dir = std::env::temp_dir().join(format!(
            "sketchlinux-physics-{}-{}",
            std::process::id(),
            EXPORTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("model.xml");
        export.write(&path).unwrap();
        let model = MjModel::from_xml(&path).expect("MuJoCo loads the exported model");
        let mut data = model.make_data();
        data.forward();
        let nbody = model.ffi().nbody as usize;
        let name = |id: usize| model.id_to_name(MjtObjBase::mjOBJ_BODY, id);
        let mut run = Run {
            dofs: model.ffi().nv as usize,
            ..Run::default()
        };
        let start: Vec<DVec3> = data.xpos().iter().map(|p| DVec3::from_array(*p)).collect();
        if let Some(seconds) = seconds {
            let steps = (seconds / model.ffi().opt.timestep).round() as usize;
            for _ in 0..steps {
                data.step();
            }
        }
        // Body 0 is the world.
        for (id, &from) in start.iter().enumerate().take(nbody).skip(1) {
            let Some(body) = name(id) else { continue };
            run.mass.insert(body.to_owned(), model.body_mass()[id]);
            let end = DVec3::from_array(data.xpos()[id]);
            assert!(end.is_finite(), "the body {body} left the simulation");
            run.moved.insert(body.to_owned(), (from, end));
        }
        for id in 0..model.ffi().njnt as usize {
            let joint = model
                .id_to_name(MjtObjBase::mjOBJ_JOINT, id)
                .unwrap_or_default()
                .to_owned();
            let adr = model.jnt_qposadr()[id] as usize;
            run.joints.insert(joint, data.qpos()[adr]);
        }
        let _ = std::fs::remove_dir_all(&dir);
        self.run = run;
    }

    fn moved(&self, body: &str) -> (DVec3, DVec3) {
        *self
            .run
            .moved
            .get(body)
            .unwrap_or_else(|| panic!("no body {body:?} among {:?}", self.run.moved.keys()))
    }

    fn joint_degrees(&self, joint: &str) -> f64 {
        self.run
            .joints
            .get(joint)
            .unwrap_or_else(|| panic!("no joint {joint:?} among {:?}", self.run.joints.keys()))
            .to_degrees()
    }
}

#[given("a new empty document")]
fn new_document(w: &mut PhysicsWorld) {
    *w = PhysicsWorld::default();
}

#[given(
    regex = r"^a box (.+) of (\d+) × (\d+) × (\d+) mm, (\d+) mm above the floor plan, with a free joint$"
)]
fn free_box(w: &mut PhysicsWorld, name: String, x: f64, y: f64, z: f64, height: f64) {
    let name = name.trim_matches('"');
    let id = w.add_box(
        name,
        DVec3::new(0.0, 0.0, height),
        DVec3::new(x, y, height + z),
    );
    w.tag(
        id,
        Mjcf {
            joints: vec![Joint::new("float", JointKind::Free)],
            ..Mjcf::default()
        },
    );
}

#[given(regex = r"^a box (.+) of (\d+) × (\d+) × (\d+) mm with (.+)$")]
fn tagged_box(w: &mut PhysicsWorld, name: String, x: f64, y: f64, z: f64, tags: String) {
    let id = w.add_box(name.trim_matches('"'), DVec3::ZERO, DVec3::new(x, y, z));
    let number = |t: &str| -> f64 {
        t.split_whitespace()
            .find_map(|word| word.parse().ok())
            .unwrap()
    };
    let mjcf = match tags.as_str() {
        t if t.starts_with("a mass of") => Mjcf {
            mass: Some(number(t)),
            ..Mjcf::default()
        },
        t if t.starts_with("a density of") => Mjcf {
            density: Some(number(t)),
            ..Mjcf::default()
        },
        "no physics tags" => return,
        t => panic!("unknown tags {t:?}"),
    };
    w.tag(id, mjcf);
}

#[given(
    regex = r"^a leg (.+) of (\d+) × (\d+) × (\d+) mm hinged about Y at its end, from (-?\d+) to (-?\d+) degrees$"
)]
fn hinged_leg(w: &mut PhysicsWorld, name: String, x: f64, y: f64, z: f64, low: f64, high: f64) {
    // The leg lies along +X from its hinge at the object's origin; gravity turns it about Y.
    let id = w.add_box(
        name.trim_matches('"'),
        DVec3::new(0.0, -y / 2.0, -z / 2.0),
        DVec3::new(x, y / 2.0, z / 2.0),
    );
    w.tag(
        id,
        Mjcf {
            joints: vec![Joint {
                axis: DVec3::Y,
                range: Some([low, high]),
                ..Joint::new("knee", JointKind::Hinge)
            }],
            ..Mjcf::default()
        },
    );
}

#[given(
    regex = r"^the leg is made into a component (.+) with (\d+) more instances? (\d+) mm along Y$"
)]
fn leg_component(w: &mut PhysicsWorld, name: String, more: u32, spacing: f64) {
    let leg = w.body.expect("a leg");
    let definition = w.id();
    let instance = w.id();
    w.doc
        .apply(Operation::MakeComponent {
            definition,
            instance,
            name: name.trim_matches('"').into(),
            members: vec![leg],
        })
        .unwrap();
    for i in 1..=more {
        let id = w.id();
        w.doc
            .apply(Operation::PlaceInstance {
                id,
                definition,
                transform: DAffine3::from_translation(DVec3::new(0.0, spacing * f64::from(i), 0.0)),
            })
            .unwrap();
    }
}

#[when("I export the document and load it in MuJoCo")]
fn load(w: &mut PhysicsWorld) {
    w.load(None);
}

#[when(regex = r"^I export the document and simulate it in MuJoCo for ([\d.]+) s$")]
fn simulate(w: &mut PhysicsWorld, seconds: f64) {
    w.load(Some(seconds));
}

#[then(regex = r"^the body (.+) should have fallen (\d+) mm, within (\d+) mm$")]
fn fallen(w: &mut PhysicsWorld, body: String, mm: f64, tolerance: f64) {
    let (start, end) = w.moved(body.trim_matches('"'));
    let fallen = (start.z - end.z) * 1000.0;
    assert!(
        (fallen - mm).abs() <= tolerance,
        "fell {fallen} mm, expected {mm} ± {tolerance} mm"
    );
}

#[then(regex = r"^the body (.+) should not have moved sideways$")]
fn not_sideways(w: &mut PhysicsWorld, body: String) {
    let (start, end) = w.moved(body.trim_matches('"'));
    assert!(
        (end.truncate() - start.truncate()).length() < 1e-9,
        "{start} → {end}"
    );
}

#[then(regex = r"^the body (.+) should weigh ([\d.]+) kg$")]
fn weighs(w: &mut PhysicsWorld, body: String, kg: f64) {
    let body = body.trim_matches('"');
    let mass = w.run.mass[body];
    assert!(
        (mass - kg).abs() <= 1e-6 * kg.max(1.0),
        "{body} weighs {mass} kg"
    );
}

#[then(regex = r"^the joint (.+) should have turned between (-?\d+) and (-?\d+) degrees$")]
fn turned(w: &mut PhysicsWorld, joint: String, low: f64, high: f64) {
    let angle = w.joint_degrees(joint.trim_matches('"'));
    assert!(
        (low..=high).contains(&angle.abs()),
        "turned {angle}°, expected {low}° … {high}°"
    );
}

#[then(regex = r"^the MuJoCo model should have (\d+) degrees of freedom$")]
fn dofs(w: &mut PhysicsWorld, n: usize) {
    assert_eq!(w.run.dofs, n);
}

#[then(regex = r"^the joints (.+) and (.+) should have turned alike$")]
fn alike(w: &mut PhysicsWorld, a: String, b: String) {
    let (a, b) = (
        w.joint_degrees(a.trim_matches('"')),
        w.joint_degrees(b.trim_matches('"')),
    );
    assert!(a.abs() > 1.0, "the joints did not turn: {a}°");
    assert!((a - b).abs() < 1e-6, "{a}° and {b}°");
}

/// Runs every `@mujoco` scenario that is not pending.
pub fn main() {
    let features = concat!(env!("CARGO_MANIFEST_DIR"), "/../../features");
    futures::executor::block_on(
        PhysicsWorld::cucumber()
            .fail_on_skipped()
            .filter_run_and_exit(features, |feature, _, scenario| {
                let tagged = |tags: &[String]| tags.iter().any(|t| t == "mujoco");
                (tagged(&feature.tags) || tagged(&scenario.tags))
                    && !feature.tags.iter().any(|t| t == "pending")
            }),
    );
}
