// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Accessibility report for the `@a11y` scenarios (ROADMAP §5.5, §6.1).
//!
//! With `SKETCHLINUX_A11Y_REPORT=<file>` (and `GTK_A11Y=test`, which gives every widget GTK's
//! test AT context) the window walks its widget tree once it is shown, writes one JSON entry per
//! visible control (its accessible name source, whether the keyboard reaches it, its tooltip)
//! and quits. The `sketchlinux` gem reads the file in `SketchLinux::Testing.a11y_report`.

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

/// Something that shows toasts: the window's overlay or a dialog with its own.
pub trait ToastHost: IsA<gtk::Widget> {
    fn add_toast(&self, toast: adw::Toast);
}

impl ToastHost for adw::ToastOverlay {
    fn add_toast(&self, toast: adw::Toast) {
        adw::ToastOverlay::add_toast(self, toast);
    }
}

impl ToastHost for adw::PreferencesDialog {
    fn add_toast(&self, toast: adw::Toast) {
        adw::prelude::PreferencesDialogExt::add_toast(self, toast);
    }
}

/// Shows `toast` in `host` and names its close button `close` (the translated "Close").
///
/// libadwaita draws the close button as an icon with neither an accessible label nor a
/// tooltip, so a screen reader announces only "button". The button is created when the toast
/// is shown: at once when no other toast is up, otherwise when the one before is dismissed.
pub fn toast(host: &impl ToastHost, toast: adw::Toast, close: &str) {
    let root = host.upcast_ref::<gtk::Widget>().clone();
    let close = close.to_owned();
    {
        let (root, close) = (root.downgrade(), close.clone());
        toast.connect_dismissed(move |_| {
            // The next toast in the queue is shown after this one is gone.
            let (root, close) = (root.clone(), close.clone());
            glib::idle_add_local_once(move || {
                if let Some(root) = root.upgrade() {
                    name_toast_close_buttons(&root, &close);
                }
            });
        });
    }
    host.add_toast(toast);
    name_toast_close_buttons(&root, &close);
}

/// Names every unnamed close button of the toasts shown under `w`.
fn name_toast_close_buttons(w: &gtk::Widget, close: &str) {
    if w.type_().name() == "AdwToastWidget" {
        name_close_button(w, close);
        return;
    }
    let mut child = w.first_child();
    while let Some(c) = child {
        name_toast_close_buttons(&c, close);
        child = c.next_sibling();
    }
}

/// The toast's buttons are its action button (named by its text) and the close button, an
/// icon that dismisses the toast (`close_button` in libadwaita's `adw-toast-widget.ui`). A
/// libadwaita that names it itself keeps its own name.
fn name_close_button(w: &gtk::Widget, close: &str) {
    if let Some(b) = w.downcast_ref::<gtk::Button>()
        && b.icon_name().is_some_and(|i| i == "window-close-symbolic")
        && !gtk::test_accessible_has_property(b, AccessibleProperty::Label)
    {
        name(b, close);
        b.set_tooltip_text(Some(close));
        return;
    }
    let mut child = w.first_child();
    while let Some(c) = child {
        name_close_button(&c, close);
        child = c.next_sibling();
    }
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
    let report = json!({
        "locale": locale,
        "at_context": std::env::var("GTK_A11Y").unwrap_or_default(),
        "width": window.width(),
        "title": title.as_ref().map(|t| t.title().to_string()),
        "document": title.as_ref().map(|t| t.subtitle().to_string()),
        "controls": controls,
        "view_description": view,
        "tool": tool,
        "planes": planes,
    });
    if let Err(e) = std::fs::write(
        path,
        serde_json::to_string_pretty(&report).unwrap_or_default(),
    ) {
        eprintln!("sketchlinux: cannot write the accessibility report {path}: {e}");
    }
}
