// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Side-panel tabs and the timeline strip (ROADMAP §5.3): the outliner (a tree of the
//! document, selection synchronised both ways), the selection history (steps can be
//! disabled; the selection is recomputed) and the Fusion-style timeline along the bottom.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, glib};
use sketch_doc::{ElementRef, Id, Kind, ObjectKind, Operation, Operator, PickMethod};

use crate::viewport::Viewport;

type Tr = Rc<dyn Fn(&str) -> String>;

/// A timeline menu entry.
type FeatureAction = Box<dyn Fn(&TimelineStrip)>;

/// Runs after a panel changed the document (sync controls, refresh, notify).
pub type Changed = Rc<dyn Fn()>;

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Vertex => "Vertex",
        Kind::Edge => "Edge",
        Kind::Face => "Face",
        Kind::Body => "Body",
        Kind::Group => "Group",
        Kind::Instance => "Component instance",
        Kind::Plane => "Plane",
        Kind::Tag => "Tag",
        Kind::SelectionSet => "Selection set",
        Kind::Feature => "Feature",
    }
}

/// English label of a pick method's script name (translated by the caller).
fn method_label(name: &str) -> &'static str {
    match name {
        "all" => "All",
        "none" => "None",
        "invert" => "Invert",
        "connected" => "Connected",
        "grow" => "Grow",
        "shrink" => "Shrink",
        "loop" => "Edge loop",
        "ring" => "Edge ring",
        "angle" => "Within an angle",
        "similar" => "Similar",
        "query" => "Query",
        "set" => "Selection set",
        "click" => "Click",
        "window" => "Window",
        "crossing" => "Crossing",
        "lasso" => "Lasso",
        "touch" => "Touch",
        "paint" => "Paint",
        "outliner" => "Outliner",
        _ => "Script",
    }
}

/// English label of an operator.
fn operator_label(op: Operator) -> &'static str {
    match op {
        Operator::Replace => "Replace",
        Operator::Add => "Add",
        Operator::Subtract => "Subtract",
        Operator::Toggle => "Toggle",
        Operator::Intersect => "Intersect",
    }
}

/// The outliner: groups, components, bodies, planes, tags and selection sets.
#[derive(Clone)]
pub struct Outliner {
    pub widget: gtk::Box,
    list: gtk::ListBox,
    search: gtk::SearchEntry,
    rows: Rc<RefCell<Vec<(gtk::ListBoxRow, ElementRef)>>>,
    /// Rows of the section planes, which are not selectable elements.
    section_rows: Rc<RefCell<Vec<(gtk::ListBoxRow, Id)>>>,
    vp: Viewport,
    tr: Tr,
    changed: Changed,
    updating: Rc<std::cell::Cell<bool>>,
    /// Groups whose contents are shown (the arrow left of their row points down).
    expanded: Rc<RefCell<BTreeSet<Id>>>,
    /// What the rows show, so that they are rebuilt only when it changes: rebuilding them
    /// while one is clicked lost the click and made the chosen row flicker.
    shown: Rc<RefCell<String>>,
}

/// One row of the outliner: indent, element, title, subtitle, and for a group whether it is
/// expanded.
type OutlineItem = (usize, ElementRef, String, String, Option<bool>);

impl Outliner {
    pub fn new(vp: &Viewport, tr: Tr, changed: Changed) -> Self {
        let t = |s: &str| tr(s);
        let search = gtk::SearchEntry::builder()
            .placeholder_text(t("Find in the document"))
            .margin_start(8)
            .margin_end(8)
            .margin_top(8)
            .build();
        search.update_property(&[gtk::accessible::Property::Label(&t("Find in the document"))]);
        // A click selects the row; Enter or a double click activates it (opens a group or
        // instance, makes a plane active). Activating on a single click opened every group
        // and instance clicked, so the rows could not be selected one after another.
        let list = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::Multiple)
            .activate_on_single_click(false)
            .css_classes(["navigation-sidebar"])
            .build();
        list.update_property(&[gtk::accessible::Property::Label(&t("Outliner"))]);
        let scroll = gtk::ScrolledWindow::builder()
            .child(&list)
            .vexpand(true)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build();
        let hint = gtk::Label::builder()
            .label(t("F2 renames, Space shows or hides a tag or switches a section plane, Delete deletes"))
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
        widget.append(&scroll);
        widget.append(&hint);
        let o = Self {
            widget,
            list,
            search,
            rows: Rc::default(),
            section_rows: Rc::default(),
            vp: vp.clone(),
            tr,
            changed,
            updating: Rc::default(),
            expanded: Rc::default(),
            shown: Rc::default(),
        };
        o.connect();
        o
    }

    fn connect(&self) {
        let this = self.clone();
        self.search.connect_search_changed(move |_| this.update());
        // Outliner → viewport: the rows chosen become the selection.
        let this = self.clone();
        self.list.connect_selected_rows_changed(move |list| {
            if this.updating.get() {
                return;
            }
            // A section plane's row switches the plane on or off (on activation) and is no
            // element: choosing it keeps the selection as it is.
            let sections = this.section_rows.borrow();
            if list
                .selected_rows()
                .iter()
                .any(|r| sections.iter().any(|(s, _)| s == r))
            {
                return;
            }
            drop(sections);
            // One click on a plane makes it the active plane; on a selection set, selects
            // what the set holds — so the rows can be clicked from one to the next.
            let single = match list.selected_rows().as_slice() {
                [row] => this
                    .rows
                    .borrow()
                    .iter()
                    .find(|(r, _)| r == row)
                    .map(|(_, e)| *e),
                _ => None,
            };
            match single {
                Some(ElementRef::Plane(plane)) => {
                    if this.vp.state.borrow().doc.state().active_plane != plane {
                        this.edit(Operation::SetActivePlane { plane });
                        this.vp.announce_plane();
                    }
                    return;
                }
                Some(ElementRef::Set(set)) => {
                    let elements = {
                        let st = this.vp.state.borrow();
                        sketch_doc::selection::set_elements(st.doc.state(), set)
                    };
                    if let Ok(elements) = elements {
                        this.vp.state.borrow_mut().select(
                            PickMethod::Elements {
                                elements: elements.into_iter().collect(),
                                how: "outliner".into(),
                            },
                            Some(Operator::Replace),
                        );
                        this.vp.refresh();
                        let changed = this.changed.clone();
                        glib::idle_add_local_once(move || changed());
                    }
                    return;
                }
                _ => {}
            }
            let chosen: Vec<ElementRef> = this
                .rows
                .borrow()
                .iter()
                .filter(|(r, _)| r.is_selected())
                .map(|(_, e)| *e)
                .filter(|e| matches!(e, ElementRef::Object(_)))
                .collect();
            let current: Vec<ElementRef> = this
                .vp
                .state
                .borrow()
                .doc
                .selection
                .items()
                .iter()
                .copied()
                .collect();
            if chosen == current || list.selected_rows().is_empty() && current.is_empty() {
                return;
            }
            this.vp.state.borrow_mut().select(
                PickMethod::Elements {
                    elements: chosen,
                    how: "outliner".into(),
                },
                Some(Operator::Replace),
            );
            this.vp.refresh();
            // Rebuild the rows after this signal handler returns.
            let changed = this.changed.clone();
            glib::idle_add_local_once(move || changed());
        });
        // Activating a plane's row (Enter or a double click) makes it the active plane.
        let this = self.clone();
        self.list.connect_row_activated(move |_, row| {
            let plane =
                this.rows
                    .borrow()
                    .iter()
                    .find(|(r, _)| r == row)
                    .and_then(|(_, e)| match e {
                        ElementRef::Plane(id) => Some(*id),
                        _ => None,
                    });
            if let Some(plane) = plane {
                this.edit(Operation::SetActivePlane { plane });
                this.vp.refresh();
                this.vp.announce_plane();
            }
            // A group's or instance's row opens it to edit it in place (ROADMAP §7 M3.12).
            let object =
                this.rows
                    .borrow()
                    .iter()
                    .find(|(r, _)| r == row)
                    .and_then(|(_, e)| match e {
                        ElementRef::Object(id) => Some(*id),
                        _ => None,
                    });
            if let Some(id) = object
                && this
                    .vp
                    .state
                    .borrow()
                    .doc
                    .state()
                    .container_of(id)
                    .is_some()
                && this.vp.open_editing(id).is_ok()
            {
                let changed = this.changed.clone();
                glib::idle_add_local_once(move || changed());
            }
            // A section plane's row switches it on or off.
            let section = this
                .section_rows
                .borrow()
                .iter()
                .find(|(r, _)| r == row)
                .map(|(_, id)| *id);
            if let Some(id) = section {
                this.toggle_section_plane(id);
            }
        });
        let keys = gtk::EventControllerKey::new();
        let this = self.clone();
        keys.connect_key_pressed(move |_, key, _, _| {
            let focused = this
                .rows
                .borrow()
                .iter()
                .find(|(r, _)| r.has_focus())
                .map(|(_, e)| *e);
            let section = this
                .section_rows
                .borrow()
                .iter()
                .find(|(r, _)| r.has_focus())
                .map(|(_, id)| *id);
            if let Some(plane) = section {
                return match key {
                    gdk::Key::space => {
                        this.toggle_section_plane(plane);
                        glib::Propagation::Stop
                    }
                    gdk::Key::Delete => {
                        this.edit(Operation::RemoveSectionPlane { plane });
                        this.vp.refresh();
                        glib::Propagation::Stop
                    }
                    _ => glib::Propagation::Proceed,
                };
            }
            let Some(e) = focused else {
                return glib::Propagation::Proceed;
            };
            match key {
                // Right opens a group's contents, Left closes them.
                gdk::Key::Right | gdk::Key::Left => match e {
                    ElementRef::Object(id) if this.is_group(id) => {
                        this.set_expanded(id, key == gdk::Key::Right);
                        glib::Propagation::Stop
                    }
                    _ => glib::Propagation::Proceed,
                },
                gdk::Key::F2 => {
                    this.rename(e);
                    glib::Propagation::Stop
                }
                gdk::Key::space => {
                    if let ElementRef::Tag(tag) = e {
                        let visible = this
                            .vp
                            .state
                            .borrow()
                            .doc
                            .state()
                            .tags
                            .get(&tag)
                            .is_some_and(|t| t.visible);
                        this.edit(Operation::SetTagVisible {
                            tag,
                            visible: !visible,
                        });
                        glib::Propagation::Stop
                    } else {
                        glib::Propagation::Proceed
                    }
                }
                gdk::Key::Delete => {
                    // Objects and named planes; the floor plan always stays.
                    let deletable = match e {
                        ElementRef::Object(_) => true,
                        ElementRef::Plane(id) => id != sketch_doc::FLOOR_PLAN,
                        _ => false,
                    };
                    if deletable {
                        this.edit(Operation::Delete { elements: vec![e] });
                    }
                    glib::Propagation::Stop
                }
                _ => glib::Propagation::Proceed,
            }
        });
        self.list.add_controller(keys);
    }

    fn is_group(&self, id: Id) -> bool {
        self.vp
            .state
            .borrow()
            .doc
            .state()
            .objects
            .get(&id)
            .is_some_and(|o| matches!(o.kind, ObjectKind::Group))
    }

    /// Shows or hides the contents of a group, keeping the keyboard on its row.
    fn set_expanded(&self, id: Id, open: bool) {
        let changed = if open {
            self.expanded.borrow_mut().insert(id)
        } else {
            self.expanded.borrow_mut().remove(&id)
        };
        if changed {
            self.update();
            if let Some((row, _)) = self
                .rows
                .borrow()
                .iter()
                .find(|(_, e)| *e == ElementRef::Object(id))
            {
                row.grab_focus();
            }
        }
    }

    /// Makes a section plane the active one, or switches it off when it already is.
    fn toggle_section_plane(&self, id: Id) {
        let active = self.vp.state.borrow().doc.state().active_section_plane;
        let plane = (active != Some(id)).then_some(id);
        self.edit(Operation::SetActiveSectionPlane { plane });
        self.vp.refresh();
    }

    fn edit(&self, op: Operation) {
        let r = self.vp.state.borrow_mut().edit(op);
        if let Err(e) = r {
            eprintln!("{}", e.message_id());
        }
        (self.changed)();
    }

    fn rename(&self, e: ElementRef) {
        let t = |s: &str| (self.tr)(s);
        let current = self.name_of(e).unwrap_or_default();
        let entry = adw::EntryRow::builder()
            .title(t("Name"))
            .text(current)
            .build();
        let group = adw::PreferencesGroup::new();
        group.add(&entry);
        let dialog = adw::AlertDialog::builder()
            .heading(t("Rename"))
            .extra_child(&group)
            .default_response("rename")
            .close_response("cancel")
            .build();
        dialog.add_responses(&[("cancel", &t("Cancel")), ("rename", &t("Rename"))]);
        dialog.set_response_appearance("rename", adw::ResponseAppearance::Suggested);
        let this = self.clone();
        dialog.connect_response(None, move |_, response| {
            if response == "rename" {
                this.edit(Operation::Rename {
                    element: e,
                    name: entry.text().to_string(),
                });
            }
        });
        dialog.present(Some(&self.widget));
    }

    fn name_of(&self, e: ElementRef) -> Option<String> {
        let st = self.vp.state.borrow();
        let s = st.doc.state();
        Some(match e {
            ElementRef::Object(id) => s.objects.get(&id)?.name.clone(),
            ElementRef::Tag(id) => s.tags.get(&id)?.name.clone(),
            ElementRef::Set(id) => s.sets.get(&id)?.name.clone(),
            ElementRef::Plane(id) => s.planes.get(&id)?.name.clone(),
            _ => return None,
        })
    }

    /// Rebuilds the tree and mirrors the selection.
    pub fn update(&self) {
        let t = |s: &str| (self.tr)(s);
        let query = self.search.text().to_lowercase();
        let st = self.vp.state.borrow();
        let doc = st.doc.state();
        let mut items: Vec<OutlineItem> = Vec::new();
        // The groups holding a selected object open, so that its row can be seen; while
        // searching, every group is open.
        {
            let mut expanded = self.expanded.borrow_mut();
            for e in st.doc.selection.items() {
                if let ElementRef::Object(id) = e {
                    expanded.extend(doc.ancestors(*id));
                }
            }
        }
        let expanded = self.expanded.borrow().clone();
        let open = |id: Id| !query.is_empty() || expanded.contains(&id);
        fn walk(
            doc: &sketch_doc::DocumentState,
            parent: Option<Id>,
            depth: usize,
            out: &mut Vec<OutlineItem>,
            t: &dyn Fn(&str) -> String,
            open: &dyn Fn(Id) -> bool,
        ) {
            for id in doc.children(parent) {
                let Some(o) = doc.objects.get(&id) else {
                    continue;
                };
                let (kind, extra) = match &o.kind {
                    ObjectKind::Body(m) => {
                        (Kind::Body, format!("{}: {}", t("Faces"), m.faces.len()))
                    }
                    ObjectKind::Group => (Kind::Group, String::new()),
                    ObjectKind::Instance { definition } => (
                        Kind::Instance,
                        doc.definitions
                            .get(definition)
                            .map(|d| d.name.clone())
                            .unwrap_or_default(),
                    ),
                };
                let mut subtitle = t(kind_name(kind));
                if !extra.is_empty() {
                    subtitle = format!("{subtitle} · {extra}");
                }
                if !doc.is_visible(id) {
                    subtitle = format!("{subtitle} · {}", t("hidden"));
                }
                if doc.is_locked(id) {
                    subtitle = format!("{subtitle} · {}", t("locked"));
                }
                let group = matches!(o.kind, ObjectKind::Group);
                let expanded = group.then(|| open(id));
                out.push((
                    depth,
                    ElementRef::Object(id),
                    o.name.clone(),
                    subtitle,
                    expanded,
                ));
                if expanded == Some(true) {
                    walk(doc, Some(id), depth + 1, out, t, open);
                }
            }
        }
        walk(doc, None, 0, &mut items, &t, &open);
        for (id, p) in &doc.planes {
            let mut sub = match &p.construction {
                Some(c) => format!("{} · {}", t("Construction plane"), t(c.label())),
                None => t("Plane"),
            };
            if *id == doc.active_plane {
                sub = format!("{sub} · {}", t("active"));
            }
            if let Some(why) = &p.broken {
                sub = format!("{sub} · {}", t(why));
            }
            items.push((0, ElementRef::Plane(*id), t(&p.name), sub, None));
        }
        // Where each section plane lies and what it was made with, for its tooltip.
        let comma = t("Floor plan") == crate::i18n::tr("pl", "Floor plan");
        let len = |mm: f64| sketch_core::units::format_length(mm, doc.unit, 2, comma);
        let num = |v: f64| sketch_core::units::format_number(v, 2, comma);
        let sections: Vec<(Id, String, bool, String)> = doc
            .section_planes
            .iter()
            .map(|(id, p)| {
                let o = p.origin;
                let a = p.angles;
                let mut place = format!(
                    "{}: {}; {}; {} · {}: {}°; {}°; {}° · {}: {}",
                    t("Origin"),
                    len(o.x),
                    len(o.y),
                    len(o.z),
                    t("Angles"),
                    num(a.x),
                    num(a.y),
                    num(a.z),
                    t("Depth"),
                    len(p.depth)
                );
                if let Some(s) = p.size {
                    place = format!("{place} · {}: {}; {}", t("Size"), len(s.x), len(s.y));
                }
                (
                    *id,
                    p.name.clone(),
                    doc.active_section_plane == Some(*id),
                    place,
                )
            })
            .collect();
        for (id, tag) in &doc.tags {
            let mut sub = t("Tag");
            sub = format!(
                "{sub} · {}",
                t(if tag.visible { "shown" } else { "hidden" })
            );
            if tag.locked {
                sub = format!("{sub} · {}", t("locked"));
            }
            items.push((0, ElementRef::Tag(*id), tag.name.clone(), sub, None));
        }
        for (id, set) in &doc.sets {
            let sub = format!(
                "{} · {}",
                t("Selection set"),
                t(if set.recipe.is_live() {
                    "live"
                } else {
                    "static"
                })
            );
            items.push((0, ElementRef::Set(*id), set.name.clone(), sub, None));
        }
        let selected = st.doc.selection.items().clone();
        drop(st);

        let shown = format!("{query}\n{items:?}\n{sections:?}");
        self.updating.set(true);
        if *self.shown.borrow() == shown {
            // Same rows: only the selection follows the document.
            for (row, e) in self.rows.borrow().iter() {
                let want = selected.contains(e);
                if row.is_selected() != want {
                    if want {
                        self.list.select_row(Some(row));
                    } else {
                        self.list.unselect_row(row);
                    }
                }
            }
            self.updating.set(false);
            return;
        }
        *self.shown.borrow_mut() = shown;
        while let Some(child) = self.list.first_child() {
            self.list.remove(&child);
        }
        let mut rows = Vec::new();
        for (depth, e, title, subtitle, expanded) in items {
            if !query.is_empty() && !title.to_lowercase().contains(&query) {
                continue;
            }
            let row = adw::ActionRow::builder()
                .title(glib::markup_escape_text(&title))
                .subtitle(glib::markup_escape_text(&subtitle))
                .margin_start((depth * 16) as i32)
                .activatable(true)
                .build();
            // Groups have an arrow on the left that shows or hides their contents; other
            // rows keep the same indent so that the titles line up.
            let arrow = gtk::Button::builder()
                .icon_name(if expanded == Some(true) {
                    "pan-down-symbolic"
                } else {
                    "pan-end-symbolic"
                })
                .css_classes(["flat", "circular"])
                .valign(gtk::Align::Center)
                .build();
            if let (Some(open), ElementRef::Object(id)) = (expanded, e) {
                let label = format!(
                    "{}: {title}",
                    t(if open {
                        "Hide the contents"
                    } else {
                        "Show the contents"
                    })
                );
                arrow.set_tooltip_text(Some(&label));
                crate::a11y::name(&arrow, &label);
                let this = self.clone();
                arrow.connect_clicked(move |_| {
                    let this = this.clone();
                    // The rows are rebuilt, the button with them: not from its own handler.
                    glib::idle_add_local_once(move || this.set_expanded(id, !open));
                });
            } else {
                arrow.set_opacity(0.0);
                arrow.set_can_target(false);
                arrow.set_can_focus(false);
                arrow.set_focusable(false);
                arrow.set_accessible_role(gtk::AccessibleRole::Presentation);
            }
            row.add_prefix(&arrow);
            row.update_property(&[gtk::accessible::Property::Description(&subtitle)]);
            self.list.append(&row);
            let r: gtk::ListBoxRow = row.upcast();
            if selected.contains(&e) {
                self.list.select_row(Some(&r));
            }
            rows.push((r, e));
        }
        let mut section_rows = Vec::new();
        for (id, title, active, place) in sections {
            if !query.is_empty() && !title.to_lowercase().contains(&query) {
                continue;
            }
            let subtitle = format!(
                "{} · {}",
                t("Section plane"),
                t(if active { "on" } else { "off" })
            );
            let row = adw::ActionRow::builder()
                .title(glib::markup_escape_text(&title))
                .subtitle(glib::markup_escape_text(&subtitle))
                .tooltip_text(&place)
                .activatable(true)
                .build();
            let switch = gtk::Switch::builder()
                .active(active)
                .valign(gtk::Align::Center)
                .build();
            switch.update_property(&[gtk::accessible::Property::Label(&format!(
                "{}: {title}",
                t("Cut the view")
            ))]);
            let this = self.clone();
            switch.connect_state_set(move |_, on| {
                if !this.updating.get()
                    && on != (this.vp.state.borrow().doc.state().active_section_plane == Some(id))
                {
                    this.toggle_section_plane(id);
                }
                glib::Propagation::Proceed
            });
            row.add_suffix(&switch);
            row.update_property(&[gtk::accessible::Property::Description(&format!(
                "{subtitle} · {place}"
            ))]);
            self.list.append(&row);
            section_rows.push((row.upcast::<gtk::ListBoxRow>(), id));
        }
        *self.rows.borrow_mut() = rows;
        *self.section_rows.borrow_mut() = section_rows;
        self.updating.set(false);
    }
}

/// The selection history: every step with method, operator, filter and count.
#[derive(Clone)]
pub struct HistoryPanel {
    pub widget: gtk::Box,
    list: gtk::ListBox,
    vp: Viewport,
    tr: Tr,
    changed: Changed,
}

impl HistoryPanel {
    pub fn new(vp: &Viewport, tr: Tr, changed: Changed) -> Self {
        let t = |s: &str| tr(s);
        let list = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .css_classes(["boxed-list"])
            .margin_start(8)
            .margin_end(8)
            .margin_top(8)
            .valign(gtk::Align::Start)
            .build();
        list.update_property(&[gtk::accessible::Property::Label(&t("Selection history"))]);
        let undo = gtk::Button::builder()
            .label(t("Undo step"))
            .tooltip_text(format!(
                "{} (Ctrl+Alt+Z)",
                t("Undo the last selection step")
            ))
            .action_name("win.selection-undo")
            .build();
        let redo = gtk::Button::builder()
            .label(t("Redo step"))
            .tooltip_text(format!(
                "{} (Ctrl+Alt+Shift+Z)",
                t("Redo the selection step")
            ))
            .action_name("win.selection-redo")
            .build();
        let buttons = gtk::Box::builder()
            .spacing(6)
            .margin_start(8)
            .margin_end(8)
            .margin_bottom(8)
            .homogeneous(true)
            .build();
        buttons.append(&undo);
        buttons.append(&redo);
        let scroll = gtk::ScrolledWindow::builder()
            .child(&list)
            .vexpand(true)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build();
        let widget = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(6)
            .build();
        widget.append(&scroll);
        widget.append(&buttons);
        Self {
            widget,
            list,
            vp: vp.clone(),
            tr,
            changed,
        }
    }

    pub fn update(&self) {
        let t = |s: &str| (self.tr)(s);
        while let Some(child) = self.list.first_child() {
            self.list.remove(&child);
        }
        let steps = self.vp.state.borrow().doc.selection.history().to_vec();
        if steps.is_empty() {
            let row = adw::ActionRow::builder()
                .title(t("No selection steps yet"))
                .build();
            self.list.append(&row);
            return;
        }
        for (i, step) in steps.iter().enumerate() {
            let filter = if step.filter.0.is_empty() {
                t("all kinds")
            } else {
                step.filter
                    .0
                    .iter()
                    .map(|k| t(kind_name(*k)))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let title = format!("{}. {}", i + 1, t(method_label(&step.method.name())));
            let subtitle = format!(
                "{} · {} · {}: {}",
                t(operator_label(step.operator)),
                filter,
                t("Selected"),
                step.count
            );
            let check = gtk::CheckButton::builder()
                .active(step.enabled)
                .valign(gtk::Align::Center)
                .tooltip_text(t("Use this step"))
                .build();
            check.update_property(&[gtk::accessible::Property::Label(&format!(
                "{}: {title}",
                t("Use this step")
            ))]);
            let row = adw::ActionRow::builder()
                .title(glib::markup_escape_text(&title))
                .subtitle(glib::markup_escape_text(&subtitle))
                .build();
            row.add_prefix(&check);
            row.set_activatable_widget(Some(&check));
            let this = self.clone();
            check.connect_toggled(move |c| {
                let enabled = c.is_active();
                let vanished = {
                    let mut st = this.vp.state.borrow_mut();
                    let doc_state = st.doc.state().clone();
                    let r = st.doc.selection.set_step_enabled(&doc_state, i, enabled);
                    st.doc.selection_changed();
                    st.sync();
                    r.unwrap_or_default()
                };
                if !vanished.is_empty() {
                    eprintln!("{} elements vanished", vanished.len());
                }
                this.vp.refresh();
                // Rebuild after the toggle handler returns.
                let changed = this.changed.clone();
                glib::idle_add_local_once(move || changed());
            });
            self.list.append(&row);
        }
    }
}

/// The timeline strip along the bottom (parametric mode): one button per feature, the newest
/// on the left.
#[derive(Clone)]
pub struct TimelineStrip {
    pub widget: gtk::Box,
    features: gtk::Box,
    vp: Viewport,
    tr: Tr,
    changed: Changed,
}

impl TimelineStrip {
    pub fn new(vp: &Viewport, tr: Tr, changed: Changed) -> Self {
        let t = |s: &str| tr(s);
        let features = gtk::Box::builder().spacing(4).build();
        features.update_property(&[gtk::accessible::Property::Label(&t("Timeline"))]);
        let scroll = gtk::ScrolledWindow::builder()
            .child(&features)
            .hexpand(true)
            .vscrollbar_policy(gtk::PolicyType::Never)
            .build();
        let title = gtk::Label::builder()
            .label(t("Timeline"))
            .css_classes(["heading"])
            .margin_start(12)
            .build();
        let widget = gtk::Box::builder()
            .spacing(8)
            .margin_top(4)
            .margin_bottom(4)
            .margin_end(12)
            .build();
        widget.append(&title);
        widget.append(&scroll);
        Self {
            widget,
            features,
            vp: vp.clone(),
            tr,
            changed,
        }
    }

    fn act(
        &self,
        f: impl FnOnce(
            &mut sketch_doc::Document,
        ) -> Result<sketch_doc::EditReport, sketch_doc::DocError>,
    ) {
        {
            let mut st = self.vp.state.borrow_mut();
            if let Err(e) = f(&mut st.doc) {
                eprintln!("{}", e.message_id());
            }
            st.sync();
        }
        self.vp.refresh();
        let changed = self.changed.clone();
        glib::idle_add_local_once(move || changed());
    }

    pub fn update(&self) {
        let t = |s: &str| (self.tr)(s);
        while let Some(child) = self.features.first_child() {
            self.features.remove(&child);
        }
        let (features, marker) = {
            let st = self.vp.state.borrow();
            let tl = st.doc.timeline();
            (tl.features.clone(), tl.marker)
        };
        if features.is_empty() {
            self.features.append(
                &gtk::Label::builder()
                    .label(t("Every edit appears here"))
                    .css_classes(["dim-label"])
                    .build(),
            );
        }
        // The newest feature comes first, on the left, where the strip starts.
        for (i, f) in features.iter().enumerate().rev() {
            let label = t(f.op.label());
            let mut state = Vec::new();
            if i >= marker {
                state.push(t("rolled back"));
            }
            if f.suppressed {
                state.push(t("suppressed"));
            }
            if let Some(e) = &f.error {
                state.push(t(e));
            }
            let accessible = if state.is_empty() {
                format!("{} {}: {label}", t("Feature"), i + 1)
            } else {
                format!("{} {}: {label} ({})", t("Feature"), i + 1, state.join(", "))
            };
            let menu = gio::Menu::new();
            let button = gtk::MenuButton::builder()
                .label(format!("{}. {label}", i + 1))
                .tooltip_text(&accessible)
                .css_classes(["flat"])
                .build();
            button.update_property(&[gtk::accessible::Property::Label(&accessible)]);
            if i >= marker || f.suppressed {
                button.add_css_class("dim-label");
            }
            if f.error.is_some() {
                button.add_css_class("error");
            }
            let group = gio::SimpleActionGroup::new();
            let id = f.id;
            let entries: [(&str, String, FeatureAction); 3] = [
                (
                    "rollback",
                    t("Roll back to after this feature"),
                    Box::new(move |s: &TimelineStrip| s.act(|d| d.rollback_to(i + 1))),
                ),
                (
                    "suppress",
                    t(if f.suppressed { "Restore" } else { "Suppress" }),
                    {
                        let suppressed = f.suppressed;
                        Box::new(move |s: &TimelineStrip| s.act(|d| d.suppress(id, !suppressed)))
                    },
                ),
                (
                    "delete",
                    t("Delete feature"),
                    Box::new(move |s: &TimelineStrip| s.act(|d| d.delete_feature(id))),
                ),
            ];
            for (name, label, run) in entries {
                let action = gio::SimpleAction::new(name, None);
                let this = self.clone();
                action.connect_activate(move |_, _| run(&this));
                group.add_action(&action);
                menu.append(Some(&label), Some(&format!("feature.{name}")));
            }
            button.insert_action_group("feature", Some(&group));
            button.set_menu_model(Some(&menu));
            self.features.append(&button);
            if i + 1 == marker && marker < features.len() {
                let m = gtk::Separator::builder()
                    .orientation(gtk::Orientation::Vertical)
                    .css_classes(["accent"])
                    .build();
                m.update_property(&[gtk::accessible::Property::Label(&t("Timeline marker"))]);
                self.features.append(&m);
            }
        }
        if marker < features.len() {
            let to_end = gtk::Button::builder()
                .label(t("Roll forward"))
                .css_classes(["flat"])
                .build();
            let this = self.clone();
            let n = features.len();
            to_end.connect_clicked(move |_| this.act(|d| d.rollback_to(n)));
            self.features.append(&to_end);
        }
    }
}

use gtk::gio;
