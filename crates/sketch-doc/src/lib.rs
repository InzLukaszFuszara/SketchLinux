// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Document model of SketchLinux: named sketch planes and a command-based undo history.
//!
//! This is the M0 skeleton; selection, timeline and the `.skl` format follow in M2.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use glam::DVec3;
use serde::{Deserialize, Serialize};
use sketch_core::{Frame, Pov, PovError};

/// A named sketch plane: origin and percent-offset vector.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Plane {
    /// Display name.
    pub name: String,
    /// Origin in world coordinates.
    pub origin: DVec3,
    /// Percent-offset vector.
    pub pov: Pov,
}

impl Plane {
    /// The floor plan, the default plane of every new document.
    pub fn floor_plan() -> Self {
        Self {
            name: "Floor plan".into(),
            origin: DVec3::ZERO,
            pov: Pov::FLOOR_PLAN,
        }
    }

    /// The plane's frame `(o; U, W, N)`.
    pub fn frame(&self) -> Frame {
        Frame::new(self.origin, self.pov).expect("planes always hold a valid POV")
    }
}

/// Serializable state of a document (everything that undo must restore).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DocumentState {
    /// All named planes; never empty.
    pub planes: Vec<Plane>,
    /// Index of the active plane.
    pub active_plane: usize,
}

/// A reversible edit of the document.
pub trait Command: std::fmt::Debug {
    /// Applies the command.
    fn apply(&mut self, state: &mut DocumentState) -> Result<(), DocError>;
    /// Reverts the command.
    fn revert(&mut self, state: &mut DocumentState);
    /// Short English label (message id) shown in the undo menu.
    fn label(&self) -> &'static str;
}

/// Errors of document operations.
#[derive(Debug, Clone, PartialEq)]
pub enum DocError {
    /// The POV is invalid.
    Pov(PovError),
    /// Nothing to undo or redo.
    NothingToUndo,
}

impl From<PovError> for DocError {
    fn from(e: PovError) -> Self {
        Self::Pov(e)
    }
}

impl DocError {
    /// English message, also used as the translation message id.
    pub fn message_id(&self) -> &'static str {
        match self {
            DocError::Pov(PovError::ZeroLength) => "The vector has zero length",
            DocError::NothingToUndo => "Nothing to undo",
        }
    }
}

/// Changes the POV of the active plane.
#[derive(Debug)]
pub struct SetActivePlanePov {
    new: Pov,
    old: Option<Pov>,
}

impl SetActivePlanePov {
    /// Creates the command.
    pub fn new(pov: Pov) -> Self {
        Self {
            new: pov,
            old: None,
        }
    }
}

impl Command for SetActivePlanePov {
    fn apply(&mut self, state: &mut DocumentState) -> Result<(), DocError> {
        self.new.plane_normal()?;
        let plane = &mut state.planes[state.active_plane];
        self.old = Some(plane.pov);
        plane.pov = self.new;
        Ok(())
    }

    fn revert(&mut self, state: &mut DocumentState) {
        if let Some(old) = self.old {
            state.planes[state.active_plane].pov = old;
        }
    }

    fn label(&self) -> &'static str {
        "Change plane vector"
    }
}

/// A document with undo/redo history.
#[derive(Debug)]
pub struct Document {
    state: DocumentState,
    undo: Vec<Box<dyn Command + Send>>,
    redo: Vec<Box<dyn Command + Send>>,
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

impl Document {
    /// A new empty document whose active plane is the floor plan.
    pub fn new() -> Self {
        Self {
            state: DocumentState {
                planes: vec![Plane::floor_plan()],
                active_plane: 0,
            },
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    /// Current state.
    pub fn state(&self) -> &DocumentState {
        &self.state
    }

    /// The active sketch plane.
    pub fn active_plane(&self) -> &Plane {
        &self.state.planes[self.state.active_plane]
    }

    /// Executes a command and records it for undo. Failed commands change nothing.
    pub fn execute(&mut self, mut command: Box<dyn Command + Send>) -> Result<(), DocError> {
        command.apply(&mut self.state)?;
        self.undo.push(command);
        self.redo.clear();
        Ok(())
    }

    /// Undoes the last command.
    pub fn undo(&mut self) -> Result<(), DocError> {
        let mut command = self.undo.pop().ok_or(DocError::NothingToUndo)?;
        command.revert(&mut self.state);
        self.redo.push(command);
        Ok(())
    }

    /// Redoes the last undone command.
    pub fn redo(&mut self) -> Result<(), DocError> {
        let mut command = self.redo.pop().ok_or(DocError::NothingToUndo)?;
        command.apply(&mut self.state)?;
        self.undo.push(command);
        Ok(())
    }

    /// Deterministic hash of the state, used by `@undoable` scenarios.
    pub fn state_hash(&self) -> String {
        let json = serde_json::to_string(&self.state).expect("state serialises");
        let mut hasher = DefaultHasher::new();
        json.hash(&mut hasher);
        format!("{:016x}", hasher.finish())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_document_opens_on_the_floor_plan() {
        assert_eq!(Document::new().active_plane().pov, Pov::FLOOR_PLAN);
    }

    #[test]
    fn undo_restores_the_state() {
        let mut doc = Document::new();
        let before = doc.state_hash();
        doc.execute(Box::new(SetActivePlanePov::new(Pov::new(0.0, 0.0, 100.0))))
            .unwrap();
        assert_ne!(doc.state_hash(), before);
        doc.undo().unwrap();
        assert_eq!(doc.state_hash(), before);
        doc.redo().unwrap();
        assert_eq!(doc.active_plane().pov, Pov::new(0.0, 0.0, 100.0));
    }

    #[test]
    fn invalid_pov_changes_nothing() {
        let mut doc = Document::new();
        let err = doc.execute(Box::new(SetActivePlanePov::new(Pov::new(-100.0, 0.0, 0.0))));
        assert_eq!(err.unwrap_err().message_id(), "The vector has zero length");
        assert_eq!(doc.active_plane().pov, Pov::FLOOR_PLAN);
        assert!(doc.undo().is_err());
    }
}
