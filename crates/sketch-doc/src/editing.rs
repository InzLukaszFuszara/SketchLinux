// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Editing groups and components in place (ROADMAP §7 M3.12).
//!
//! An *editing path* lists the open groups and component instances, outermost first: the
//! first is at the top level, and each next one is a child of the previous one (of its
//! definition, for an instance). Inside the innermost open object, faces, edges and vertices
//! can be picked and edited; everything else is dimmed and cannot be picked. Editing through
//! an instance edits its definition, so every instance changes with it.

use crate::model::{DocumentState, ElementRef, Id, ObjectKind};
use crate::ops::DocError;

/// Whether a group or instance can be opened.
fn openable(st: &DocumentState, id: Id) -> bool {
    st.container_of(id).is_some()
}

/// Whether `path` is a valid editing path in `st`.
pub fn is_valid(st: &DocumentState, path: &[Id]) -> bool {
    let mut parent = None;
    for id in path {
        let Some(o) = st.objects.get(id) else {
            return false;
        };
        if o.parent != parent || !openable(st, *id) {
            return false;
        }
        parent = st.container_of(*id);
    }
    true
}

/// The longest valid start of `path` (after an edit or undo removed an open object).
pub fn valid_prefix(st: &DocumentState, path: &[Id]) -> Vec<Id> {
    (0..=path.len())
        .rev()
        .find(|n| is_valid(st, &path[..*n]))
        .map_or_else(Vec::new, |n| path[..n].to_vec())
}

/// Where the children of the innermost open object are stored (`None`: the top level).
pub fn container(st: &DocumentState, path: &[Id]) -> Option<Id> {
    path.last().and_then(|id| st.container_of(*id))
}

/// The editing path after opening `id`: a group or instance inside the current context, or
/// a group reached through groups only from the top level (opening it from the outliner).
/// Objects in between are opened as well.
pub fn open(st: &DocumentState, path: &[Id], id: Id) -> Result<Vec<Id>, DocError> {
    if !st.objects.contains_key(&id) {
        return Err(DocError::NoSuchElement);
    }
    if !openable(st, id) {
        return Err(DocError::WrongKind);
    }
    // Walk up from `id` until the top level or the container of an open object.
    let mut chain = vec![id];
    let mut cur = st.objects[&id].parent;
    loop {
        let base = match cur {
            None => Some(0),
            Some(p) => (0..path.len())
                .rev()
                .find(|k| st.container_of(path[*k]) == Some(p))
                .map(|k| k + 1),
        };
        if let Some(n) = base {
            let mut out = path[..n].to_vec();
            out.extend(chain.into_iter().rev());
            return Ok(out);
        }
        let p = cur.expect("the top level is handled above");
        // A definition that no open instance places cannot be reached.
        let o = st.objects.get(&p).ok_or(DocError::NotInContext)?;
        if chain.contains(&p) {
            return Err(DocError::Cycle);
        }
        chain.push(p);
        cur = o.parent;
    }
}

/// Whether an object lies inside the innermost open object (anything does at the top level,
/// except the contents of definitions, which are reached through an open instance).
pub fn object_in_context(st: &DocumentState, path: &[Id], id: Id) -> bool {
    let target = container(st, path);
    let mut cur = st.objects.get(&id).map(|o| o.parent);
    let mut steps = 0;
    while let Some(parent) = cur {
        if parent == target {
            return true;
        }
        let Some(p) = parent else {
            return false;
        };
        cur = st.objects.get(&p).map(|o| o.parent);
        steps += 1;
        if steps > st.objects.len() {
            return false;
        }
    }
    false
}

/// Whether an element can be picked in the context: objects and mesh elements inside the
/// innermost open object; planes, tags, sets and features always.
pub fn in_context(st: &DocumentState, path: &[Id], e: &ElementRef) -> bool {
    match *e {
        ElementRef::Object(id) => object_in_context(st, path, id),
        ElementRef::Vertex { body, .. }
        | ElementRef::Edge { body, .. }
        | ElementRef::Face { body, .. } => object_in_context(st, path, body),
        _ => true,
    }
}

/// Every element of the context the given kinds allow: the objects inside the innermost
/// open object and the faces, edges and vertices of the bodies among them.
pub fn elements_in_context(
    st: &DocumentState,
    path: &[Id],
    allows: impl Fn(crate::model::Kind) -> bool,
) -> Vec<ElementRef> {
    use crate::model::Kind;
    let mut out = Vec::new();
    for (id, o) in &st.objects {
        if !object_in_context(st, path, *id) {
            continue;
        }
        let e = ElementRef::Object(*id);
        // Only the direct children stand for themselves; deeper objects are reached by
        // opening the group or instance that holds them.
        if o.parent == container(st, path) && st.kind_of(&e).is_some_and(&allows) {
            out.push(e);
        }
        if let ObjectKind::Body(m) = &o.kind {
            if allows(Kind::Face) {
                out.extend(
                    m.faces
                        .iter()
                        .map(|f| ElementRef::Face { body: *id, f: f.id }),
                );
            }
            if allows(Kind::Edge) {
                out.extend(m.edges().into_iter().map(|(a, b)| ElementRef::Edge {
                    body: *id,
                    a,
                    b,
                }));
            }
            if allows(Kind::Vertex) {
                out.extend(
                    m.vertices
                        .iter()
                        .map(|v| ElementRef::Vertex { body: *id, v: v.id }),
                );
            }
        }
    }
    out
}

/// Names along an editing path, for the breadcrumbs (*Table › Leg*).
pub fn names(st: &DocumentState, path: &[Id]) -> Vec<String> {
    path.iter()
        .filter_map(|id| st.objects.get(id).map(|o| o.name.clone()))
        .collect()
}

#[cfg(test)]
mod checks;
