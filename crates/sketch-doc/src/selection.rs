// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The universal selection model (ROADMAP §3.4): one selection for the whole program, picks
//! combined by operators, a filter, a recomputable history with its own undo, and the rules
//! that carry a selection through edits.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::model::{DocumentState, ElementRef, Id, Kind};
use crate::ops::Lineage;
use crate::pick;
use crate::query;

/// How a pick `P` combines with the selection `S` — `[MATH-4.4]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Operator {
    /// `P`
    #[default]
    Replace,
    /// `S ∪ P` (Shift)
    Add,
    /// `S ∖ P` (Ctrl+Shift)
    Subtract,
    /// `S △ P` (Ctrl)
    Toggle,
    /// `S ∩ P` (Alt)
    Intersect,
}

impl Operator {
    /// All operators.
    pub const ALL: [Operator; 5] = [
        Operator::Replace,
        Operator::Add,
        Operator::Subtract,
        Operator::Toggle,
        Operator::Intersect,
    ];

    /// Script name.
    pub fn name(self) -> &'static str {
        match self {
            Operator::Replace => "replace",
            Operator::Add => "add",
            Operator::Subtract => "subtract",
            Operator::Toggle => "toggle",
            Operator::Intersect => "intersect",
        }
    }

    /// Parses a script name.
    pub fn parse(s: &str) -> Option<Operator> {
        Operator::ALL.into_iter().find(|o| o.name() == s)
    }

    /// Combines the selection `s` with the pick `p` — `[MATH-4.4]`.
    pub fn combine<T: Ord + Clone>(self, s: &BTreeSet<T>, p: &BTreeSet<T>) -> BTreeSet<T> {
        match self {
            Operator::Replace => p.clone(),
            Operator::Add => s.union(p).cloned().collect(),
            Operator::Subtract => s.difference(p).cloned().collect(),
            Operator::Toggle => s.symmetric_difference(p).cloned().collect(),
            Operator::Intersect => s.intersection(p).cloned().collect(),
        }
    }
}

/// Which kinds can be picked; empty means every kind.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Filter(pub BTreeSet<Kind>);

impl Filter {
    /// Whether a kind passes.
    pub fn allows(&self, kind: Kind) -> bool {
        self.0.is_empty() || self.0.contains(&kind)
    }

    /// A filter of the given kinds.
    pub fn of(kinds: impl IntoIterator<Item = Kind>) -> Self {
        Filter(kinds.into_iter().collect())
    }
}

/// What makes elements similar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Similarity {
    /// Same kind.
    Kind,
    /// Same tags.
    Tag,
    /// Same material (materials arrive in M13; until then all elements match).
    Material,
    /// Instances of the same component definition.
    Definition,
    /// Same size (area, length or extent) within a relative tolerance.
    Size,
}

/// A pick method (ROADMAP §3.4 *Pick methods*); stored in the history as a recipe.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PickMethod {
    /// Explicit elements: a click, or a region pick resolved when it was made.
    Elements {
        /// The elements.
        elements: Vec<ElementRef>,
        /// How they were picked: `click`, `window`, `crossing`, `lasso`, `touch`, `paint`,
        /// `script`, `outliner`.
        how: String,
    },
    /// Everything the filter allows.
    All,
    /// Nothing.
    None,
    /// Everything not selected.
    Invert,
    /// Elements connected to the selection.
    Connected,
    /// One ring of neighbours more.
    Grow,
    /// One ring of neighbours less.
    Shrink,
    /// The edge loop through an edge (quad meshes).
    Loop {
        /// The seed edge.
        edge: ElementRef,
    },
    /// The edge ring across an edge (quad meshes).
    Ring {
        /// The seed edge.
        edge: ElementRef,
    },
    /// Faces connected to a face whose normals lie within an angle of it.
    Angle {
        /// The seed face.
        face: ElementRef,
        /// Maximum angle in degrees.
        degrees: f64,
    },
    /// Elements similar to a seed.
    Similar {
        /// The seed element.
        seed: ElementRef,
        /// The criterion.
        by: Similarity,
        /// Relative tolerance for `size`.
        tolerance: f64,
    },
    /// A query such as `face.area < 1 mm²`.
    Query {
        /// The query text.
        text: String,
    },
    /// The elements of a selection set.
    Set {
        /// The set.
        set: Id,
    },
    /// Everything inside a section slab (window: wholly inside; crossing: touching it); the
    /// slab is recorded with the step — `[MATH-4.2]`.
    Slab {
        /// The slab.
        slab: pick::SlabPick,
        /// Crossing instead of window.
        #[serde(default)]
        crossing: bool,
    },
}

impl PickMethod {
    /// Script name of the method.
    pub fn name(&self) -> String {
        match self {
            PickMethod::Elements { how, .. } => how.clone(),
            other => crate::ops::variant_name(serde_json::to_value(other).ok()),
        }
    }
}

/// One step of the selection history.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Step {
    /// The pick.
    pub method: PickMethod,
    /// How it combined with the selection.
    pub operator: Operator,
    /// The filter at that moment.
    pub filter: Filter,
    /// Number of selected elements after the step.
    pub count: usize,
    /// Disabled steps are skipped when the selection is recomputed.
    pub enabled: bool,
}

/// What a selection set holds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SetRecipe {
    /// Fixed identities.
    Static {
        /// The elements.
        elements: Vec<ElementRef>,
    },
    /// A query, re-evaluated whenever the set is used.
    Query {
        /// The query text.
        text: String,
    },
    /// A selection history, replayed whenever the set is used.
    Steps {
        /// The steps.
        steps: Vec<Step>,
    },
}

impl SetRecipe {
    /// Whether the set is recomputed on use.
    pub fn is_live(&self) -> bool {
        !matches!(self, SetRecipe::Static { .. })
    }
}

/// Errors of selection operations.
#[derive(Debug, Clone, PartialEq)]
pub enum SelectionError {
    /// The query could not be read.
    Query(query::QueryError),
    /// A seed element does not exist or has the wrong kind.
    BadSeed,
    /// No such history step or set.
    NoSuchStep,
    /// Nothing to undo or redo.
    NothingToUndo,
}

impl SelectionError {
    /// English message, also used as the translation message id.
    pub fn message_id(&self) -> &'static str {
        match self {
            SelectionError::Query(e) => e.message_id(),
            SelectionError::BadSeed => "The element to start from does not fit this pick method",
            SelectionError::NoSuchStep => "There is no such selection step",
            SelectionError::NothingToUndo => "Nothing to undo",
        }
    }
}

type Snapshot = (BTreeSet<ElementRef>, Vec<Step>);

/// Where clicks and region picks reach (ROADMAP §3.4): anywhere, or only inside the section
/// slab on the active plane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    /// Clicks and regions pick whatever they reach.
    #[default]
    Free,
    /// Clicks and regions pick only elements that reach into the section slab.
    InSection,
}

impl Scope {
    /// Script name (`free`, `in_section`).
    pub fn name(self) -> &'static str {
        match self {
            Scope::Free => "free",
            Scope::InSection => "in_section",
        }
    }

    /// Parses a script name.
    pub fn parse(s: &str) -> Option<Self> {
        match s
            .trim()
            .to_ascii_lowercase()
            .replace([' ', '-'], "_")
            .as_str()
        {
            "free" => Some(Scope::Free),
            "in_section" | "section" | "in_slab" => Some(Scope::InSection),
            _ => None,
        }
    }
}

/// How an explicit pick was made by pointing in the view: the picks the scope restricts.
const POINTED: [&str; 6] = ["click", "window", "crossing", "lasso", "touch", "paint"];

/// The selection with its history and its own undo.
#[derive(Debug, Clone, Default)]
pub struct Selection {
    items: BTreeSet<ElementRef>,
    history: Vec<Step>,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    /// Operator used when a pick names none (sticky mode); `None` means replace.
    pub sticky: Option<Operator>,
    /// The filter bar.
    pub filter: Filter,
    /// Where clicks and region picks reach.
    pub scope: Scope,
}

impl Selection {
    /// Selected elements in a stable order.
    pub fn items(&self) -> &BTreeSet<ElementRef> {
        &self.items
    }

    /// Whether an element is selected.
    pub fn contains(&self, e: &ElementRef) -> bool {
        self.items.contains(e)
    }

    /// The history.
    pub fn history(&self) -> &[Step] {
        &self.history
    }

    /// Number of selected elements per kind (status bar, ROADMAP §3.4 *Presentation*).
    pub fn count_by_kind(&self, st: &DocumentState) -> BTreeMap<Kind, usize> {
        let mut m = BTreeMap::new();
        for e in &self.items {
            if let Some(k) = st.kind_of(e) {
                *m.entry(k).or_insert(0) += 1;
            }
        }
        m
    }

    /// Picks with a method and an operator (or the sticky one), records the step and returns
    /// the new number of selected elements.
    pub fn pick(
        &mut self,
        st: &DocumentState,
        method: PickMethod,
        operator: Option<Operator>,
    ) -> Result<usize, SelectionError> {
        // With a slab the sticky operator defaults to *add*: slice after slice builds up.
        let default = if matches!(method, PickMethod::Slab { .. }) {
            Operator::Add
        } else {
            Operator::Replace
        };
        let operator = operator.or(self.sticky).unwrap_or(default);
        let mut p = evaluate(st, &method, &self.items, &self.filter)?;
        // In the section scope, pointing reaches only what lies in the slab (crossing: an
        // element counts when any of its vertices lies inside).
        if self.scope == Scope::InSection
            && let PickMethod::Elements { how, .. } = &method
            && POINTED.contains(&how.as_str())
            && let Some(slab) = st.section_slab()
        {
            p.retain(|e| st.reaches_into(&slab, e));
        }
        // All and Invert reach the slab too: Invert flips what lies in the slab and keeps the
        // rest of the selection as it is, so switching back to the free scope finds it intact.
        if self.scope == Scope::InSection
            && matches!(method, PickMethod::All | PickMethod::Invert)
            && let Some(slab) = st.section_slab()
        {
            p.retain(|e| st.reaches_into(&slab, e));
            if matches!(method, PickMethod::Invert) {
                p.extend(
                    self.items
                        .iter()
                        .filter(|e| !st.reaches_into(&slab, e))
                        .copied(),
                );
            }
        }
        self.save_undo();
        self.items = operator.combine(&self.items, &p);
        self.history.push(Step {
            method,
            operator,
            filter: self.filter.clone(),
            count: self.items.len(),
            enabled: true,
        });
        Ok(self.items.len())
    }

    /// Shows `items` as the selection without recording a step: a preview while dragging,
    /// whose end records the step.
    pub fn show(&mut self, items: impl IntoIterator<Item = ElementRef>) {
        self.items = items.into_iter().collect();
    }

    /// Keeps only the selected elements for which `keep` holds (not a recorded step).
    pub fn retain(&mut self, keep: impl Fn(&ElementRef) -> bool) {
        self.items.retain(|e| keep(e));
    }

    /// Clears the selection (a recorded step).
    pub fn clear(&mut self, st: &DocumentState) {
        let _ = self.pick(st, PickMethod::None, Some(Operator::Replace));
    }

    fn save_undo(&mut self) {
        self.undo.push((self.items.clone(), self.history.clone()));
        if self.undo.len() > 1000 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Undoes the last selection step (Ctrl+Alt+Z), separate from model undo.
    pub fn undo_step(&mut self) -> Result<(), SelectionError> {
        let (items, history) = self.undo.pop().ok_or(SelectionError::NothingToUndo)?;
        self.redo.push((
            std::mem::replace(&mut self.items, items),
            std::mem::replace(&mut self.history, history),
        ));
        Ok(())
    }

    /// Redoes a selection step.
    pub fn redo_step(&mut self) -> Result<(), SelectionError> {
        let (items, history) = self.redo.pop().ok_or(SelectionError::NothingToUndo)?;
        self.undo.push((
            std::mem::replace(&mut self.items, items),
            std::mem::replace(&mut self.history, history),
        ));
        Ok(())
    }

    /// Enables or disables a history step and recomputes the selection.
    pub fn set_step_enabled(
        &mut self,
        st: &DocumentState,
        index: usize,
        enabled: bool,
    ) -> Result<Vec<ElementRef>, SelectionError> {
        if index >= self.history.len() {
            return Err(SelectionError::NoSuchStep);
        }
        self.save_undo();
        self.history[index].enabled = enabled;
        Ok(self.recompute(st))
    }

    /// Replaces the operator of a history step and recomputes the selection.
    pub fn set_step_operator(
        &mut self,
        st: &DocumentState,
        index: usize,
        operator: Operator,
    ) -> Result<Vec<ElementRef>, SelectionError> {
        if index >= self.history.len() {
            return Err(SelectionError::NoSuchStep);
        }
        self.save_undo();
        self.history[index].operator = operator;
        Ok(self.recompute(st))
    }

    /// Replays the enabled history steps against the current model; returns the elements
    /// that steps referred to but which no longer exist.
    pub fn recompute(&mut self, st: &DocumentState) -> Vec<ElementRef> {
        let (items, history, vanished) = replay(st, &self.history);
        self.items = items;
        self.history = history;
        vanished
    }

    /// Carries the selection (and the history's explicit elements) through an edit:
    /// split elements pass their selection to all children, merged elements are selected if
    /// any parent was, removed elements are reported (ROADMAP §3.4 *Under edits*).
    pub fn apply_lineage(&mut self, lineage: &Lineage) -> Vec<ElementRef> {
        let vanished = apply_lineage(&mut self.items, lineage);
        for step in &mut self.history {
            if let PickMethod::Elements { elements, .. } = &mut step.method {
                let mut set: BTreeSet<ElementRef> = elements.iter().copied().collect();
                apply_lineage(&mut set, lineage);
                *elements = set.into_iter().collect();
            }
        }
        vanished
    }

    /// Drops elements that no longer exist (after model undo) and reports them.
    pub fn prune(&mut self, st: &DocumentState) -> Vec<ElementRef> {
        let mut index = st.existence();
        let gone: Vec<ElementRef> = self
            .items
            .iter()
            .filter(|e| !index.exists(e))
            .copied()
            .collect();
        for e in &gone {
            self.items.remove(e);
        }
        gone
    }
}

/// Applies a lineage to a set of elements; returns those that vanished.
pub fn apply_lineage(set: &mut BTreeSet<ElementRef>, lineage: &Lineage) -> Vec<ElementRef> {
    let mut vanished = Vec::new();
    for (parent, children) in &lineage.split {
        if set.remove(parent) {
            set.extend(children.iter().copied());
        }
    }
    for (parents, child) in &lineage.merged {
        let mut any = false;
        for p in parents {
            any |= set.remove(p);
        }
        if any {
            set.insert(*child);
        }
    }
    for r in &lineage.removed {
        if set.remove(r) {
            vanished.push(*r);
        }
    }
    vanished
}

/// Replays steps from an empty selection.
fn replay(
    st: &DocumentState,
    steps: &[Step],
) -> (BTreeSet<ElementRef>, Vec<Step>, Vec<ElementRef>) {
    let mut items = BTreeSet::new();
    let mut vanished = Vec::new();
    let mut out = Vec::with_capacity(steps.len());
    for step in steps {
        let mut step = step.clone();
        if step.enabled {
            if let PickMethod::Elements { elements, .. } = &step.method {
                vanished.extend(elements.iter().filter(|e| !st.exists(e)).copied());
            }
            if let Ok(p) = evaluate(st, &step.method, &items, &step.filter) {
                items = step.operator.combine(&items, &p);
            }
        }
        step.count = items.len();
        out.push(step);
    }
    (items, out, vanished)
}

/// Whether an element can be picked: it exists, passes the filter and its object is neither
/// hidden nor locked by a tag.
pub fn pickable(st: &DocumentState, e: &ElementRef, filter: &Filter) -> bool {
    let Some(kind) = st.kind_of(e) else {
        return false;
    };
    if !filter.allows(kind) || !st.exists(e) {
        return false;
    }
    let object = match e {
        ElementRef::Object(id) => Some(*id),
        other => other.body(),
    };
    object.is_none_or(|o| st.is_visible(o) && !st.is_locked(o))
}

/// Evaluates a pick method to the set `P` (already filtered).
pub fn evaluate(
    st: &DocumentState,
    method: &PickMethod,
    current: &BTreeSet<ElementRef>,
    filter: &Filter,
) -> Result<BTreeSet<ElementRef>, SelectionError> {
    let raw: BTreeSet<ElementRef> = match method {
        PickMethod::Elements { elements, .. } => elements.iter().copied().collect(),
        PickMethod::All => pick::all(st, filter, current),
        PickMethod::None => BTreeSet::new(),
        PickMethod::Invert => {
            let universe = pick::all(st, filter, current);
            universe.difference(current).copied().collect()
        }
        PickMethod::Connected => pick::connected(st, current),
        PickMethod::Grow => pick::grow(st, current),
        PickMethod::Shrink => pick::shrink(st, current),
        PickMethod::Loop { edge } => pick::edge_loop(st, edge).ok_or(SelectionError::BadSeed)?,
        PickMethod::Ring { edge } => pick::edge_ring(st, edge).ok_or(SelectionError::BadSeed)?,
        PickMethod::Angle { face, degrees } => {
            pick::faces_within_angle(st, face, *degrees).ok_or(SelectionError::BadSeed)?
        }
        PickMethod::Similar {
            seed,
            by,
            tolerance,
        } => pick::similar(st, seed, *by, *tolerance, filter).ok_or(SelectionError::BadSeed)?,
        PickMethod::Query { text } => {
            query::select(st, text, filter).map_err(SelectionError::Query)?
        }
        PickMethod::Set { set } => set_elements(st, *set)?,
        PickMethod::Slab { slab, crossing } => {
            let slab = slab.slab().ok_or(SelectionError::BadSeed)?;
            pick::slab_pick(st, &slab, *crossing, filter)
                .into_iter()
                .collect()
        }
    };
    Ok(raw
        .into_iter()
        .filter(|e| pickable(st, e, filter))
        .collect())
}

/// The current elements of a selection set (live sets are recomputed).
pub fn set_elements(st: &DocumentState, set: Id) -> Result<BTreeSet<ElementRef>, SelectionError> {
    let s = st.sets.get(&set).ok_or(SelectionError::NoSuchStep)?;
    Ok(match &s.recipe {
        SetRecipe::Static { elements } => {
            elements.iter().filter(|e| st.exists(e)).copied().collect()
        }
        SetRecipe::Query { text } => {
            query::select(st, text, &Filter::default()).map_err(SelectionError::Query)?
        }
        SetRecipe::Steps { steps } => replay(st, steps).0,
    })
}

#[cfg(test)]
mod checks;

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[u32]) -> BTreeSet<u32> {
        v.iter().copied().collect()
    }

    #[test]
    fn operators_follow_the_table_of_the_roadmap() {
        let (sel, p) = (s(&[1, 2, 3, 4, 5, 6]), s(&[5, 6, 7, 8]));
        assert_eq!(Operator::Replace.combine(&sel, &p), s(&[5, 6, 7, 8]));
        assert_eq!(
            Operator::Add.combine(&sel, &p),
            s(&[1, 2, 3, 4, 5, 6, 7, 8])
        );
        assert_eq!(Operator::Subtract.combine(&sel, &p), s(&[1, 2, 3, 4]));
        assert_eq!(Operator::Toggle.combine(&sel, &p), s(&[1, 2, 3, 4, 7, 8]));
        assert_eq!(Operator::Intersect.combine(&sel, &p), s(&[5, 6]));
    }

    #[test]
    fn lineage_splits_merges_and_reports() {
        let (a, b, c, d) = (
            ElementRef::Tag(Id(1)),
            ElementRef::Tag(Id(2)),
            ElementRef::Tag(Id(3)),
            ElementRef::Tag(Id(4)),
        );
        let mut set: BTreeSet<_> = [a, c].into_iter().collect();
        let gone = apply_lineage(
            &mut set,
            &Lineage {
                split: vec![(a, vec![b, d])],
                merged: vec![],
                removed: vec![c],
            },
        );
        assert_eq!(gone, vec![c]);
        assert_eq!(set, [b, d].into_iter().collect());
    }
}
