// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Accessibility report for the `@a11y` scenarios (ROADMAP §5.5, §6.1).
//!
//! With `SKETCHLINUX_A11Y_REPORT=<file>` (and `GTK_A11Y=test`, which gives every widget GTK's
//! test AT context) the window walks its widget tree once it is shown, writes one JSON entry per
//! visible control (its accessible name source, whether the keyboard reaches it, its tooltip)
//! and quits. The `sketchlinux` gem reads the file in `SketchLinux::Testing.a11y_report`.
//! With `SKETCHLINUX_A11Y_WATCH=<file>` the window keeps running and writes the report each
//! time a test tool creates `<file>.request` (the visual tests read the window as text).

use adw::prelude::*;
use gtk::{AccessibleProperty, glib};
use serde_json::{Value, json};

/// Is the widget a control a user operates (and therefore needs a name and the keyboard)?
fn is_control(w: &gtk::Widget) -> bool {
    w.is::<gtk::Button>()
        || w.is::<gtk::ToggleButton>()
        || w.is::<gtk::MenuButton>()
        || w.is::<gtk::CheckButton>()
        || w.is::<gtk::Switch>()
        || w.is::<gtk::Entry>()
        || w.is::<gtk::SearchEntry>()
        || w.is::<gtk::SpinButton>()
        || w.is::<gtk::DropDown>()
        || w.is::<gtk::Scale>()
        || w.downcast_ref::<gtk::ListBoxRow>()
            .is_some_and(|r| r.is_activatable() && r.is_focusable())
        || (w.is::<gtk::DrawingArea>() && w.is_focusable())
        || w.has_css_class("viewport")
}

/// Visible text inside a widget (GTK names buttons and rows after their content).
fn content_text(w: &gtk::Widget) -> String {
    let mut out = Vec::new();
    collect_text(w, &mut out);
    out.join(" ").trim().to_owned()
}

fn collect_text(w: &gtk::Widget, out: &mut Vec<String>) {
    if let Some(l) = w.downcast_ref::<gtk::Label>() {
        // Symbols alone (e.g. "⊕") are not a name a screen reader can say usefully.
        if l.text().chars().any(char::is_alphanumeric) {
            out.push(l.text().to_string());
        }
    }
    if let Some(r) = w.downcast_ref::<adw::PreferencesRow>() {
        out.push(r.title().to_string());
    }
    let mut child = w.first_child();
    while let Some(c) = child {
        collect_text(&c, out);
        child = c.next_sibling();
    }
}

fn reaches_keyboard(w: &gtk::Widget) -> bool {
    if w.is_focusable() && w.can_focus() {
        return true;
    }
    let mut child = w.first_child();
    while let Some(c) = child {
        if reaches_keyboard(&c) {
            return true;
        }
        child = c.next_sibling();
    }
    false
}

thread_local! {
    /// Accessible labels given through [`name`], for the report (GTK has no getter).
    static LABELS: std::cell::RefCell<Vec<(glib::WeakRef<gtk::Widget>, String)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Gives a control its accessible label and remembers it for the report.
pub fn name(w: &impl IsA<gtk::Widget>, label: &str) {
    w.upcast_ref::<gtk::Widget>()
        .update_property(&[gtk::accessible::Property::Label(label)]);
    LABELS.with(|l| {
        let mut l = l.borrow_mut();
        l.retain(|(r, _)| r.upgrade().is_some());
        l.push((w.upcast_ref::<gtk::Widget>().downgrade(), label.to_owned()));
    });
}

thread_local! {
    /// The name of a message's close button, in the language of the window.
    static CLOSE_MESSAGE: std::cell::RefCell<String> = std::cell::RefCell::new("Close message".into());
}

/// Sets the name of a message's close button (see [`show_message`]) in the window's language.
pub fn set_close_message_name(name: &str) {
    CLOSE_MESSAGE.with(|c| *c.borrow_mut() = name.to_owned());
}

/// Names the close buttons of the messages shown inside `host`: libadwaita gives a toast's
/// close button an icon only, which a screen reader announces as a nameless button.
fn name_message_buttons(w: &gtk::Widget, in_toast: bool) {
    let in_toast = in_toast || w.type_().name() == "AdwToastWidget";
    if in_toast
        && let Some(b) = w.downcast_ref::<gtk::Button>()
        && b.label().is_none()
        && b.tooltip_text().is_none_or(|t| t.trim().is_empty())
    {
        let label = CLOSE_MESSAGE.with(|c| c.borrow().clone());
        b.set_tooltip_text(Some(&label));
        name(b, &label);
    }
    let mut child = w.first_child();
    while let Some(c) = child {
        name_message_buttons(&c, in_toast);
        child = c.next_sibling();
    }
}

/// Names the close button of `toast` once it shows in `host`, and that of the next queued
/// message once this one goes. Call it before handing the toast to `host`.
pub fn watch_message(host: &impl IsA<gtk::Widget>, toast: &adw::Toast) {
    let host = host.upcast_ref::<gtk::Widget>().downgrade();
    let name_soon = move || {
        let host = host.clone();
        glib::idle_add_local_once(move || {
            if let Some(h) = host.upgrade() {
                name_message_buttons(&h, false);
            }
        });
    };
    name_soon();
    toast.connect_dismissed(move |_| name_soon());
}

/// Shows a message in the window's message overlay, its close button named.
pub fn show_message(overlay: &adw::ToastOverlay, toast: adw::Toast) {
    watch_message(overlay, &toast);
    overlay.add_toast(toast);
}

thread_local! {
    /// Accessible descriptions given through [`describe`], for the report.
    static DESCRIPTIONS: std::cell::RefCell<Vec<(glib::WeakRef<gtk::Widget>, String)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Gives a control its accessible description (what a screen reader says after its name) and
/// remembers it for the report.
pub fn describe(w: &impl IsA<gtk::Widget>, text: &str) {
    let w = w.upcast_ref::<gtk::Widget>();
    w.update_property(&[gtk::accessible::Property::Description(text)]);
    DESCRIPTIONS.with(|d| {
        let mut d = d.borrow_mut();
        d.retain(|(r, _)| r.upgrade().is_some_and(|x| &x != w));
        d.push((w.downgrade(), text.to_owned()));
    });
}

fn description_of(w: &gtk::Widget) -> Option<String> {
    DESCRIPTIONS.with(|d| {
        d.borrow()
            .iter()
            .find(|(r, _)| r.upgrade().as_ref() == Some(w))
            .map(|(_, s)| s.clone())
    })
}

/// The label given through [`name`], if any.
fn label_of(w: &gtk::Widget) -> Option<String> {
    LABELS.with(|l| {
        l.borrow()
            .iter()
            .find(|(r, _)| r.upgrade().as_ref() == Some(w))
            .map(|(_, s)| s.clone())
    })
}

/// What an entry holds or a drop-down shows as chosen.
fn value_of(w: &gtk::Widget) -> Option<String> {
    if let Some(e) = w.downcast_ref::<gtk::Entry>() {
        return Some(e.text().to_string());
    }
    w.downcast_ref::<gtk::DropDown>()
        .and_then(|d| d.selected_item())
        .and_then(|i| i.downcast::<gtk::StringObject>().ok())
        .map(|s| s.string().to_string())
}

fn walk(w: &gtk::Widget, out: &mut Vec<Value>) {
    // Minimise, maximise and close are deliberately not in the focus chain on GNOME (Super+H,
    // Super+Up and Ctrl+Q / Alt+F4 do their work). A dialog's close button lives in
    // libadwaita's sheet controls (1.6 and later), likewise outside the focus chain: Escape
    // closes the dialog.
    if !w.is_mapped() || w.is::<gtk::WindowControls>() || w.type_().name() == "AdwSheetControls" {
        return;
    }
    if is_control(w) {
        let source = if gtk::test_accessible_has_property(w, AccessibleProperty::Label) {
            "label"
        } else if gtk::test_accessible_has_relation(w, gtk::AccessibleRelation::LabelledBy) {
            "labelled-by"
        } else if !content_text(w).is_empty() {
            "content"
        } else if w
            .downcast_ref::<gtk::Entry>()
            .and_then(|e| e.placeholder_text())
            .is_some()
        {
            "placeholder"
        } else if w.tooltip_text().is_some_and(|t| !t.trim().is_empty()) {
            // Last step of the accessible-name computation (accname 2I); libadwaita's own
            // icon buttons (e.g. the preferences search) are named this way.
            "tooltip"
        } else {
            "none"
        };
        out.push(json!({
            "type": w.type_().name(),
            "role": format!("{:?}", w.accessible_role()),
            "name_source": source,
            "text": content_text(w),
            "value": value_of(w),
            "label": label_of(w),
            "description": description_of(w),
            "tooltip": w.tooltip_text().map(|t| t.to_string()),
            "keyboard": reaches_keyboard(w),
            "active": active_of(w),
            "bounds": bounds_of(w),
        }));
        // The parts of a control (a drop-down's button, an entry's text) belong to it.
        return;
    }
    let mut child = w.first_child();
    while let Some(c) = child {
        walk(&c, out);
        child = c.next_sibling();
    }
}

/// Where a shown control is in the window, `[x, y, width, height]` in window pixels, so that
/// test tools can point at it; `None` for a control that is not shown.
fn bounds_of(w: &gtk::Widget) -> Option<[f64; 4]> {
    if !w.is_mapped() {
        return None;
    }
    let root = w.root()?;
    let b = w.compute_bounds(root.upcast_ref::<gtk::Widget>())?;
    Some([b.x(), b.y(), b.width(), b.height()].map(|v| (f64::from(v) * 10.0).round() / 10.0))
}

/// Whether a toggle, check button or switch is on; `None` for other controls.
fn active_of(w: &gtk::Widget) -> Option<bool> {
    w.downcast_ref::<gtk::ToggleButton>()
        .map(|b| b.is_active())
        .or_else(|| w.downcast_ref::<gtk::CheckButton>().map(|b| b.is_active()))
        .or_else(|| w.downcast_ref::<gtk::Switch>().map(|b| b.is_active()))
}

/// Every text the window shows, in the order of the widget tree (labels and the text of
/// entries), for test tools that read the window as text.
fn texts(w: &gtk::Widget, out: &mut Vec<String>) {
    if !w.is_mapped() {
        return;
    }
    let text = if let Some(label) = w.downcast_ref::<gtk::Label>() {
        Some(label.text().to_string())
    } else {
        w.downcast_ref::<gtk::Text>().map(|t| t.text().to_string())
    };
    if let Some(text) = text.map(|t| t.trim().to_owned())
        && !text.is_empty()
    {
        out.push(text);
    }
    let mut child = w.first_child();
    while let Some(c) = child {
        texts(&c, out);
        child = c.next_sibling();
    }
}

/// The captions of the ribbon buttons on screen, with the window row their text ends on
/// (not the captions above the ribbon's fields).
fn captions(root: &gtk::Widget, w: &gtk::Widget, in_button: bool, out: &mut Vec<Value>) {
    if !w.is_mapped() {
        return;
    }
    let in_button = in_button || w.has_css_class("ribbon-button");
    if in_button
        && w.has_css_class("ribbon-caption")
        && let (Some(label), Some(bounds)) =
            (w.downcast_ref::<gtk::Label>(), w.compute_bounds(root))
    {
        out.push(json!({
            "text": label.text().to_string(),
            "bottom": f64::from(bounds.y() + bounds.height()),
        }));
    }
    let mut child = w.first_child();
    while let Some(c) = child {
        captions(root, &c, in_button, out);
        child = c.next_sibling();
    }
}

/// The header bar's title widget (window title and document name).
fn window_title(w: &gtk::Widget) -> Option<adw::WindowTitle> {
    if let Some(t) = w.downcast_ref::<adw::WindowTitle>() {
        return Some(t.clone());
    }
    let mut child = w.first_child();
    while let Some(c) = child {
        if let Some(t) = window_title(&c) {
            return Some(t);
        }
        child = c.next_sibling();
    }
    None
}

/// Writes the report for everything shown in `window` (dialogs presented in it included).
/// `view` is the 3D view's accessible description (the plane and its gizmo); `tool` is the
/// tool chosen on the Modify tab; `planes` lists the document's planes and section planes.
pub fn write_report(
    window: &adw::ApplicationWindow,
    path: &str,
    locale: &str,
    view: &str,
    tool: &str,
    planes: serde_json::Value,
) {
    let mut controls = Vec::new();
    walk(window.upcast_ref(), &mut controls);
    let title = window_title(window.upcast_ref());
    let mut ribbon_captions = Vec::new();
    captions(
        window.upcast_ref(),
        window.upcast_ref(),
        false,
        &mut ribbon_captions,
    );
    let mut shown = Vec::new();
    texts(window.upcast_ref(), &mut shown);
    let report = json!({
        "locale": locale,
        "at_context": std::env::var("GTK_A11Y").unwrap_or_default(),
        "width": window.width(),
        "title": title.as_ref().map(|t| t.title().to_string()),
        "document": title.as_ref().map(|t| t.subtitle().to_string()),
        "controls": controls,
        "ribbon_captions": ribbon_captions,
        "view_description": view,
        "tool": tool,
        "planes": planes,
        "texts": shown,
    });
    if let Err(e) = std::fs::write(
        path,
        serde_json::to_string_pretty(&report).unwrap_or_default(),
    ) {
        eprintln!("sketchlinux: cannot write the accessibility report {path}: {e}");
    }
}
