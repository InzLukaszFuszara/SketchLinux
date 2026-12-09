// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Document model of SketchLinux (ROADMAP §3.4, §3.9, §4, §7 M2): objects with stable ids,
//! serialisable operations on a timeline, memory-bounded undo with drag merging, and the
//! universal selection with operators, pick methods, queries, history and sets.

pub mod construct;
pub mod cut;
pub mod document;
pub mod editing;
pub mod file;
pub mod library;
pub mod mjcf;
pub mod model;
pub mod ops;
pub mod outline;
pub mod overlay;
pub mod pick;
pub mod polymesh;
pub mod query;
pub mod samples;
pub mod scene;
pub mod selection;

pub use construct::{Construction, Distance, Input, Snap};
pub use document::{Document, EditReport, Feature, Timeline, state_hash};
pub use file::FileError;
pub use library::{LibraryItem, LibraryPart};
pub use model::{
    Definition, DocumentState, ElementRef, Existence, FLOOR_PLAN, FrameSource, Id, Kind, Object,
    ObjectKind, Plane, Section, SectionPlane, SelectionSet, Shown, Tag, ToolFrame,
};
pub use ops::{
    CutOut, CutOutPiece, DocError, LibraryBody, Lineage, Operation, SlabCut, SlabPiece,
    TransformKind,
};
pub use pick::Region;
pub use polymesh::PolyMesh;
pub use query::QueryError;
pub use scene::{PickedKind, Scene};
pub use selection::{
    Filter, Operator, PickMethod, Scope, Selection, SelectionError, SetRecipe, Similarity, Step,
};
