// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The component library panel (ROADMAP §7 M2): the bundled CC BY-SA parts and the user's
//! folders of `.skl` files, with search and categories. A part is inserted by dragging it
//! into the 3D view (it stands on the active plane where it is dropped) or by activating its
//! row (at the active plane's origin).

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, gio, glib};
use sketch_doc::library::{self, LibraryItem};

use crate::panels::Changed;
use crate::settings::Settings;
use crate::viewport::Viewport;

type Tr = Rc<dyn Fn(&str) -> String>;

/// Text carried by a drag from the library: this prefix and the item's id.
const DRAG_PREFIX: &str = "sketchlinux-library:";

/// The library side-panel tab.
#[derive(Clone)]
pub struct LibraryPanel {
    pub widget: gtk::Box,
    list: gtk::ListBox,
    search: gtk::SearchEntry,
    category: gtk::DropDown,
    count: gtk::Label,
    folders_box: gtk::Box,
    items: Rc<RefCell<Vec<LibraryItem>>>,
    shown: Rc<RefCell<Vec<LibraryItem>>>,
    settings: Rc<RefCell<Settings>>,
    vp: Viewport,
    tr: Tr,
    changed: Changed,
    error: Rc<dyn Fn(String)>,
}

impl LibraryPanel {
    pub fn new(
        vp: &Viewport,
        tr: Tr,
        settings: Rc<RefCell<Settings>>,
        changed: Changed,
        error: Rc<dyn Fn(String)>,
    ) -> Self {
        let t = |s: &str| tr(s);
        let search = gtk::SearchEntry::builder()
            .placeholder_text(t("Find a part"))
            .margin_start(8)
            .margin_end(8)
            .margin_top(8)
            .build();
        search.update_property(&[gtk::accessible::Property::Label(&t("Find a part"))]);
        let mut labels = vec![t("All categories")];
        labels.extend(library::CATEGORIES.iter().map(|(_, l)| t(l)));
        labels.push(t("Your folders"));
        let label_refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        let category = gtk::DropDown::from_strings(&label_refs);
        category.set_margin_start(8);
        category.set_margin_end(8);
        category.set_tooltip_text(Some(&t("Category")));
        category.update_property(&[gtk::accessible::Property::Label(&t("Category"))]);
        let list = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::Single)
            .css_classes(["navigation-sidebar"])
            .build();
        list.update_property(&[gtk::accessible::Property::Label(&t("Component library"))]);
        let scroll = gtk::ScrolledWindow::builder()
            .child(&list)
            .vexpand(true)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build();
        let count = gtk::Label::builder()
            .xalign(0.0)
            .margin_start(12)
            .css_classes(["dim-label", "caption"])
            .build();
        let insert = gtk::Button::builder()
            .label(t("Insert"))
            .tooltip_text(t(
                "Insert the chosen part at the origin of the active plane",
            ))
            .css_classes(["suggested-action"])
            .build();
        let add_folder = gtk::Button::builder()
            .label(t("Add folder…"))
            .tooltip_text(t("Add a folder of .skl files to the library"))
            .build();
        let folders_box = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(6)
            .margin_start(12)
            .margin_end(12)
            .margin_top(12)
            .margin_bottom(12)
            .build();
        let folders = gtk::MenuButton::builder()
            .icon_name("folder-symbolic")
            .tooltip_text(t("Library folders"))
            .popover(&gtk::Popover::builder().child(&folders_box).build())
            .build();
        folders.update_property(&[gtk::accessible::Property::Label(&t("Library folders"))]);
        let buttons = gtk::Box::builder()
            .spacing(6)
            .margin_start(8)
            .margin_end(8)
            .build();
        buttons.append(&insert);
        buttons.append(&add_folder);
        buttons.append(&folders);
        let hint = gtk::Label::builder()
            .label(t(
                "Drag a part into the 3D view to stand it on the active plane, or press Enter to insert it at the plane's origin",
            ))
            .wrap(true)
            .xalign(0.0)
            .margin_start(12)
            .margin_end(12)
            .margin_bottom(8)
            .css_classes(["dim-label", "caption"])
            .build();
        let widget = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(6)
            .build();
        widget.append(&search);
        widget.append(&category);
        widget.append(&scroll);
        widget.append(&count);
        widget.append(&buttons);
        widget.append(&hint);
        let panel = Self {
            widget,
            list,
            search,
            category,
            count,
            folders_box,
            items: Rc::default(),
            shown: Rc::default(),
            settings,
            vp: vp.clone(),
            tr,
            changed,
            error,
        };
        panel.connect(&insert, &add_folder, &folders);
        panel.reload();
        panel
    }

    fn connect(&self, insert: &gtk::Button, add_folder: &gtk::Button, folders: &gtk::MenuButton) {
        let this = self.clone();
        self.search.connect_search_changed(move |_| this.update());
        let this = self.clone();
        self.category
            .connect_selected_notify(move |_| this.update());
        let this = self.clone();
        self.list.connect_row_activated(move |_, row| {
            let item = this.shown.borrow().get(row.index() as usize).cloned();
            if let Some(item) = item {
                this.insert(&item, None);
            }
        });
        let this = self.clone();
        insert.connect_clicked(move |_| {
            let item = this
                .list
                .selected_row()
                .and_then(|r| this.shown.borrow().get(r.index() as usize).cloned());
            match item {
                Some(item) => this.insert(&item, None),
                None => (this.error)((this.tr)("Choose a part to insert")),
            }
        });
        let this = self.clone();
        add_folder.connect_clicked(move |_| this.choose_folder());
        let this = self.clone();
        folders.connect_active_notify(move |b| {
            if b.is_active() {
                this.fill_folders();
            }
        });
    }

    /// Every library folder: the default ones and those the user added.
    fn folders(&self) -> Vec<PathBuf> {
        let mut out = library::default_folders();
        for f in &self.settings.borrow().library_folders {
            if !out.contains(f) {
                out.push(f.clone());
            }
        }
        out
    }

    /// Scans the library again (after a folder was added or removed).
    pub fn reload(&self) {
        *self.items.borrow_mut() = library::items(&self.folders());
        self.update();
    }

    /// Rebuilds the rows for the search text and the chosen category.
    fn update(&self) {
        let tr = self.tr.clone();
        let translate = |s: &str| tr(s);
        let items = self.items.borrow();
        let selected = self.category.selected() as usize;
        let keys: Vec<&str> = library::CATEGORIES.iter().map(|(k, _)| *k).collect();
        let mut shown: Vec<LibraryItem> = library::search(&items, &self.search.text(), &translate)
            .into_iter()
            .filter(|i| match selected {
                0 => true,
                n if n <= keys.len() => i.category == keys[n - 1],
                _ => matches!(i.source, library::Source::File(_)),
            })
            .cloned()
            .collect();
        // In category order, then by name in the interface language.
        shown.sort_by_cached_key(|i| {
            let rank = keys
                .iter()
                .position(|k| *k == i.category)
                .unwrap_or(keys.len());
            (rank, library::sort_key(&translate(&i.name)))
        });
        while let Some(row) = self.list.row_at_index(0) {
            self.list.remove(&row);
        }
        for item in &shown {
            self.list.append(&self.row(item));
        }
        self.count
            .set_label(&(self.tr)("{n} parts").replace("{n}", &shown.len().to_string()));
        *self.shown.borrow_mut() = shown;
    }

    /// One row: the part's name and category; it can be dragged into the 3D view.
    fn row(&self, item: &LibraryItem) -> gtk::ListBoxRow {
        let name = (self.tr)(&item.name);
        let category = match item.source {
            library::Source::Bundled => (self.tr)(&library::category_label(&item.category)),
            library::Source::File(_) => format!(
                "{} · {}",
                (self.tr)(&library::category_label(&item.category)),
                (self.tr)("Your folders")
            ),
        };
        let texts = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .build();
        texts.append(&gtk::Label::builder().label(&name).xalign(0.0).build());
        texts.append(
            &gtk::Label::builder()
                .label(&category)
                .xalign(0.0)
                .css_classes(["dim-label", "caption"])
                .build(),
        );
        let content = gtk::Box::builder().spacing(8).build();
        content.append(&gtk::Image::from_icon_name("package-x-generic-symbolic"));
        content.append(&texts);
        let row = gtk::ListBoxRow::builder()
            .child(&content)
            .tooltip_text(format!("{name} — {category}"))
            .build();
        row.update_property(&[gtk::accessible::Property::Label(&name)]);
        let drag = gtk::DragSource::builder()
            .actions(gdk::DragAction::COPY)
            .build();
        let id = item.id.clone();
        drag.connect_prepare(move |_, _, _| {
            Some(gdk::ContentProvider::for_value(
                &format!("{DRAG_PREFIX}{id}").to_value(),
            ))
        });
        drag.connect_drag_begin(move |source, _| {
            let icon = gtk::IconTheme::for_display(&gdk::Display::default().expect("a display"))
                .lookup_icon(
                    "package-x-generic-symbolic",
                    &[],
                    32,
                    1,
                    gtk::TextDirection::None,
                    gtk::IconLookupFlags::empty(),
                );
            source.set_icon(Some(&icon), 16, 16);
        });
        row.add_controller(drag);
        row
    }

    /// Inserts a part at `at` (default: the active plane's origin) and reports errors.
    fn insert(&self, item: &LibraryItem, at: Option<glam::DVec3>) {
        let name = (self.tr)(&item.name);
        let result = self.vp.state.borrow_mut().insert_library(item, at, &name);
        match result {
            Ok(_) => {
                self.vp.refresh();
                (self.changed)();
            }
            Err(message) => (self.error)((self.tr)(message)),
        }
    }

    /// Inserts parts dragged from the library into `target` (the 3D view) where they drop.
    /// Text that is not a library drag is refused, so dropped files still open documents.
    pub fn connect_drop(&self, target: &impl IsA<gtk::Widget>) {
        let drop = gtk::DropTarget::new(glib::Type::STRING, gdk::DragAction::COPY);
        drop.connect_accept(|_, drop| {
            let formats = drop.formats();
            formats.contains_type(glib::Type::STRING)
                && !formats.contains_type(gdk::FileList::static_type())
        });
        let this = self.clone();
        drop.connect_drop(move |_, value, x, y| {
            let Some(id) = value
                .get::<String>()
                .ok()
                .and_then(|s| s.strip_prefix(DRAG_PREFIX).map(str::to_owned))
            else {
                return false;
            };
            let item = library::find(&this.items.borrow(), &id).cloned();
            let Some(item) = item else {
                (this.error)((this.tr)(library::LibraryError::NoSuchItem.message_id()));
                return false;
            };
            let at = this.vp.state.borrow_mut().point_at(x, y);
            this.insert(&item, at);
            true
        });
        target.add_controller(drop);
    }

    /// Asks for a folder of `.skl` files and adds it to the library.
    fn choose_folder(&self) {
        let dialog = gtk::FileDialog::builder()
            .title((self.tr)("Add a library folder"))
            .modal(true)
            .build();
        let window = self.widget.root().and_downcast::<gtk::Window>();
        let this = self.clone();
        dialog.select_folder(window.as_ref(), None::<&gio::Cancellable>, move |r| {
            if let Some(path) = r.ok().and_then(|f| f.path()) {
                this.add_folder(path);
            }
        });
    }

    /// Adds a folder, remembers it in the settings and shows its parts.
    pub fn add_folder(&self, path: PathBuf) {
        {
            let mut s = self.settings.borrow_mut();
            if !s.library_folders.contains(&path) {
                s.library_folders.push(path);
            }
            s.save();
        }
        self.reload();
    }

    /// The folder popover: every folder, with a button to remove the ones the user added.
    fn fill_folders(&self) {
        while let Some(child) = self.folders_box.first_child() {
            self.folders_box.remove(&child);
        }
        self.folders_box.append(
            &gtk::Label::builder()
                .label((self.tr)("Library folders"))
                .xalign(0.0)
                .css_classes(["heading"])
                .build(),
        );
        let added = self.settings.borrow().library_folders.clone();
        for folder in self.folders() {
            let line = gtk::Box::builder().spacing(6).build();
            line.append(
                &gtk::Label::builder()
                    .label(folder.display().to_string())
                    .xalign(0.0)
                    .hexpand(true)
                    .ellipsize(gtk::pango::EllipsizeMode::Start)
                    .max_width_chars(36)
                    .build(),
            );
            if added.contains(&folder) {
                let remove = gtk::Button::builder()
                    .icon_name("list-remove-symbolic")
                    .tooltip_text((self.tr)("Remove the folder from the library"))
                    .css_classes(["flat"])
                    .build();
                remove.update_property(&[gtk::accessible::Property::Label(&(self.tr)(
                    "Remove the folder from the library",
                ))]);
                let this = self.clone();
                remove.connect_clicked(move |_| {
                    {
                        let mut s = this.settings.borrow_mut();
                        s.library_folders.retain(|f| *f != folder);
                        s.save();
                    }
                    this.reload();
                    this.fill_folders();
                });
                line.append(&remove);
            }
            self.folders_box.append(&line);
        }
    }
}
