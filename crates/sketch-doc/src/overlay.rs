// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the see-through pass draws on top of the outer surfaces (ROADMAP §3.15 *Rules*):
//! the selection inside the slab, elements selected at earlier slab positions ("selected
//! elsewhere"), the soft-selection weights, the preview of a move, and ghosts of earlier slab
//! positions from the selection history.

use std::collections::BTreeSet;

use glam::{DAffine3, DVec3};
use serde::Serialize;
use sketch_core::Slab;

use crate::model::{DocumentState, ElementRef};
use crate::selection::{PickMethod, Selection};

/// A point the pass draws, with the element it stands for.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Mark {
    /// The element.
    pub element: ElementRef,
    /// Where its marker goes (vertex, edge midpoint or face centre; world, mm).
    pub point: DVec3,
    /// Inside the current slab (always true without a slab).
    pub inside: bool,
}

/// A weighted point of the soft selection, with its place after the previewed move.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WeightedMark {
    /// The vertex.
    pub element: ElementRef,
    /// Its position (world, mm).
    pub point: DVec3,
    /// Its weight (`(0, 1]`).
    pub weight: f64,
    /// Inside the current slab.
    pub inside: bool,
    /// Its position after the previewed transform `T`: `x + w·(T(x) − x)` (equal to `point`
    /// without a preview).
    pub moved: DVec3,
}

/// Everything the see-through pass draws.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SeeThrough {
    /// Selected elements inside the slab (every selected element without a slab).
    pub selected: Vec<Mark>,
    /// Selected elements outside the current slab ("selected elsewhere").
    pub elsewhere: Vec<Mark>,
    /// Points a tool works on, with their weights: the soft selection's weighted points, or
    /// the selected vertices (and the vertices of selected bodies) at weight 1 while a transform
    /// is previewed without one.
    pub affected: Vec<WeightedMark>,
    /// Slabs of earlier slab picks in the history that differ from the current slab.
    pub ghosts: Vec<Slab>,
}

/// Where an element's marker goes: a vertex, the midpoint of an edge, the centre of a face
/// (world coordinates); `None` for objects and other kinds.
pub fn element_point(st: &DocumentState, e: &ElementRef) -> Option<DVec3> {
    match e {
        ElementRef::Vertex { .. } | ElementRef::Edge { .. } | ElementRef::Face { .. } => {
            st.centre_of(std::slice::from_ref(e))
        }
        _ => None,
    }
}

/// Whether two slabs cover the same space: the same POV, plane offset and range.
fn same_slab(a: &Slab, b: &Slab) -> bool {
    a.frame.pov == b.frame.pov
        && (a.frame.n.dot(a.frame.origin) - b.frame.n.dot(b.frame.origin)).abs() < 1e-9
        && a.range() == b.range()
}

/// The slab the see-through pass measures against: the section slab while a section is shown
/// or while the selection history holds slab picks; `None` otherwise.
pub fn slab_in_use(st: &DocumentState, selection: &Selection) -> Option<Slab> {
    let shown = st.section.mode != "off";
    let picked = selection
        .history()
        .iter()
        .any(|s| matches!(s.method, PickMethod::Slab { .. }));
    if shown || picked {
        st.section_slab()
    } else {
        None
    }
}

/// The see-through items for a selection, the current slab (`None` when the section is off)
/// and a previewed transform (world), e.g. a move by `Δ`.
pub fn see_through(
    st: &DocumentState,
    selection: &Selection,
    slab: Option<&Slab>,
    preview: Option<DAffine3>,
) -> SeeThrough {
    let inside = |p: DVec3| slab.is_none_or(|s| s.contains(p));
    let mut out = SeeThrough::default();
    for e in selection.items() {
        let Some(point) = element_point(st, e) else {
            continue;
        };
        let mark = Mark {
            element: *e,
            point,
            inside: inside(point),
        };
        if mark.inside {
            out.selected.push(mark);
        } else {
            out.elsewhere.push(mark);
        }
    }
    let t = preview.unwrap_or(DAffine3::IDENTITY);
    if st.soft.is_some() {
        let items: Vec<ElementRef> = selection.items().iter().copied().collect();
        let bodies = (!items.is_empty()).then(|| st.bodies_of(&items));
        out.affected = st
            .soft_points(bodies.as_ref())
            .into_iter()
            .filter(|(_, _, w)| *w > 0.0)
            .map(|(element, point, weight)| WeightedMark {
                element,
                point,
                weight,
                inside: inside(point),
                moved: point + (t.transform_point3(point) - point) * weight,
            })
            .collect();
    } else if preview.is_some() {
        let mut seen = BTreeSet::new();
        for e in selection.items() {
            let verts: Vec<ElementRef> = match *e {
                ElementRef::Vertex { .. } => vec![*e],
                ElementRef::Edge { body, a, b } => vec![
                    ElementRef::Vertex { body, v: a },
                    ElementRef::Vertex { body, v: b },
                ],
                ElementRef::Face { body, f } => st
                    .mesh(body)
                    .and_then(|m| m.face(f))
                    .map(|f| {
                        f.verts
                            .iter()
                            .map(|v| ElementRef::Vertex { body, v: *v })
                            .collect()
                    })
                    .unwrap_or_default(),
                // A whole body shows its vertices.
                ElementRef::Object(id) => st
                    .mesh(id)
                    .map(|m| {
                        m.vertices
                            .iter()
                            .map(|v| ElementRef::Vertex { body: id, v: v.id })
                            .collect()
                    })
                    .unwrap_or_default(),
                _ => Vec::new(),
            };
            for v in verts {
                if !seen.insert(v) {
                    continue;
                }
                if let Some(point) = element_point(st, &v) {
                    out.affected.push(WeightedMark {
                        element: v,
                        point,
                        weight: 1.0,
                        inside: inside(point),
                        moved: t.transform_point3(point),
                    });
                }
            }
        }
    }
    // Ghosts of earlier slab positions, unless the slab is isolated: then nothing outside it
    // is drawn, and their outlines would hang in the empty view.
    let isolated = slab.is_some() && st.section.isolate;
    for step in selection.history().iter().filter(|_| !isolated) {
        let PickMethod::Slab { slab: pick, .. } = &step.method else {
            continue;
        };
        let Some(ghost) = pick.slab() else {
            continue;
        };
        let current = slab.is_some_and(|s| same_slab(s, &ghost));
        if !current && !out.ghosts.iter().any(|g| same_slab(g, &ghost)) {
            out.ghosts.push(ghost);
        }
    }
    out
}

#[cfg(test)]
mod checks;
