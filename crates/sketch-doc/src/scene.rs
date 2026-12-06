// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The drawable scene of a document: one triangle mesh in world coordinates, with maps from
//! its buffer positions (what the GPU ID buffer returns) back to stable element ids, and from
//! ids to buffer positions (for highlighting). Instances repeat their definition's meshes.

use std::collections::BTreeMap;

use glam::DAffine3;
use sketch_core::TriMesh;

use crate::model::{DocumentState, ElementRef, Id, ObjectKind};

/// A document flattened for drawing and picking.
#[derive(Debug, Clone, Default)]
pub struct Scene {
    /// The mesh in world coordinates.
    pub mesh: TriMesh,
    /// Face of each triangle.
    pub triangle_faces: Vec<ElementRef>,
    /// Vertex of each mesh position.
    pub vertices: Vec<ElementRef>,
    /// Edge of each drawn edge.
    pub edges: Vec<ElementRef>,
    /// Top-level object (in the open context) of each triangle.
    pub triangle_objects: Vec<Id>,
    /// Top-level object of each position.
    pub vertex_objects: Vec<Id>,
}

impl Scene {
    /// Builds the scene of visible objects. `context` is the open group or component
    /// (`None`: the document root); objects are reported as its direct children.
    pub fn build(st: &DocumentState, context: Option<Id>) -> Self {
        let mut scene = Scene::default();
        for id in st.children(None) {
            scene.add(st, id, DAffine3::IDENTITY, None, context);
        }
        scene
    }

    fn add(
        &mut self,
        st: &DocumentState,
        id: Id,
        parent_world: DAffine3,
        top: Option<Id>,
        context: Option<Id>,
    ) {
        let Some(obj) = st.objects.get(&id) else {
            return;
        };
        if !st.is_visible(id) {
            return;
        }
        let world = parent_world * obj.transform;
        // The reported object: the ancestor that is a direct child of the open context.
        let top = match top {
            Some(t) => Some(t),
            None if obj.parent == context => Some(id),
            None => None,
        };
        match &obj.kind {
            ObjectKind::Body(mesh) => {
                let owner = top.unwrap_or(id);
                let base = self.mesh.positions.len() as u32;
                let mut index = BTreeMap::new();
                for (i, v) in mesh.vertices.iter().enumerate() {
                    index.insert(v.id, base + i as u32);
                    self.mesh.positions.push(world.transform_point3(v.pos));
                    self.vertices.push(ElementRef::Vertex { body: id, v: v.id });
                    self.vertex_objects.push(owner);
                }
                let (tris, faces) = mesh.triangulate();
                // A mirrored placement turns the faces inside out: keep them facing outwards.
                let mirrored = world.matrix3.determinant().is_sign_negative();
                for (t, f) in tris.into_iter().zip(faces) {
                    let t = if mirrored { [t[0], t[2], t[1]] } else { t };
                    self.mesh.triangles.push(t.map(|i| base + i));
                    self.triangle_faces.push(ElementRef::Face { body: id, f });
                    self.triangle_objects.push(owner);
                }
                for (a, b) in mesh.edges() {
                    if let (Some(&ia), Some(&ib)) = (index.get(&a), index.get(&b)) {
                        self.mesh.edges.push([ia, ib]);
                        self.edges.push(ElementRef::edge(id, a, b));
                    }
                }
            }
            ObjectKind::Group => {
                for child in st.children(Some(id)) {
                    self.add(st, child, world, top, context);
                }
            }
            ObjectKind::Instance { definition } => {
                // Inside an instance every element reports the instance as its object.
                let top = top.or(Some(id));
                for child in st.children(Some(*definition)) {
                    self.add(st, child, world, top, context);
                }
            }
        }
    }

    /// Buffer positions of the triangles of selected faces or objects, of selected vertices
    /// and of selected edges (for highlighting).
    pub fn highlight(
        &self,
        selected: &std::collections::BTreeSet<ElementRef>,
    ) -> (Vec<u32>, Vec<u32>, Vec<u32>) {
        let tri = (0..self.triangle_faces.len() as u32)
            .filter(|&i| {
                selected.contains(&self.triangle_faces[i as usize])
                    || selected.contains(&ElementRef::Object(self.triangle_objects[i as usize]))
            })
            .collect();
        let ver = (0..self.vertices.len() as u32)
            .filter(|&i| selected.contains(&self.vertices[i as usize]))
            .collect();
        let edg = (0..self.edges.len() as u32)
            .filter(|&i| selected.contains(&self.edges[i as usize]))
            .collect();
        (tri, ver, edg)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use glam::DVec3;

    use super::*;
    use crate::ops::Operation;
    use crate::polymesh::PolyMesh;

    #[test]
    fn instances_repeat_their_definition() {
        let mut st = DocumentState::default();
        Operation::AddBody {
            id: Id(200),
            name: "Leg".into(),
            mesh: Arc::new(PolyMesh::cuboid(DVec3::ZERO, DVec3::ONE)),
            parent: None,
        }
        .apply(&mut st)
        .unwrap();
        Operation::MakeComponent {
            definition: Id(201),
            instance: Id(202),
            name: "Leg".into(),
            members: vec![Id(200)],
        }
        .apply(&mut st)
        .unwrap();
        Operation::PlaceInstance {
            id: Id(203),
            definition: Id(201),
            transform: DAffine3::from_translation(DVec3::X * 5.0),
        }
        .apply(&mut st)
        .unwrap();
        let scene = Scene::build(&st, None);
        assert_eq!(scene.mesh.triangles.len(), 24);
        assert_eq!(scene.triangle_objects[0], Id(202));
        assert_eq!(scene.triangle_objects[12], Id(203));
        assert_eq!(scene.triangle_faces[0], scene.triangle_faces[12]);
    }
}

#[cfg(test)]
mod checks;
