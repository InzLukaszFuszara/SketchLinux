// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Export to an MJCF model: one `<body>` per object (groups and component instances hold
//! their children, so every instance gets its own copy of the definition), a mesh `<geom>`
//! for every body with geometry, binary STL files for the meshes, and the tags' joints,
//! sites, inertials and actuators. Lengths are converted from millimetres to metres.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::sync::Arc;

use glam::{DAffine3, DMat3, DQuat, DVec3};

use super::{ActuatorKind, JointKind, Mjcf, MjcfError, MjcfModel};
use crate::model::{DocumentState, Id, ObjectKind};
use crate::polymesh::PolyMesh;

/// Millimetres to metres.
const M: f64 = 0.001;

/// An exported model: the MJCF text and the mesh files it refers to.
#[derive(Debug, Clone, PartialEq)]
pub struct MjcfExport {
    /// The `<mujoco>` document.
    pub xml: String,
    /// Mesh files as (path relative to the model, binary STL bytes).
    pub meshes: Vec<(String, Vec<u8>)>,
}

impl MjcfExport {
    /// Writes the model to `path` and the meshes next to it (in the model's `meshdir`);
    /// returns the paths of the mesh files.
    pub fn write(&self, path: &std::path::Path) -> std::io::Result<Vec<std::path::PathBuf>> {
        let dir = path.parent().unwrap_or(std::path::Path::new("."));
        let mut meshes = Vec::new();
        for (rel, bytes) in &self.meshes {
            let file = dir.join(rel);
            if let Some(parent) = file.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&file, bytes)?;
            meshes.push(file);
        }
        std::fs::write(path, &self.xml)?;
        Ok(meshes)
    }
}

/// The model name of an export to `path`: the file name without its extension.
pub fn model_name(path: &std::path::Path) -> String {
    path.file_stem()
        .map_or_else(|| "model".to_owned(), |s| s.to_string_lossy().into_owned())
}

/// Exports the document to an MJCF model named `model`.
pub fn export(st: &DocumentState, model: &str) -> Result<MjcfExport, MjcfError> {
    let settings = st.mjcf.clone().unwrap_or_default();
    settings.validate(st)?;
    let mut w = Writer {
        st,
        settings: &settings,
        names: BTreeSet::new(),
        assets: Vec::new(),
        asset_of: HashMap::new(),
        joints: BTreeMap::new(),
    };
    let mut bodies = String::new();
    for id in st.children(None) {
        w.object(id, "", 2, &mut bodies)?;
    }
    let mut x = String::new();
    let _ = writeln!(x, "<mujoco model=\"{}\">", esc(model));
    let _ = writeln!(
        x,
        "  <compiler angle=\"degree\" meshdir=\"{}\" autolimits=\"true\"/>",
        esc(&settings.meshdir)
    );
    let _ = writeln!(
        x,
        "  <option gravity=\"{}\" timestep=\"{}\"/>",
        v3(settings.gravity),
        num(settings.timestep)
    );
    if !w.assets.is_empty() {
        x.push_str("  <asset>\n");
        for (name, file, _) in &w.assets {
            let _ = writeln!(
                x,
                "    <mesh name=\"{}\" file=\"{}\"/>",
                esc(name),
                esc(file)
            );
        }
        x.push_str("  </asset>\n");
    }
    x.push_str("  <worldbody>\n");
    x.push_str(&bodies);
    x.push_str("  </worldbody>\n");
    let actuators = w.actuators()?;
    if !actuators.is_empty() {
        x.push_str("  <actuator>\n");
        x.push_str(&actuators);
        x.push_str("  </actuator>\n");
    }
    x.push_str("</mujoco>\n");
    let meshes = w
        .assets
        .into_iter()
        .map(|(_, file, bytes)| (format!("{}/{file}", settings.meshdir.trim()), bytes))
        .collect();
    Ok(MjcfExport { xml: x, meshes })
}

struct Writer<'a> {
    st: &'a DocumentState,
    settings: &'a MjcfModel,
    /// Names used so far, per kind of element (`body`, `joint`, `site`, …).
    names: BTreeSet<(&'static str, String)>,
    /// Mesh assets: name, file name, STL bytes.
    assets: Vec<(String, String, Vec<u8>)>,
    /// Asset of a mesh baked with a linear map (pointer, matrix bits).
    asset_of: HashMap<(usize, [u64; 9]), String>,
    /// Exported joint names of each (object, joint name).
    joints: BTreeMap<(Id, String), Vec<String>>,
}

impl Writer<'_> {
    /// A name not yet used for elements of `kind`, based on `base`.
    fn unique(&mut self, kind: &'static str, base: &str) -> String {
        let base = if base.trim().is_empty() {
            "object"
        } else {
            base.trim()
        };
        let mut name = base.to_owned();
        let mut n = 2;
        while self.names.contains(&(kind, name.clone())) {
            name = format!("{base} {n}");
            n += 1;
        }
        self.names.insert((kind, name.clone()));
        name
    }

    /// The asset of `mesh` with its vertices mapped by `linear` (millimetres, object frame).
    fn asset(&mut self, mesh: &Arc<PolyMesh>, linear: DMat3) -> String {
        let key = (
            Arc::as_ptr(mesh) as usize,
            linear.to_cols_array().map(f64::to_bits),
        );
        if let Some(name) = self.asset_of.get(&key) {
            return name.clone();
        }
        let name = format!("mesh{}", self.assets.len() + 1);
        let bytes = stl(mesh, linear);
        self.assets
            .push((name.clone(), format!("{name}.stl"), bytes));
        self.asset_of.insert(key, name.clone());
        name
    }

    /// Writes one object as a `<body>` with its children, at `indent` levels.
    fn object(
        &mut self,
        id: Id,
        prefix: &str,
        indent: usize,
        out: &mut String,
    ) -> Result<(), MjcfError> {
        let o = &self.st.objects[&id];
        let pad = "  ".repeat(indent);
        let body = self.unique("body", &format!("{prefix}{}", o.name));
        // A body's own scale or shear goes into its mesh and points; groups and instances
        // must be rigid, since their children's frames follow them.
        let (rotation, linear) = match &o.kind {
            ObjectKind::Body(_) => (DQuat::IDENTITY, o.transform.matrix3),
            _ => (
                rigid(&o.transform).ok_or(MjcfError::NotRigid)?,
                DMat3::IDENTITY,
            ),
        };
        let at = |p: DVec3| linear * p;
        let mut attrs = format!(
            "name=\"{}\" pos=\"{}\"",
            esc(&body),
            v3(o.transform.translation * M)
        );
        if rotation.angle_between(DQuat::IDENTITY) > 1e-12 {
            let q = rotation.normalize();
            let _ = write!(
                attrs,
                " quat=\"{} {} {} {}\"",
                num(q.w),
                num(q.x),
                num(q.y),
                num(q.z)
            );
        }
        let _ = writeln!(out, "{pad}<body {attrs}>");
        let empty = Mjcf::default();
        let tags = o.mjcf.as_deref().unwrap_or(&empty);
        if let Some(i) = tags.inertial {
            let _ = writeln!(
                out,
                "{pad}  <inertial pos=\"{}\" mass=\"{}\" diaginertia=\"{}\"/>",
                v3(at(i.pos) * M),
                num(i.mass),
                v3(i.diag_inertia)
            );
        }
        for j in &tags.joints {
            let name = self.unique("joint", &format!("{body}/{}", j.name));
            self.joints
                .entry((id, j.name.clone()))
                .or_default()
                .push(name.clone());
            if j.kind == JointKind::Free {
                let _ = writeln!(out, "{pad}  <freejoint name=\"{}\"/>", esc(&name));
                continue;
            }
            let mut a = format!(
                "name=\"{}\" type=\"{}\" pos=\"{}\"",
                esc(&name),
                j.kind.name(),
                v3(at(j.pos) * M)
            );
            if matches!(j.kind, JointKind::Hinge | JointKind::Slide) {
                let _ = write!(a, " axis=\"{}\"", v3(at(j.axis).normalize()));
            }
            if let Some([lo, hi]) = j.range {
                let k = if j.kind == JointKind::Slide { M } else { 1.0 };
                let _ = write!(a, " range=\"{} {}\"", num(lo * k), num(hi * k));
            }
            if j.damping != 0.0 {
                let _ = write!(a, " damping=\"{}\"", num(j.damping));
            }
            if j.stiffness != 0.0 {
                let _ = write!(a, " stiffness=\"{}\"", num(j.stiffness));
            }
            let _ = writeln!(out, "{pad}  <joint {a}/>");
        }
        if let ObjectKind::Body(mesh) = &o.kind {
            let asset = self.asset(mesh, linear);
            let mut a = format!(
                "name=\"{}\" type=\"mesh\" mesh=\"{asset}\"",
                esc(&self.unique("geom", &body))
            );
            if let Some(m) = tags.mass {
                let _ = write!(a, " mass=\"{}\"", num(m));
            }
            if let Some(d) = tags.density {
                let _ = write!(a, " density=\"{}\"", num(d));
            }
            if let Some(f) = tags.friction {
                let _ = write!(a, " friction=\"{} {} {}\"", num(f[0]), num(f[1]), num(f[2]));
            }
            if let Some(c) = tags.contype {
                let _ = write!(a, " contype=\"{c}\"");
            }
            if let Some(c) = tags.conaffinity {
                let _ = write!(a, " conaffinity=\"{c}\"");
            }
            if let Some(c) = tags.condim {
                let _ = write!(a, " condim=\"{c}\"");
            }
            if let Some(c) = tags.rgba {
                let _ = write!(
                    a,
                    " rgba=\"{} {} {} {}\"",
                    num(c[0]),
                    num(c[1]),
                    num(c[2]),
                    num(c[3])
                );
            }
            let _ = writeln!(out, "{pad}  <geom {a}/>");
        }
        for s in &tags.sites {
            let name = self.unique("site", &format!("{body}/{}", s.name));
            let _ = writeln!(
                out,
                "{pad}  <site name=\"{}\" pos=\"{}\" size=\"{}\"/>",
                esc(&name),
                v3(at(s.pos) * M),
                num(s.size * M)
            );
        }
        let children = match &o.kind {
            ObjectKind::Body(_) => Vec::new(),
            ObjectKind::Group => self.st.children(Some(id)),
            ObjectKind::Instance { definition } => self.st.children(Some(*definition)),
        };
        let inner = format!("{body}/");
        for c in children {
            self.object(c, &inner, indent + 1, out)?;
        }
        let _ = writeln!(out, "{pad}</body>");
        Ok(())
    }

    /// The `<actuator>` entries: one per placement of the actuated joint.
    fn actuators(&mut self) -> Result<String, MjcfError> {
        let mut out = String::new();
        for a in &self.settings.actuators {
            let placed = self
                .joints
                .get(&(a.object, a.joint.clone()))
                .cloned()
                .ok_or(MjcfError::MissingJoint)?;
            for joint in placed {
                let name = self.unique("actuator", &a.name);
                let (tag, gain) = match a.kind {
                    ActuatorKind::Motor => ("motor", String::new()),
                    ActuatorKind::Position { kp } => ("position", format!(" kp=\"{}\"", num(kp))),
                    ActuatorKind::Velocity { kv } => ("velocity", format!(" kv=\"{}\"", num(kv))),
                };
                let mut attrs = format!("name=\"{}\" joint=\"{}\"{gain}", esc(&name), esc(&joint));
                if a.gear != 1.0 {
                    let _ = write!(attrs, " gear=\"{}\"", num(a.gear));
                }
                if let Some([lo, hi]) = a.ctrlrange {
                    let _ = write!(attrs, " ctrlrange=\"{} {}\"", num(lo), num(hi));
                }
                let _ = writeln!(out, "    <{tag} {attrs}/>");
            }
        }
        Ok(out)
    }
}

/// The rotation of a transform without scale or shear (`None` otherwise or if mirrored).
fn rigid(t: &DAffine3) -> Option<DQuat> {
    let m = t.matrix3;
    let gram = m.transpose() * m;
    let ortho = gram.abs_diff_eq(DMat3::IDENTITY, 1e-9);
    (ortho && m.determinant() > 0.0).then(|| DQuat::from_mat3(&m))
}

/// A number as MJCF writes it (shortest exact form, no `-0`).
fn num(v: f64) -> String {
    let v = if v == 0.0 { 0.0 } else { v };
    format!("{v}")
}

fn v3(v: DVec3) -> String {
    format!("{} {} {}", num(v.x), num(v.y), num(v.z))
}

/// Escapes text for an XML attribute.
fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// A binary STL of `mesh` with its vertices mapped by `linear`, in metres.
fn stl(mesh: &PolyMesh, linear: DMat3) -> Vec<u8> {
    let (tris, _) = mesh.triangulate();
    let points: Vec<DVec3> = mesh.vertices.iter().map(|v| linear * v.pos * M).collect();
    // A mirroring map turns the faces inside out; swap their winding back.
    let flip = linear.determinant() < 0.0;
    let mut out = Vec::with_capacity(84 + tris.len() * 50);
    let mut header = [0u8; 80];
    let title = b"SketchLinux MJCF export";
    header[..title.len()].copy_from_slice(title);
    out.extend_from_slice(&header);
    out.extend_from_slice(&(tris.len() as u32).to_le_bytes());
    for t in tris {
        let [a, b, c] = t.map(|i| points[i as usize]);
        let (b, c) = if flip { (c, b) } else { (b, c) };
        let n = (b - a).cross(c - a).normalize_or_zero();
        for p in [n, a, b, c] {
            for k in [p.x, p.y, p.z] {
                out.extend_from_slice(&(k as f32).to_le_bytes());
            }
        }
        out.extend_from_slice(&0u16.to_le_bytes());
    }
    out
}

#[cfg(test)]
pub(super) fn stl_for_tests(mesh: &PolyMesh, linear: DMat3) -> Vec<u8> {
    stl(mesh, linear)
}
