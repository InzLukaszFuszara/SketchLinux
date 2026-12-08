// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The component library (ROADMAP §7 M2): a bundled set of CC BY-SA parts and the user's own
//! folders of `.skl` files. An item is inserted as a component: its bodies become the children
//! of a new definition (shared by every later insert of the same item) and an instance places
//! it, standing on the active plane at the chosen point.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use glam::{DAffine3, DVec3};

use crate::document::Document;
use crate::file::{self, FileError};
use crate::model::{DocumentState, Id, ObjectKind};
use crate::ops::{LibraryBody, Operation};
use crate::polymesh::PolyMesh;

include!(concat!(env!("OUT_DIR"), "/library.rs"));

/// The bundled categories in display order, with their English labels (message ids).
pub const CATEGORIES: [(&str, &str); 7] = [
    ("furniture", "Furniture"),
    ("kitchen", "Kitchen"),
    ("food", "Food"),
    ("household", "Household"),
    ("garden", "Garden and nature"),
    ("vehicles", "Vehicles"),
    ("buildings", "Buildings and street"),
];

/// How deep a user folder is searched for `.skl` files.
const MAX_DEPTH: usize = 4;

/// Where a library item comes from.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    /// Shipped with SketchLinux.
    Bundled,
    /// A `.skl` file in one of the user's folders.
    File(PathBuf),
}

/// One part of the library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryItem {
    /// Stable id: `category/name` for bundled items, the file's path for the user's.
    pub id: String,
    /// English display name (a message id for bundled items), e.g. "Cutting board".
    pub name: String,
    /// Category: a bundled category key, or the sub-folder (or folder) name of a user file.
    pub category: String,
    /// Where it comes from.
    pub source: Source,
}

/// The display name of a file stem: `cutting_board` → "Cutting board".
pub fn display_name(stem: &str) -> String {
    let words = stem.replace(['_', '-'], " ");
    let mut chars = words.trim().chars();
    match chars.next() {
        Some(c) => c.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// A key that sorts names alphabetically in English and Polish: lower case, and a letter with
/// a Polish diacritic right after its base letter ("Łóżko" between "Lustro" and "Materac").
pub fn sort_key(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    for c in name.chars().flat_map(char::to_lowercase) {
        let base = match c {
            'ą' => Some('a'),
            'ć' => Some('c'),
            'ę' => Some('e'),
            'ł' => Some('l'),
            'ń' => Some('n'),
            'ó' => Some('o'),
            'ś' => Some('s'),
            'ź' | 'ż' => Some('z'),
            _ => None,
        };
        match base {
            // `~` sorts after every letter, so "ł" comes after "lz" and before "m".
            Some(b) => {
                out.push(b);
                out.push('~');
                if c == 'ż' {
                    out.push('~');
                }
            }
            None => out.push(c),
        }
    }
    out
}

/// The English label of a category: a bundled one's label, else its name as given.
pub fn category_label(category: &str) -> String {
    CATEGORIES
        .iter()
        .find(|(k, _)| *k == category)
        .map_or_else(|| display_name(category), |(_, l)| (*l).to_owned())
}

/// The bundled items, sorted by category (in [`CATEGORIES`] order) and name.
pub fn bundled() -> Vec<LibraryItem> {
    let rank = |c: &str| CATEGORIES.iter().position(|(k, _)| *k == c);
    let mut items: Vec<LibraryItem> = BUNDLED
        .iter()
        .map(|(category, stem, _)| LibraryItem {
            id: format!("{category}/{stem}"),
            name: display_name(stem),
            category: (*category).to_owned(),
            source: Source::Bundled,
        })
        .collect();
    items.sort_by(|a, b| (rank(&a.category), &a.name).cmp(&(rank(&b.category), &b.name)));
    items
}

/// The `.skl` files in a user folder and its sub-folders (up to four levels), sorted by path.
/// Files directly in the folder take the folder's name as their category; files in a
/// sub-folder take the name of the first sub-folder. A folder that cannot be read gives none.
pub fn scan_folder(folder: &Path) -> Vec<LibraryItem> {
    fn walk(dir: &Path, depth: usize, category: &str, out: &mut Vec<LibraryItem>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for path in paths {
            let hidden = path
                .file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with('.'));
            if hidden {
                continue;
            }
            if path.is_dir() {
                if depth < MAX_DEPTH {
                    let sub = if depth == 0 {
                        path.file_name().unwrap().to_string_lossy().into_owned()
                    } else {
                        category.to_owned()
                    };
                    walk(&path, depth + 1, &sub, out);
                }
            } else if path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("skl"))
            {
                let stem = path.file_stem().unwrap().to_string_lossy();
                out.push(LibraryItem {
                    id: path.to_string_lossy().into_owned(),
                    name: display_name(&stem),
                    category: category.to_owned(),
                    source: Source::File(path.clone()),
                });
            }
        }
    }
    let mut out = Vec::new();
    let own = folder
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    walk(folder, 0, &own, &mut out);
    out
}

/// The user's library folders by default: `$XDG_DATA_HOME/sketchlinux/library` (or
/// `~/.local/share/sketchlinux/library`; on Windows `%APPDATA%\sketchlinux\library`) and the
/// folders listed in `SKETCHLINUX_LIBRARY` (separated by `:`, on Windows by `;`). Folders are
/// listed whether or not they exist yet.
pub fn default_folders() -> Vec<PathBuf> {
    default_folders_in(
        crate::file::windows_fallback(std::env::var_os("XDG_DATA_HOME"), "APPDATA"),
        std::env::var_os("HOME"),
        std::env::var_os("SKETCHLINUX_LIBRARY"),
    )
}

fn default_folders_in(
    xdg_data_home: Option<std::ffi::OsString>,
    home: Option<std::ffi::OsString>,
    extra: Option<std::ffi::OsString>,
) -> Vec<PathBuf> {
    let data = xdg_data_home
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| home.map(|h| PathBuf::from(h).join(".local/share")));
    let mut out: Vec<PathBuf> = data
        .map(|d| d.join("sketchlinux").join("library"))
        .into_iter()
        .collect();
    if let Some(extra) = extra {
        for p in std::env::split_paths(&extra) {
            if !p.as_os_str().is_empty() && !out.contains(&p) {
                out.push(p);
            }
        }
    }
    out
}

/// The placement of an inserted part standing on a plane at `at`: its X, Y and Z axes become
/// the plane's `U`, `W` and `N`.
pub fn placement(frame: &sketch_core::Frame, at: DVec3) -> DAffine3 {
    DAffine3::from_mat3_translation(frame.matrix(), at)
}

/// The bundled items followed by those of each folder, without duplicate ids.
pub fn items(folders: &[PathBuf]) -> Vec<LibraryItem> {
    let mut seen = BTreeSet::new();
    bundled()
        .into_iter()
        .chain(folders.iter().flat_map(|f| scan_folder(f)))
        .filter(|i| seen.insert(i.id.clone()))
        .collect()
}

/// The items whose name, translated name or category contains `query` (any case); an empty
/// query matches everything. `translate` gives the name in the UI language.
pub fn search<'a>(
    items: &'a [LibraryItem],
    query: &str,
    translate: &dyn Fn(&str) -> String,
) -> Vec<&'a LibraryItem> {
    let q = query.trim().to_lowercase();
    items
        .iter()
        .filter(|i| {
            q.is_empty()
                || [
                    i.name.clone(),
                    translate(&i.name),
                    category_label(&i.category),
                    translate(&category_label(&i.category)),
                ]
                .iter()
                .any(|s| s.to_lowercase().contains(&q))
        })
        .collect()
}

/// The bodies of a library item, placed so that the centre of the bottom of their bounding box
/// is the origin.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryPart {
    /// Bodies: name, mesh and placement.
    pub bodies: Vec<(String, Arc<PolyMesh>, DAffine3)>,
    /// Size of the bounding box (mm).
    pub size: DVec3,
}

/// Why an item cannot be inserted.
#[derive(Debug, Clone, PartialEq)]
pub enum LibraryError {
    /// No item has this id.
    NoSuchItem,
    /// The file cannot be read as a document.
    File(FileError),
    /// The document has no bodies to insert.
    Empty,
}

impl LibraryError {
    /// English message id.
    pub fn message_id(&self) -> &'static str {
        match self {
            LibraryError::NoSuchItem => "There is no such part in the library",
            LibraryError::File(e) => e.message_id(),
            LibraryError::Empty => "The library file has no bodies to insert",
        }
    }
}

/// The `.skl` bytes of a bundled item.
fn bundled_bytes(id: &str) -> Option<&'static [u8]> {
    BUNDLED
        .iter()
        .find(|(c, s, _)| format!("{c}/{s}") == id)
        .map(|(_, _, b)| *b)
}

/// How many groups and instances deep bodies are placed.
const MAX_NESTING: usize = 32;

/// The bodies under `parent` (through groups and component instances), placed by `at`;
/// `levels` more groups or instances are entered below it.
fn walk_bodies(
    st: &DocumentState,
    parent: Option<Id>,
    at: DAffine3,
    levels: usize,
    out: &mut Vec<(String, Arc<PolyMesh>, DAffine3)>,
) {
    for id in st.children(parent) {
        let o = &st.objects[&id];
        place_body(st, id, at * o.transform, levels, out);
    }
}

/// One object placed by `t`: a body, or the bodies of a group or instance.
fn place_body(
    st: &DocumentState,
    id: Id,
    t: DAffine3,
    levels: usize,
    out: &mut Vec<(String, Arc<PolyMesh>, DAffine3)>,
) {
    let o = &st.objects[&id];
    let container = match &o.kind {
        ObjectKind::Body(mesh) => return out.push((o.name.clone(), mesh.clone(), t)),
        ObjectKind::Group => id,
        ObjectKind::Instance { definition } => *definition,
    };
    // Deeper than MAX_NESTING levels (or a cycle) is not placed.
    if let Some(left) = levels.checked_sub(1) {
        walk_bodies(st, Some(container), t, left, out);
    }
}

/// Every body of a document state with its world placement: through groups and through
/// component instances (definitions are not placed on their own).
pub fn world_bodies(st: &DocumentState) -> Vec<(String, Arc<PolyMesh>, DAffine3)> {
    let mut out = Vec::new();
    walk_bodies(st, None, DAffine3::IDENTITY, MAX_NESTING, &mut out);
    out
}

/// The world bounding box `(min, max)` of an object (a body, group or instance), or `None`
/// when it holds no vertices or does not exist. Objects inside groups are placed by their
/// parents' transforms.
pub fn world_bounds(st: &DocumentState, id: Id) -> Option<(DVec3, DVec3)> {
    let mut t = st.objects.get(&id)?.transform;
    let mut parent = st.objects[&id].parent;
    while let Some(p) = parent.and_then(|p| st.objects.get(&p)) {
        t = p.transform * t;
        parent = p.parent;
    }
    let mut out = Vec::new();
    place_body(st, id, t, MAX_NESTING, &mut out);
    bounds_of(&out)
}

/// The bounding box of placed bodies.
fn bounds_of(bodies: &[(String, Arc<PolyMesh>, DAffine3)]) -> Option<(DVec3, DVec3)> {
    let mut points = bodies
        .iter()
        .flat_map(|(_, m, t)| m.vertices.iter().map(move |v| t.transform_point3(v.pos)))
        .peekable();
    points.peek()?;
    Some(
        points.fold((DVec3::INFINITY, DVec3::NEG_INFINITY), |(lo, hi), p| {
            (lo.min(p), hi.max(p))
        }),
    )
}

/// Reads a library item and centres its bodies (see [`LibraryPart`]).
pub fn load(item: &LibraryItem) -> Result<LibraryPart, LibraryError> {
    let doc = match &item.source {
        Source::Bundled => {
            let bytes = bundled_bytes(&item.id).ok_or(LibraryError::NoSuchItem)?;
            file::from_bytes(bytes)
        }
        Source::File(path) => file::open(path),
    }
    .map_err(LibraryError::File)?;
    part_of(doc.state())
}

/// The bodies of a document state, centred: the centre of the bottom of their bounding box
/// moves to the origin.
pub fn part_of(st: &DocumentState) -> Result<LibraryPart, LibraryError> {
    let bodies = world_bodies(st);
    let (lo, hi) = bounds_of(&bodies).ok_or(LibraryError::Empty)?;
    let shift =
        DAffine3::from_translation(-DVec3::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0, lo.z));
    Ok(LibraryPart {
        bodies: bodies
            .into_iter()
            .map(|(n, m, t)| (n, m, shift * t))
            .collect(),
        size: hi - lo,
    })
}

impl Document {
    /// The operation that inserts a library item placed by `transform`: another instance of the
    /// definition an earlier insert of the same item made (when it is still there), or a new
    /// definition named `name` with the part's bodies. Returns the operation and the instance's
    /// id.
    pub fn plan_library_insert(
        &mut self,
        item: &LibraryItem,
        part: &LibraryPart,
        name: &str,
        transform: DAffine3,
    ) -> (Operation, Id) {
        let existing = self
            .state()
            .definitions
            .iter()
            .find(|(_, d)| d.library.as_deref() == Some(item.id.as_str()))
            .map(|(id, _)| *id);
        if let Some(definition) = existing {
            let id = self.fresh_id();
            let op = Operation::PlaceInstance {
                id,
                definition,
                transform,
            };
            return (op, id);
        }
        let definition = self.fresh_id();
        let instance = self.fresh_id();
        let bodies = part
            .bodies
            .iter()
            .map(|(n, mesh, t)| LibraryBody {
                id: self.fresh_id(),
                name: n.clone(),
                mesh: mesh.clone(),
                transform: *t,
            })
            .collect();
        let op = Operation::InsertComponent {
            definition,
            instance,
            name: name.to_owned(),
            library: item.id.clone(),
            bodies,
            transform,
        };
        (op, instance)
    }
}

/// Finds an item by id among `items`.
pub fn find<'a>(items: &'a [LibraryItem], id: &str) -> Option<&'a LibraryItem> {
    items.iter().find(|i| i.id == id)
}

#[cfg(test)]
#[path = "library/checks.rs"]
mod checks;
