// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The drawable scene of a document: one triangle mesh in world coordinates, with maps from
//! its buffer positions (what the GPU ID buffer returns) back to stable element ids, and from
//! ids to buffer positions (for highlighting). Instances repeat their definition's meshes.

use std::collections::BTreeMap;

use glam::DAffine3;
use sketch_core::TriMesh;

use crate::model::{DocumentState, ElementRef, Id, Kind, ObjectKind};

/// Kind of a picked buffer element (mirrors the renderer's element kinds).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickedKind {
    /// A triangle.
    Face,
    /// A position.
    Vertex,
    /// A drawn edge.
    Edge,
}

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
    /// Whether each triangle lies inside the innermost open group or instance (ROADMAP §7
    /// M3.12); triangles outside are dimmed and cannot be picked. All are inside when nothing
    /// is open.
    pub triangle_inside: Vec<bool>,
    /// Whether each position lies inside the open context.
    pub vertex_inside: Vec<bool>,
}

impl Scene {
    /// Builds the scene of visible objects. `editing` is the editing path (open groups and
    /// instances, outermost first; empty: the document root). Inside the innermost open
    /// object, elements report its direct children as their objects; only the placement that
    /// is open counts as inside, not other instances of the same definition.
    pub fn build(st: &DocumentState, editing: &[Id]) -> Self {
        let mut scene = Scene::default();
        for id in st.children(None) {
            scene.add(st, id, DAffine3::IDENTITY, None, Some(0), editing);
        }
        scene
    }

    /// `on_path`: how many entries of `editing` the objects above have matched (`None`: off
    /// the path, outside the open context).
    fn add(
        &mut self,
        st: &DocumentState,
        id: Id,
        parent_world: DAffine3,
        top: Option<Id>,
        on_path: Option<usize>,
        editing: &[Id],
    ) {
        let Some(obj) = st.objects.get(&id) else {
            return;
        };
        if !st.is_visible(id) {
            return;
        }
        let world = parent_world * obj.transform;
        let inside = on_path == Some(editing.len());
        // The reported object: the ancestor that is a direct child of the open context.
        let top = match top {
            Some(t) => Some(t),
            None if inside => Some(id),
            None => None,
        };
        // Matching for the children of this object.
        let below = match on_path {
            Some(k) if k == editing.len() => Some(k),
            Some(k) if editing[k] == id => Some(k + 1),
            _ => None,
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
                    self.vertex_inside.push(inside);
                }
                let (tris, faces) = mesh.triangulate();
                // A mirrored placement turns the faces inside out: keep them facing outwards.
                let mirrored = world.matrix3.determinant().is_sign_negative();
                for (t, f) in tris.into_iter().zip(faces) {
                    let t = if mirrored { [t[0], t[2], t[1]] } else { t };
                    self.mesh.triangles.push(t.map(|i| base + i));
                    self.triangle_faces.push(ElementRef::Face { body: id, f });
                    self.triangle_objects.push(owner);
                    self.triangle_inside.push(inside);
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
                    self.add(st, child, world, top, below, editing);
                }
            }
            ObjectKind::Instance { definition } => {
                for child in st.children(Some(*definition)) {
                    self.add(st, child, world, top, below, editing);
                }
            }
        }
    }

    /// The stable element of a picked buffer element and its object in the open context.
    pub fn element_at(&self, kind: PickedKind, index: usize) -> Option<(ElementRef, Id)> {
        Some(match kind {
            PickedKind::Face => (
                *self.triangle_faces.get(index)?,
                *self.triangle_objects.get(index)?,
            ),
            PickedKind::Vertex => (*self.vertices.get(index)?, *self.vertex_objects.get(index)?),
            PickedKind::Edge => {
                let first = self.mesh.edges.get(index)?[0] as usize;
                (*self.edges.get(index)?, *self.vertex_objects.get(first)?)
            }
        })
    }

    /// What a click on a picked buffer element selects (ROADMAP §3.4, §7 M3.12): nothing
    /// outside the open context; the element itself when the filter allows its kind and it
    /// is not inside a closed component instance; otherwise the object that stands for it, if
    /// the filter allows that.
    pub fn click_target(
        &self,
        st: &DocumentState,
        filter: &crate::selection::Filter,
        kind: PickedKind,
        index: usize,
    ) -> Option<ElementRef> {
        if !self.is_inside(kind, index) {
            return None;
        }
        let (element, object) = self.element_at(kind, index)?;
        let element_kind = st.kind_of(&element)?;
        let object_kind = st.kind_of(&ElementRef::Object(object))?;
        // Elements inside a closed instance are edited by opening it.
        let inside_instance = element.body() != Some(object) && object_kind == Kind::Instance;
        if filter.allows(element_kind) && !inside_instance {
            Some(element)
        } else {
            filter
                .allows(object_kind)
                .then_some(ElementRef::Object(object))
        }
    }

    /// Triangles outside the open context (drawn dimmed).
    pub fn dimmed(&self) -> Vec<u32> {
        (0..self.triangle_inside.len() as u32)
            .filter(|&i| !self.triangle_inside[i as usize])
            .collect()
    }

    /// Whether a picked buffer element lies inside the open context (faces by triangle,
    /// vertices by position, edges by their first position).
    pub fn is_inside(&self, kind: PickedKind, index: usize) -> bool {
        match kind {
            PickedKind::Face => self.triangle_inside.get(index).copied().unwrap_or(false),
            PickedKind::Vertex => self.vertex_inside.get(index).copied().unwrap_or(false),
            PickedKind::Edge => self
                .mesh
                .edges
                .get(index)
                .and_then(|e| self.vertex_inside.get(e[0] as usize))
                .copied()
                .unwrap_or(false),
        }
    }

    /// Buffer positions of the triangles of selected faces or objects, of selected vertices
    /// and of selected edges (for highlighting).
    pub fn highlight(
        &self,
        selected: &std::collections::BTreeSet<ElementRef>,
    ) -> (Vec<u32>, Vec<u32>, Vec<u32>) {
        // Only the open placement shows the selection, not other instances of a definition.
        let tri = (0..self.triangle_faces.len() as u32)
            .filter(|&i| {
                self.triangle_inside[i as usize]
                    && (selected.contains(&self.triangle_faces[i as usize])
                        || selected
                            .contains(&ElementRef::Object(self.triangle_objects[i as usize])))
            })
            .collect();
        let ver = (0..self.vertices.len() as u32)
            .filter(|&i| {
                self.vertex_inside[i as usize] && selected.contains(&self.vertices[i as usize])
            })
            .collect();
        let edg = (0..self.edges.len() as u32)
            .filter(|&i| {
                self.is_inside(PickedKind::Edge, i as usize)
                    && selected.contains(&self.edges[i as usize])
            })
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
        let scene = Scene::build(&st, &[]);
        assert_eq!(scene.mesh.triangles.len(), 24);
        assert_eq!(scene.triangle_objects[0], Id(202));
        assert_eq!(scene.triangle_objects[12], Id(203));
        assert_eq!(scene.triangle_faces[0], scene.triangle_faces[12]);
    }
}

#[cfg(test)]
mod checks;
