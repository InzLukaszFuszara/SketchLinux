// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The `.skl` file format (ROADMAP §4 *Files*, `docs/file-format.md`): a zip holding
//!
//! - `manifest.ron`: format version and generator,
//! - `document.ron`: base state, timeline and settings, with meshes referred to by path,
//! - `meshes/<hash>.cbor`: each distinct mesh once (shared definitions are stored once),
//! - `thumbnail.png` (optional).
//!
//! Files from older format versions are upgraded by a chain of migrations; files from a newer
//! SketchLinux are refused with a clear message. Writes are atomic (temporary file + rename),
//! so a failed or interrupted save never damages the existing file.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::document::{Document, Timeline};
use crate::model::DocumentState;
use crate::ops::Operation;
use crate::polymesh::PolyMesh;

/// The format version written by this build.
pub const FORMAT_VERSION: u32 = 6;

/// Largest uncompressed entry accepted (guards against zip bombs).
const MAX_ENTRY: u64 = 2 * 1024 * 1024 * 1024;

/// Errors of reading and writing `.skl` files.
#[derive(Debug, Clone, PartialEq)]
pub enum FileError {
    /// Not a zip or no manifest.
    NotADocument,
    /// Made with a newer SketchLinux (the format version is higher than this build knows).
    Newer(u32),
    /// The content is damaged.
    Damaged(String),
    /// Reading or writing failed.
    Io(String),
}

impl FileError {
    /// English message, also used as the translation message id.
    pub fn message_id(&self) -> &'static str {
        match self {
            FileError::NotADocument => "The file is not a SketchLinux document",
            FileError::Newer(_) => {
                "The file was made with a newer version of SketchLinux. Update SketchLinux to open it."
            }
            FileError::Damaged(_) => "The file is damaged and cannot be opened",
            FileError::Io(_) => "The file cannot be read or written",
        }
    }
}

impl std::fmt::Display for FileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FileError::Damaged(d) | FileError::Io(d) => write!(f, "{} ({d})", self.message_id()),
            _ => f.write_str(self.message_id()),
        }
    }
}

impl From<std::io::Error> for FileError {
    fn from(e: std::io::Error) -> Self {
        FileError::Io(e.to_string())
    }
}

/// `manifest.ron`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    /// Format version (see [`FORMAT_VERSION`]).
    pub format_version: u32,
    /// Program that wrote the file.
    pub generator: String,
}

/// `document.ron`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct DocumentFile {
    base: DocumentState,
    timeline: Timeline,
    #[serde(default)]
    parametric: bool,
    #[serde(default)]
    issued_ids: u64,
}

thread_local! {
    static OUT_MESHES: RefCell<Option<BTreeMap<String, Vec<u8>>>> = const { RefCell::new(None) };
    static IN_MESHES: RefCell<Option<BTreeMap<String, Arc<PolyMesh>>>> = const { RefCell::new(None) };
}

/// Serde adapter for meshes: inline in JSON (scripts, hashes), a path into `meshes/` in files.
pub mod mesh_ref {
    use super::*;
    use serde::{Deserializer, Serializer};

    /// Writes the mesh, or its path while a file is being written.
    pub fn serialize<S: Serializer>(mesh: &Arc<PolyMesh>, s: S) -> Result<S::Ok, S::Error> {
        let path = OUT_MESHES.with(|out| {
            let mut out = out.borrow_mut();
            let table = out.as_mut()?;
            let mut bytes = Vec::new();
            ciborium::into_writer(&**mesh, &mut bytes).ok()?;
            let mut h = DefaultHasher::new();
            bytes.hash(&mut h);
            let path = format!("meshes/{:016x}.cbor", h.finish());
            table.entry(path.clone()).or_insert(bytes);
            Some(path)
        });
        match path {
            Some(p) => s.serialize_str(&p),
            None => mesh.serialize(s),
        }
    }

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Field {
        Path(String),
        Inline(PolyMesh),
    }

    /// Reads an inline mesh or a path into the file's meshes.
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Arc<PolyMesh>, D::Error> {
        match Field::deserialize(d)? {
            Field::Inline(m) => Ok(Arc::new(m)),
            Field::Path(p) => IN_MESHES
                .with(|m| m.borrow().as_ref().and_then(|t| t.get(&p).cloned()))
                .ok_or_else(|| serde::de::Error::custom(format!("missing mesh {p}"))),
        }
    }
}

/// Writes a document to `.skl` bytes.
pub fn to_bytes(doc: &Document, thumbnail: Option<&[u8]>) -> Result<Vec<u8>, FileError> {
    let file = DocumentFile {
        base: doc.base().clone(),
        timeline: doc.timeline().clone(),
        parametric: doc.parametric,
        issued_ids: doc.issued_ids(),
    };
    OUT_MESHES.with(|m| *m.borrow_mut() = Some(BTreeMap::new()));
    let pretty = ron::ser::PrettyConfig::default().struct_names(true);
    let body = ron::Options::default().to_string_pretty(&file, pretty.clone());
    let meshes = OUT_MESHES
        .with(|m| m.borrow_mut().take())
        .unwrap_or_default();
    let body = body.map_err(|e| FileError::Damaged(e.to_string()))?;
    let manifest = ron::Options::default()
        .to_string_pretty(
            &Manifest {
                format_version: FORMAT_VERSION,
                generator: format!("SketchLinux {}", env!("CARGO_PKG_VERSION")),
            },
            pretty,
        )
        .map_err(|e| FileError::Damaged(e.to_string()))?;

    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let deflate = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .last_modified_time(zip::DateTime::default());
    let stored = deflate.compression_method(zip::CompressionMethod::Stored);
    let mut put = |name: &str, bytes: &[u8], opts| -> Result<(), FileError> {
        zip.start_file(name, opts)
            .map_err(|e| FileError::Io(e.to_string()))?;
        zip.write_all(bytes)?;
        Ok(())
    };
    put("manifest.ron", manifest.as_bytes(), stored)?;
    put("document.ron", body.as_bytes(), deflate)?;
    for (path, bytes) in &meshes {
        put(path, bytes, deflate)?;
    }
    if let Some(png) = thumbnail {
        put("thumbnail.png", png, stored)?;
    }
    let cursor = zip.finish().map_err(|e| FileError::Io(e.to_string()))?;
    Ok(cursor.into_inner())
}

fn read_entry<R: Read + std::io::Seek>(
    zip: &mut zip::ZipArchive<R>,
    name: &str,
) -> Result<Vec<u8>, FileError> {
    read_entry_up_to(zip, name, MAX_ENTRY)
}

/// Reads an entry of at most `max` uncompressed bytes.
fn read_entry_up_to<R: Read + std::io::Seek>(
    zip: &mut zip::ZipArchive<R>,
    name: &str,
    max: u64,
) -> Result<Vec<u8>, FileError> {
    let entry = zip
        .by_name(name)
        .map_err(|_| FileError::Damaged(format!("missing {name}")))?;
    if entry.size() > max {
        return Err(FileError::Damaged(format!("{name} is too large")));
    }
    let mut out = Vec::new();
    entry
        .take(max)
        .read_to_end(&mut out)
        .map_err(|e| FileError::Damaged(e.to_string()))?;
    Ok(out)
}

/// One step of the migration chain: upgrades a document read from version `n` to `n + 1`.
/// Fields added in version `n + 1` are read with a placeholder default (see
/// `model::unset_scale`) and filled in here, so each step works on typed structs.
type Migration = fn(&mut DocumentFile) -> Result<(), FileError>;

/// Migrations, indexed by the version they upgrade from. Every format change appends a step
/// here and a golden file to `features/reference/files/` (`v<version>-*.skl`).
const MIGRATIONS: &[Migration] = &[v0_to_v1, v1_to_v2, v2_to_v3, v3_to_v4, v4_to_v5, v5_to_v6];

/// Version 1 adds the scale of 100 % (ROADMAP §3.1): old files get 100 of their unit (the one
/// the document shows, after the active timeline), for the document default and every plane.
fn v0_to_v1(file: &mut DocumentFile) -> Result<(), FileError> {
    let t = &file.timeline;
    let unit = t.features[..t.marker.min(t.features.len())]
        .iter()
        .filter(|f| !f.suppressed)
        .filter_map(|f| match f.op {
            crate::ops::Operation::SetUnits { unit } => Some(unit),
            _ => None,
        })
        .next_back()
        .unwrap_or(file.base.unit);
    let scale = sketch_core::default_scale(unit);
    file.base.pov_scale = scale;
    for plane in file.base.planes.values_mut() {
        plane.scale = scale;
    }
    Ok(())
}

/// Version 2 turns sketch planes by angles about the world axes `[MATH-2.9]` instead of a
/// percent-offset vector: each plane gets the angles of the frame its vector gave `[MATH-2.2]`,
/// so it lies exactly where it did. Operations in the timeline keep their vectors.
fn v1_to_v2(file: &mut DocumentFile) -> Result<(), FileError> {
    for plane in file.base.planes.values_mut() {
        if let Some(pov) = plane.legacy_pov.take() {
            plane.angles = crate::Plane::angles_of_pov(pov)
                .map_err(|e| FileError::Damaged(format!("plane {:?}: {e}", plane.name)))?;
        }
    }
    Ok(())
}

/// Version 3 lets a plane have a drawn size (width × height, ROADMAP §5.3 *Plane tab*) and
/// puts the section slab on the active plane. Planes of older files keep being sized to the
/// model (`size: None`). The section keeps its mode, depth and isolation; the reference plane
/// it had of its own (`height`, `origin`, `pov`, `placement`) is dropped when the file is
/// read, so the section is centred on the active plane; so is the soft selection's `pov`, whose
/// falloff takes the active plane's axes. The version is raised so that older
/// builds refuse files with sizes instead of dropping them.
fn v2_to_v3(file: &mut DocumentFile) -> Result<(), FileError> {
    for plane in file.base.planes.values_mut() {
        plane.size = None;
    }
    Ok(())
}

/// Version 4 records with each section plane the full turn (angles) and size of the plane it
/// was made on and the section depth. Section planes of older files get the turn of their
/// vector `[MATH-2.2]`, no size (sized to the model) and the file's section depth; added in the
/// timeline, they get the same when the timeline is replayed. The version is raised so that
/// older builds refuse files with series of section planes instead of dropping them.
fn v3_to_v4(file: &mut DocumentFile) -> Result<(), FileError> {
    let depth = file.base.section.depth;
    for plane in file.base.section_planes.values_mut() {
        plane.angles = crate::Plane::angles_of_pov(plane.pov)
            .map_err(|e| FileError::Damaged(format!("section plane {:?}: {e}", plane.name)))?;
        plane.size = None;
        plane.depth = depth;
    }
    Ok(())
}

/// Version 5 lets a transform in the timeline cut the section slab out first (`cut`, ROADMAP
/// §3.15 *Transforms in the section*); the version is raised so that older builds refuse files
/// with cuts instead of moving whole bodies where only their slices were moved. It also has no
/// soft selection: the soft-selection settings of the document are ignored when it is read, and
/// the features that changed them are dropped from the timeline after the migrations
/// ([`drop_soft_selection`]).
fn v4_to_v5(_file: &mut DocumentFile) -> Result<(), FileError> {
    Ok(())
}

/// Version 6 adds the *Cut out* feature (`cut_out`, ROADMAP §3.15). Older files hold none, so
/// nothing changes; the version is raised so that SketchLinux 0.3.4 refuses files with cut-outs
/// and asks for an update instead of failing on a feature it does not know.
fn v5_to_v6(_file: &mut DocumentFile) -> Result<(), FileError> {
    Ok(())
}

/// Drops the soft-selection features from the timeline, keeping the roll-back marker after the
/// same features as before. Run for every file: builds made while version 5 was being written
/// could still record them.
fn drop_soft_selection(file: &mut DocumentFile) {
    let t = &mut file.timeline;
    let soft = |op: &Operation| {
        matches!(
            op,
            Operation::SetSoftSelection { .. } | Operation::ClearSoftSelection
        )
    };
    let before = t.features[..t.marker.min(t.features.len())]
        .iter()
        .filter(|f| soft(&f.op))
        .count();
    t.marker = t.marker.saturating_sub(before);
    t.features.retain(|f| !soft(&f.op));
}

/// Fails if a scale is still unset after the migrations (a damaged version 1 file).
fn check_scales(file: &DocumentFile) -> Result<(), FileError> {
    let st = &file.base;
    if sketch_core::check_scale(st.pov_scale).is_err()
        || st
            .planes
            .values()
            .any(|p| sketch_core::check_scale(p.scale).is_err())
    {
        return Err(FileError::Damaged(
            "missing or invalid scale of 100 %".into(),
        ));
    }
    Ok(())
}

/// Reads the manifest of `.skl` bytes.
pub fn manifest(bytes: &[u8]) -> Result<Manifest, FileError> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| FileError::NotADocument)?;
    let raw = read_entry(&mut zip, "manifest.ron").map_err(|_| FileError::NotADocument)?;
    let text = std::str::from_utf8(&raw).map_err(|_| FileError::NotADocument)?;
    ron::from_str(text).map_err(|_| FileError::NotADocument)
}

/// Reads a document from `.skl` bytes (upgrading older format versions).
pub fn from_bytes(bytes: &[u8]) -> Result<Document, FileError> {
    let manifest = manifest(bytes)?;
    if manifest.format_version > FORMAT_VERSION {
        return Err(FileError::Newer(manifest.format_version));
    }
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| FileError::NotADocument)?;
    let mut meshes = BTreeMap::new();
    let mut names: Vec<String> = Vec::new();
    for n in zip.file_names() {
        // An entry name that cannot be decoded makes the file damaged.
        let n = n.map_err(|e| FileError::Damaged(e.to_string()))?;
        if n.starts_with("meshes/") && n.ends_with(".cbor") {
            names.push(n.into_owned());
        }
    }
    for name in names {
        let raw = read_entry(&mut zip, &name)?;
        let mesh: PolyMesh =
            ciborium::from_reader(raw.as_slice()).map_err(|e| FileError::Damaged(e.to_string()))?;
        mesh.validate()
            .map_err(|e| FileError::Damaged(format!("{name}: {e}")))?;
        meshes.insert(name, Arc::new(mesh));
    }
    let raw = read_entry(&mut zip, "document.ron")?;
    let text = String::from_utf8(raw).map_err(|e| FileError::Damaged(e.to_string()))?;
    IN_MESHES.with(|m| *m.borrow_mut() = Some(meshes));
    let file = ron::Options::default().from_str::<DocumentFile>(&text);
    IN_MESHES.with(|m| *m.borrow_mut() = None);
    let mut file = file.map_err(|e| FileError::Damaged(e.to_string()))?;
    for step in &MIGRATIONS[manifest.format_version as usize..] {
        step(&mut file)?;
    }
    drop_soft_selection(&mut file);
    check_scales(&file)?;
    // A version 4 file whose section plane lacks its turn or depth is damaged.
    if file
        .base
        .section_planes
        .values()
        .any(|p| !(p.angles.is_finite() && p.depth > 0.0 && p.depth.is_finite()))
    {
        return Err(FileError::Damaged(
            "a section plane without its angles or depth".into(),
        ));
    }
    if !file.base.planes.contains_key(&file.base.active_plane) {
        return Err(FileError::Damaged("no active plane".into()));
    }
    let mut doc = Document::from_parts(file.base, file.timeline);
    doc.parametric = file.parametric;
    doc.set_issued_ids(file.issued_ids);
    doc.mark_saved();
    Ok(doc)
}

/// Writes bytes to `path` atomically: a temporary file in the same directory is written,
/// flushed to disk and renamed over the target.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), FileError> {
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir)?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "document.skl".into());
    let tmp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    let result = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        std::fs::rename(&tmp, path)?;
        if let Ok(d) = std::fs::File::open(dir) {
            let _ = d.sync_all();
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// Saves a document to a path (atomically).
pub fn save(doc: &Document, path: &Path, thumbnail: Option<&[u8]>) -> Result<(), FileError> {
    write_atomic(path, &to_bytes(doc, thumbnail)?)
}

/// Opens a document.
pub fn open(path: &Path) -> Result<Document, FileError> {
    from_bytes(&std::fs::read(path)?)
}

/// Upgrades a file to the current format version (`sketchlinux --migrate in [out]`); returns
/// the version the file had.
pub fn migrate(input: &Path, output: &Path) -> Result<u32, FileError> {
    let bytes = std::fs::read(input)?;
    let version = manifest(&bytes)?.format_version;
    let doc = from_bytes(&bytes)?;
    let thumbnail = zip::ZipArchive::new(Cursor::new(&bytes))
        .ok()
        .and_then(|mut z| read_entry(&mut z, "thumbnail.png").ok());
    save(&doc, output, thumbnail.as_deref())?;
    Ok(version)
}

/// Directory of autosaves: `$XDG_STATE_HOME/sketchlinux/autosave`; on Windows, without
/// `XDG_STATE_HOME`, `%LOCALAPPDATA%\sketchlinux\autosave`.
pub fn autosave_dir() -> PathBuf {
    autosave_dir_in(
        windows_fallback(std::env::var_os("XDG_STATE_HOME"), "LOCALAPPDATA"),
        std::env::var_os("HOME"),
    )
}

/// An XDG directory variable, or on Windows (where it is rarely set) the given known folder
/// variable, such as `LOCALAPPDATA` or `APPDATA`.
pub(crate) fn windows_fallback(
    xdg: Option<std::ffi::OsString>,
    windows_var: &str,
) -> Option<std::ffi::OsString> {
    let xdg = xdg.filter(|v| !v.is_empty());
    if cfg!(windows) {
        xdg.or_else(|| std::env::var_os(windows_var))
    } else {
        let _ = windows_var;
        xdg
    }
}

/// The autosave directory for the given `XDG_STATE_HOME` and `HOME` (an empty
/// `XDG_STATE_HOME` counts as unset); without either, the temporary directory.
fn autosave_dir_in(
    xdg_state_home: Option<std::ffi::OsString>,
    home: Option<std::ffi::OsString>,
) -> PathBuf {
    let state = xdg_state_home
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| home.map(|h| PathBuf::from(h).join(".local/state")))
        .unwrap_or_else(std::env::temp_dir);
    state.join("sketchlinux").join("autosave")
}

/// A key naming the autosave of one document of this process (stable while it is open).
pub fn autosave_key() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    format!(
        "{}-{nanos:x}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    )
}

/// Path of the autosave with a key.
pub fn autosave_path(key: &str) -> PathBuf {
    autosave_dir().join(format!("{key}.skl"))
}

/// Keys whose autosave was removed (saved, closed or discarded): a write of one of them that
/// was already on its way (autosaves are written off the UI thread) must not bring the file
/// back, or the next start would offer to recover work that was saved or thrown away.
/// Writes and removals take this lock, so they cannot interleave.
static RETIRED_KEYS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// Writes an autosave (atomically, so a crash during the write keeps the previous one).
/// Nothing is written for a key whose autosave was removed; returns whether it was written.
pub fn write_autosave(bytes: &[u8], key: &str) -> Result<bool, FileError> {
    write_autosave_in(&autosave_dir(), bytes, key)
}

fn write_autosave_in(dir: &Path, bytes: &[u8], key: &str) -> Result<bool, FileError> {
    let retired = RETIRED_KEYS.lock().unwrap_or_else(|e| e.into_inner());
    if retired.iter().any(|k| k == key) {
        return Ok(false);
    }
    write_atomic(&dir.join(format!("{key}.skl")), bytes)?;
    Ok(true)
}

/// Removes the autosave with a key (after a clean save or close) and retires the key, so a
/// write still on its way does not bring it back.
pub fn remove_autosave(key: &str) {
    remove_autosave_in(&autosave_dir(), key);
}

fn remove_autosave_in(dir: &Path, key: &str) {
    let mut retired = RETIRED_KEYS.lock().unwrap_or_else(|e| e.into_inner());
    let _ = std::fs::remove_file(dir.join(format!("{key}.skl")));
    retired.push(key.to_owned());
}

/// Removes autosaves the user chose to discard (or recovered); a file that is already gone
/// is no failure. Returns the ones that could not be removed, with the reason.
pub fn remove_autosaves(paths: &[PathBuf]) -> Vec<(PathBuf, std::io::Error)> {
    let _lock = RETIRED_KEYS.lock().unwrap_or_else(|e| e.into_inner());
    paths
        .iter()
        .filter_map(|p| match std::fs::remove_file(p) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Some((p.clone(), e)),
            _ => None,
        })
        .collect()
}

/// Id of the process that wrote an autosave (the first part of its key).
pub fn autosave_pid(path: &Path) -> Option<u32> {
    path.file_stem()?.to_str()?.split('-').next()?.parse().ok()
}

/// Whether a process with the id is running (Linux; elsewhere unknown, taken as not).
fn process_running(pid: u32) -> bool {
    cfg!(target_os = "linux") && Path::new(&format!("/proc/{pid}")).exists()
}

/// Autosaves left behind by a crash, newest first: not this process's own, and not those of
/// another SketchLinux window that is still open (it keeps writing them).
pub fn orphaned_autosaves() -> Vec<Autosave> {
    orphaned_in(&autosave_dir(), std::process::id(), process_running)
}

fn orphaned_in(dir: &Path, own: u32, running: impl Fn(u32) -> bool) -> Vec<Autosave> {
    autosaves_in(dir)
        .into_iter()
        .filter(|a| autosave_pid(&a.path).is_none_or(|pid| pid != own && !running(pid)))
        .collect()
}

/// An autosave found at start-up.
#[derive(Debug, Clone, PartialEq)]
pub struct Autosave {
    /// Its path.
    pub path: PathBuf,
    /// When it was written.
    pub modified: std::time::SystemTime,
}

/// Autosaves left behind by a crash, newest first.
pub fn autosaves() -> Vec<Autosave> {
    autosaves_in(&autosave_dir())
}

/// Autosaves in a directory, newest first.
pub fn autosaves_in(dir: &Path) -> Vec<Autosave> {
    let Ok(dir) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<Autosave> = dir
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "skl"))
        .filter_map(|e| {
            Some(Autosave {
                modified: e.metadata().ok()?.modified().ok()?,
                path: e.path(),
            })
        })
        .collect();
    out.sort_by_key(|a| std::cmp::Reverse(a.modified));
    out
}

#[cfg(test)]
mod checks;

#[cfg(test)]
mod tests {
    use glam::DVec3;

    use super::*;
    use crate::model::ElementRef;
    use crate::ops::Operation;
    use crate::selection::SetRecipe;

    fn sample() -> Document {
        let mut doc = Document::new();
        let leg = doc.fresh_id();
        doc.apply(Operation::AddBody {
            id: leg,
            name: "Leg".into(),
            mesh: Arc::new(PolyMesh::cuboid(DVec3::ZERO, DVec3::new(2.0, 2.0, 30.0))),
            parent: None,
        })
        .unwrap();
        let (def, inst) = (doc.fresh_id(), doc.fresh_id());
        doc.apply(Operation::MakeComponent {
            definition: def,
            instance: inst,
            name: "Leg".into(),
            members: vec![leg],
        })
        .unwrap();
        for i in 1..4 {
            let id = doc.fresh_id();
            doc.apply(Operation::PlaceInstance {
                id,
                definition: def,
                transform: glam::DAffine3::from_translation(DVec3::X * 20.0 * i as f64),
            })
            .unwrap();
        }
        let set = doc.fresh_id();
        doc.apply(Operation::CreateSet {
            id: set,
            name: "Small".into(),
            recipe: SetRecipe::Query {
                text: "face.area < 5 mm²".into(),
            },
        })
        .unwrap();
        doc.apply(Operation::Move {
            elements: vec![ElementRef::Object(inst)],
            delta: DVec3::Y * 3.5,
            via: Vec::new(),
        })
        .unwrap();
        let _unused = doc.fresh_id();
        doc
    }

    #[test]
    fn round_trip_keeps_the_state_and_stores_shared_meshes_once() {
        let doc = sample();
        let bytes = to_bytes(&doc, None).unwrap();
        if let Ok(dir) = std::env::var("SKL_DUMP") {
            std::fs::write(dir, &bytes).unwrap();
        }
        let back = from_bytes(&bytes).unwrap();
        assert_eq!(back.state_hash(), doc.state_hash());
        assert_eq!(back.timeline(), doc.timeline());
        assert_eq!(back.issued_ids(), doc.issued_ids());
        let zip = zip::ZipArchive::new(Cursor::new(&bytes)).unwrap();
        let meshes = zip
            .file_names()
            .filter(|n| n.as_ref().is_ok_and(|n| n.starts_with("meshes/")))
            .count();
        assert_eq!(meshes, 1);
        // Saving again gives the same bytes (stable output for version control).
        assert_eq!(to_bytes(&back, None).unwrap(), bytes);
    }

    #[test]
    fn version_0_files_get_the_default_scale() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../features/reference/files/v0-table.skl"
        );
        let bytes = std::fs::read(path).unwrap();
        assert_eq!(manifest(&bytes).unwrap().format_version, 0);
        let doc = from_bytes(&bytes).unwrap();
        let expected = sketch_core::default_scale(doc.state().unit);
        assert_eq!(doc.state().pov_scale, expected);
        assert!(doc.state().planes.values().all(|p| p.scale == expected));
    }

    #[test]
    fn newer_and_damaged_files_are_refused() {
        assert_eq!(from_bytes(b"hello").unwrap_err(), FileError::NotADocument);
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file("manifest.ron", zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"(format_version: 7, generator: \"SketchLinux 9\")")
            .unwrap();
        let bytes = zip.finish().unwrap().into_inner();
        assert_eq!(from_bytes(&bytes).unwrap_err(), FileError::Newer(7));
        let mut good = to_bytes(&sample(), None).unwrap();
        let n = good.len();
        good[n / 2] ^= 0xff;
        assert!(from_bytes(&good).is_err());
    }

    #[test]
    fn atomic_write_keeps_the_old_file_when_writing_fails() {
        let dir = std::env::temp_dir().join(format!("skl-atomic-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.skl");
        save(&sample(), &path, None).unwrap();
        let before = std::fs::read(&path).unwrap();
        // A directory where the temporary file should go makes the write fail.
        let blocker = dir.join(format!(".a.skl.{}.tmp", std::process::id()));
        std::fs::create_dir_all(blocker.join("x")).unwrap();
        assert!(save(&Document::new(), &path, None).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), before);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
