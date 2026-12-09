// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Documents on disk (ROADMAP §5.2): open, save and save as through the file chooser portal,
//! recent files, the unsaved-changes question, autosave (every two minutes and every 50 edits,
//! written off the UI thread) and recovery after a crash.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};
use sketch_doc::file;

use crate::viewport::Viewport;

type Tr = Rc<dyn Fn(&str) -> String>;

/// Media type of `.skl` documents.
pub const MIME: &str = "application/x-sketchlinux";

/// Edits between autosaves.
const AUTOSAVE_EDITS: u64 = 50;
/// Seconds between timed autosaves.
const AUTOSAVE_SECONDS: u32 = 120;

/// Open, save and autosave for the window.
#[derive(Clone)]
pub struct Files {
    window: adw::ApplicationWindow,
    vp: Viewport,
    toasts: adw::ToastOverlay,
    tr: Tr,
    /// Runs after a document was opened or saved (controls, panels, title).
    changed: Rc<dyn Fn()>,
    autosave_key: Rc<RefCell<String>>,
    autosaved: Rc<Cell<u64>>,
    /// Closing was confirmed; the next close request goes through.
    closing: Rc<Cell<bool>>,
}

/// Display name of a document path.
pub fn title_of(path: &Path) -> String {
    path.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

impl Files {
    pub fn new(
        window: &adw::ApplicationWindow,
        vp: &Viewport,
        toasts: &adw::ToastOverlay,
        tr: Tr,
        changed: Rc<dyn Fn()>,
    ) -> Self {
        Self {
            window: window.clone(),
            vp: vp.clone(),
            toasts: toasts.clone(),
            tr,
            changed,
            autosave_key: Rc::new(RefCell::new(file::autosave_key())),
            autosaved: Rc::default(),
            closing: Rc::default(),
        }
    }

    fn t(&self, s: &str) -> String {
        (self.tr)(s)
    }

    fn toast(&self, message: &str) {
        let toast = adw::Toast::builder().title(message).timeout(5).build();
        crate::a11y::toast(&self.toasts, toast, &self.t("Close"));
    }

    /// Opens a document from a path (no question about unsaved changes).
    pub fn open_path(&self, path: &Path) {
        if path
            .extension()
            .is_some_and(|e| !e.eq_ignore_ascii_case("skl"))
        {
            // Import of other formats arrives with M12.
            self.toast(&self.t("Only SketchLinux documents (.skl) can be opened for now"));
            return;
        }
        match file::open(path) {
            Ok(doc) => {
                self.forget_autosave();
                self.vp.state.borrow_mut().set_document(
                    doc,
                    &title_of(path),
                    Some(path.to_owned()),
                );
                add_recent(path);
                self.vp.refresh();
                self.vp.notify_document();
                (self.changed)();
            }
            Err(e) => self.toast(&self.t(e.message_id())),
        }
    }

    /// Asks for a file and opens it.
    pub fn open_dialog(&self) {
        let this = self.clone();
        self.confirm_discard(Box::new(move || {
            let dialog = gtk::FileDialog::builder()
                .title(this.t("Open"))
                .modal(true)
                .filters(&this.filters())
                .build();
            let that = this.clone();
            dialog.open(Some(&this.window), gio::Cancellable::NONE, move |r| {
                if let Some(path) = r.ok().and_then(|f| f.path()) {
                    that.open_path(&path);
                }
            });
        }));
    }

    fn filters(&self) -> gio::ListStore {
        let filter = gtk::FileFilter::new();
        filter.set_name(Some(&self.t("SketchLinux documents")));
        filter.add_mime_type(MIME);
        filter.add_suffix("skl");
        let store = gio::ListStore::new::<gtk::FileFilter>();
        store.append(&filter);
        store
    }

    /// Saves to the document's path, or asks for one; `then` runs after a successful save.
    pub fn save(&self, then: Option<Box<dyn FnOnce()>>) {
        let path = self.vp.state.borrow().path.clone();
        match path {
            Some(path) => {
                if self.write(&path)
                    && let Some(then) = then
                {
                    then();
                }
            }
            None => self.save_as(then),
        }
    }

    /// Asks for a path and saves there.
    pub fn save_as(&self, then: Option<Box<dyn FnOnce()>>) {
        let name = {
            let st = self.vp.state.borrow();
            if st.name.is_empty() {
                self.t("Untitled")
            } else {
                st.name.clone()
            }
        };
        let dialog = gtk::FileDialog::builder()
            .title(self.t("Save As"))
            .modal(true)
            .initial_name(format!("{name}.skl"))
            .filters(&self.filters())
            .build();
        let this = self.clone();
        let then = RefCell::new(then);
        dialog.save(Some(&self.window), gio::Cancellable::NONE, move |r| {
            let Some(mut path) = r.ok().and_then(|f| f.path()) else {
                return;
            };
            if path.extension().is_none() {
                path.set_extension("skl");
            }
            if this.write(&path) {
                {
                    let mut st = this.vp.state.borrow_mut();
                    st.name = title_of(&path);
                    st.path = Some(path);
                }
                this.vp.refresh();
                (this.changed)();
                if let Some(then) = then.borrow_mut().take() {
                    then();
                }
            }
        });
    }

    /// Asks for a path and exports the document to a MuJoCo model (MJCF) there, with its
    /// meshes as STL files in the model's mesh folder next to it.
    pub fn export_mjcf(&self) {
        let name = {
            let st = self.vp.state.borrow();
            if st.name.is_empty() {
                self.t("Untitled")
            } else {
                st.name.clone()
            }
        };
        let filter = gtk::FileFilter::new();
        filter.set_name(Some(&self.t("MuJoCo models (MJCF)")));
        filter.add_suffix("xml");
        let filters = gio::ListStore::new::<gtk::FileFilter>();
        filters.append(&filter);
        let dialog = gtk::FileDialog::builder()
            .title(self.t("Export to MuJoCo"))
            .modal(true)
            .initial_name(format!("{name}.xml"))
            .filters(&filters)
            .build();
        let this = self.clone();
        dialog.save(Some(&self.window), gio::Cancellable::NONE, move |r| {
            let Some(mut path) = r.ok().and_then(|f| f.path()) else {
                return;
            };
            if path.extension().is_none() {
                path.set_extension("xml");
            }
            let out = {
                let st = this.vp.state.borrow();
                sketch_doc::mjcf::export(st.doc.state(), &sketch_doc::mjcf::model_name(&path))
            };
            let message = match out {
                Err(e) => this.t(e.message_id()),
                Ok(out) => match out.write(&path) {
                    Ok(_) => format!("{} {}", this.t("Exported"), title_of(&path)),
                    Err(_) => this.t("The file cannot be read or written"),
                },
            };
            this.toast(&message);
        });
    }

    /// Writes the document; reports failure in a toast.
    fn write(&self, path: &Path) -> bool {
        let result = {
            let st = self.vp.state.borrow();
            file::save(&st.doc, path, None)
        };
        match result {
            Ok(()) => {
                self.vp.state.borrow_mut().doc.mark_saved();
                add_recent(path);
                self.forget_autosave();
                self.vp.refresh();
                self.toast(&format!("{} {}", self.t("Saved"), title_of(path)));
                true
            }
            Err(e) => {
                self.toast(&self.t(e.message_id()));
                false
            }
        }
    }

    /// Runs `then` when there are no unsaved changes, or after the user chose to save or
    /// discard them.
    pub fn confirm_discard(&self, then: Box<dyn FnOnce()>) {
        if !self.vp.state.borrow().doc.is_dirty() {
            then();
            return;
        }
        let name = {
            let st = self.vp.state.borrow();
            if st.name.is_empty() {
                self.t("Untitled")
            } else {
                st.name.clone()
            }
        };
        let dialog = adw::AlertDialog::builder()
            .heading(self.t("Save changes?"))
            .body(format!(
                "{} “{name}”. {}",
                self.t("There are unsaved changes in"),
                self.t("Changes that are not saved will be lost.")
            ))
            .default_response("save")
            .close_response("cancel")
            .build();
        dialog.add_responses(&[
            ("cancel", &self.t("Cancel")),
            ("discard", &self.t("Discard")),
            ("save", &self.t("Save")),
        ]);
        dialog.set_response_appearance("discard", adw::ResponseAppearance::Destructive);
        dialog.set_response_appearance("save", adw::ResponseAppearance::Suggested);
        let this = self.clone();
        let then = RefCell::new(Some(then));
        dialog.connect_response(None, move |_, response| {
            let Some(then) = then.borrow_mut().take() else {
                return;
            };
            match response {
                "discard" => then(),
                "save" => this.save(Some(then)),
                _ => {}
            }
        });
        dialog.present(Some(&self.window));
    }

    /// Asks about unsaved changes before the window closes.
    pub fn connect_close(&self) {
        let this = self.clone();
        self.window.connect_close_request(move |win| {
            if this.closing.get() || !this.vp.state.borrow().doc.is_dirty() {
                this.forget_autosave();
                return glib::Propagation::Proceed;
            }
            let (that, win) = (this.clone(), win.clone());
            this.confirm_discard(Box::new(move || {
                that.closing.set(true);
                win.close();
            }));
            glib::Propagation::Stop
        });
    }

    /// Starts timed autosaves and autosaves after every `AUTOSAVE_EDITS` edits.
    pub fn start_autosave(&self) {
        let this = self.clone();
        glib::timeout_add_seconds_local(AUTOSAVE_SECONDS, move || {
            this.autosave();
            glib::ControlFlow::Continue
        });
        let this = self.clone();
        self.vp.connect_document(move || {
            let rev = this.vp.state.borrow().doc.model_revision();
            if rev >= this.autosaved.get() + AUTOSAVE_EDITS {
                this.autosave();
            }
        });
    }

    /// Writes an autosave of unsaved changes. The document is serialised here; the write
    /// happens on a worker thread.
    pub fn autosave(&self) {
        let (bytes, rev) = {
            let st = self.vp.state.borrow();
            let rev = st.doc.model_revision();
            if !st.doc.is_dirty() || rev == self.autosaved.get() {
                return;
            }
            (file::to_bytes(&st.doc, None), rev)
        };
        self.autosaved.set(rev);
        let key = self.autosave_key.borrow().clone();
        match bytes {
            Ok(bytes) => {
                std::thread::spawn(move || {
                    // Not written when the document was saved, closed or discarded meanwhile.
                    if let Err(e) = file::write_autosave(&bytes, &key) {
                        eprintln!("autosave failed: {e}");
                    }
                });
            }
            Err(e) => eprintln!("autosave failed: {e}"),
        }
    }

    /// Removes this document's autosave and starts a new key for the next document.
    fn forget_autosave(&self) {
        file::remove_autosave(&self.autosave_key.borrow());
        *self.autosave_key.borrow_mut() = file::autosave_key();
        self.autosaved
            .set(self.vp.state.borrow().doc.model_revision());
    }

    /// Offers to recover autosaves left by a crash (called once at start-up).
    pub fn offer_recovery(&self) {
        // Not this window's own autosave, nor those of another window that is still open.
        let found: Vec<PathBuf> = file::orphaned_autosaves()
            .into_iter()
            .map(|a| a.path)
            .collect();
        let Some(newest) = found.first().cloned() else {
            return;
        };
        let dialog = adw::AlertDialog::builder()
            .heading(self.t("Recover unsaved work?"))
            .body(self.t(
                "SketchLinux did not close properly. The last autosave of your work can be recovered.",
            ))
            .default_response("recover")
            .close_response("later")
            .build();
        dialog.add_responses(&[
            ("discard", &self.t("Discard")),
            ("later", &self.t("Not now")),
            ("recover", &self.t("Recover")),
        ]);
        dialog.set_response_appearance("discard", adw::ResponseAppearance::Destructive);
        dialog.set_response_appearance("recover", adw::ResponseAppearance::Suggested);
        let this = self.clone();
        dialog.connect_response(None, move |_, response| match response {
            "recover" => match file::open(&newest) {
                Ok(mut doc) => {
                    doc.mark_unsaved();
                    this.vp
                        .state
                        .borrow_mut()
                        .set_document(doc, &this.t("Recovered"), None);
                    this.discard_autosaves(std::slice::from_ref(&newest));
                    this.autosaved.set(0);
                    this.vp.refresh();
                    this.vp.notify_document();
                    (this.changed)();
                }
                Err(e) => this.toast(&this.t(e.message_id())),
            },
            "discard" => this.discard_autosaves(&found),
            _ => {}
        });
        dialog.present(Some(&self.window));
    }

    /// Removes autosaves the user recovered or discarded; one that cannot be removed is
    /// reported, since it would be offered again at the next start.
    fn discard_autosaves(&self, paths: &[PathBuf]) {
        for (path, e) in file::remove_autosaves(paths) {
            eprintln!("cannot remove the autosave {}: {e}", path.display());
            self.toast(&format!(
                "{} {}",
                self.t("The autosave could not be removed:"),
                path.display()
            ));
        }
    }

    /// Opens files dropped on the window.
    pub fn connect_drop(&self, target: &impl IsA<gtk::Widget>) {
        let drop = gtk::DropTarget::new(gdk_file_list(), gtk::gdk::DragAction::COPY);
        let this = self.clone();
        drop.connect_drop(move |_, value, _, _| {
            let Ok(list) = value.get::<gtk::gdk::FileList>() else {
                return false;
            };
            let Some(path) = list.files().first().and_then(|f| f.path()) else {
                return false;
            };
            let that = this.clone();
            this.confirm_discard(Box::new(move || that.open_path(&path)));
            true
        });
        target.add_controller(drop);
    }
}

fn gdk_file_list() -> glib::Type {
    gtk::gdk::FileList::static_type()
}

fn add_recent(path: &Path) {
    let uri = gio::File::for_path(path).uri();
    let data = gtk::RecentData::new(
        None,
        None,
        MIME,
        "sketchlinux",
        "sketchlinux %u",
        &[],
        false,
    );
    gtk::RecentManager::default().add_full(&uri, &data);
}

/// Recently used SketchLinux documents that still exist, newest first.
pub fn recent_files(limit: usize) -> Vec<PathBuf> {
    let mut items: Vec<_> = gtk::RecentManager::default()
        .items()
        .into_iter()
        .filter(|i| i.mime_type() == MIME || i.uri().ends_with(".skl"))
        .filter(|i| i.exists())
        .collect();
    items.sort_by_key(|i| std::cmp::Reverse(i.modified().to_unix()));
    items
        .into_iter()
        .filter_map(|i| gio::File::for_uri(&i.uri()).path())
        .take(limit)
        .collect()
}

/// `sketchlinux --migrate in.skl [out.skl]`: upgrades a document to the current format.
pub fn migrate_cli(args: &[String]) -> std::process::ExitCode {
    let paths: Vec<&String> = args
        .iter()
        .skip_while(|a| *a != "--migrate")
        .skip(1)
        .filter(|a| !a.starts_with("--"))
        .collect();
    let Some(input) = paths.first() else {
        eprintln!("usage: sketchlinux --migrate IN.skl [OUT.skl]");
        return std::process::ExitCode::from(2);
    };
    let output = paths
        .get(1)
        .map_or_else(|| PathBuf::from(input), PathBuf::from);
    match file::migrate(Path::new(input), &output) {
        Ok(from) => {
            println!(
                "{} → {} (format {from} → {})",
                input,
                output.display(),
                file::FORMAT_VERSION
            );
            std::process::ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            std::process::ExitCode::FAILURE
        }
    }
}
