// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Every action of the window in one registry: the command palette, the keyboard shortcuts
//! window and the accelerators are all built from it, so they can never disagree (ROADMAP §5.2:
//! every action has a shortcut or a command-palette entry and a Ruby call).

use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};

/// One user-visible command.
#[derive(Clone)]
pub struct Command {
    /// Action name, e.g. `"win.view-top"`.
    pub action: String,
    /// Translated label.
    pub label: String,
    /// Translated section (shortcuts window group).
    pub section: String,
    /// Global accelerator (GTK syntax), registered with the application.
    pub accel: Option<&'static str>,
    /// A key handled by the 3D view while it has the focus, shown in the palette and the
    /// shortcuts window (plain keys must not be global, they would steal typing).
    pub view_key: Option<&'static str>,
}

impl Command {
    fn shortcut(&self) -> Option<&'static str> {
        self.accel.or(self.view_key)
    }
}

/// The registry.
#[derive(Clone, Default)]
pub struct Commands(pub Rc<std::cell::RefCell<Vec<Command>>>);

impl Commands {
    /// Registers a window action with its label, section and shortcuts.
    #[allow(clippy::too_many_arguments)]
    pub fn add(
        &self,
        window: &adw::ApplicationWindow,
        name: &str,
        label: String,
        section: String,
        accel: Option<&'static str>,
        view_key: Option<&'static str>,
        f: impl Fn() + 'static,
    ) {
        let action = gio::SimpleAction::new(name, None);
        action.connect_activate(move |_, _| f());
        window.add_action(&action);
        let full = format!("win.{name}");
        if let (Some(accel), Some(app)) = (accel, window.application()) {
            app.set_accels_for_action(&full, &[accel]);
        }
        self.0.borrow_mut().push(Command {
            action: full,
            label,
            section,
            accel,
            view_key,
        });
    }

    /// Records an action that already exists (e.g. `app.quit`).
    pub fn describe(
        &self,
        action: &str,
        label: String,
        section: String,
        accel: Option<&'static str>,
    ) {
        self.0.borrow_mut().push(Command {
            action: action.into(),
            label,
            section,
            accel,
            view_key: None,
        });
    }

    /// Builds the keyboard shortcuts window (`win.show-help-overlay`, Ctrl+?).
    pub fn shortcuts_window(&self, title: &str) -> gtk::ShortcutsWindow {
        let window = gtk::ShortcutsWindow::builder().modal(true).build();
        let section = gtk::ShortcutsSection::builder()
            .section_name("main")
            .title(title)
            .visible(true)
            .build();
        let commands = self.0.borrow();
        let mut sections: Vec<&str> = Vec::new();
        for c in commands.iter() {
            if !sections.contains(&c.section.as_str()) {
                sections.push(&c.section);
            }
        }
        for name in sections {
            let group = gtk::ShortcutsGroup::builder().title(name).build();
            for c in commands
                .iter()
                .filter(|c| c.section == name && c.shortcut().is_some())
            {
                let shortcut = gtk::ShortcutsShortcut::builder()
                    .title(c.label.as_str())
                    .accelerator(c.shortcut().unwrap_or_default())
                    .build();
                group.add_shortcut(&shortcut);
            }
            section.add_group(&group);
        }
        window.add_section(&section);
        window
    }

    /// Opens the command palette: type to filter, Enter or click runs the command.
    pub fn palette(&self, parent: &adw::ApplicationWindow, title: &str, placeholder: &str) {
        let dialog = adw::Dialog::builder()
            .title(title)
            .content_width(460)
            .content_height(480)
            .build();
        let search = gtk::SearchEntry::builder()
            .placeholder_text(placeholder)
            .hexpand(true)
            .build();
        search.update_property(&[gtk::accessible::Property::Label(title)]);
        let list = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::Browse)
            .css_classes(["navigation-sidebar"])
            .build();
        let commands: Vec<Command> = self.0.borrow().clone();
        for c in &commands {
            let row = gtk::Box::builder()
                .spacing(12)
                .margin_start(6)
                .margin_end(6)
                .build();
            let label = gtk::Label::builder()
                .label(&c.label)
                .xalign(0.0)
                .hexpand(true)
                .build();
            let section = gtk::Label::builder()
                .label(&c.section)
                .css_classes(["dim-label", "caption"])
                .build();
            row.append(&label);
            row.append(&section);
            if let Some(accel) = c.shortcut() {
                let shortcut = gtk::ShortcutLabel::new(accel);
                shortcut.add_css_class("dim-label");
                row.append(&shortcut);
            }
            let r = gtk::ListBoxRow::builder().child(&row).build();
            r.update_property(&[gtk::accessible::Property::Label(&c.label)]);
            list.append(&r);
        }
        let matches = Rc::new(move |text: &str, c: &Command| {
            let needle = text.to_lowercase();
            needle.split_whitespace().all(|w| {
                c.label.to_lowercase().contains(w)
                    || c.section.to_lowercase().contains(w)
                    || c.action.contains(w)
            })
        });
        {
            let (commands, search, matches) = (commands.clone(), search.clone(), matches.clone());
            list.set_filter_func(move |row| {
                let c = &commands[row.index() as usize];
                matches(&search.text(), c)
            });
        }
        let run = {
            let (dialog, parent, commands) = (dialog.clone(), parent.clone(), commands.clone());
            Rc::new(move |index: usize| {
                dialog.close();
                let c = &commands[index];
                let _ = WidgetExt::activate_action(&parent, &c.action, None::<&glib::Variant>);
            })
        };
        {
            let run = run.clone();
            list.connect_row_activated(move |_, row| run(row.index() as usize));
        }
        {
            let (list, commands, matches) = (list.clone(), commands.clone(), matches.clone());
            search.connect_search_changed(move |s| {
                list.invalidate_filter();
                let text = s.text();
                if let Some(i) = commands.iter().position(|c| matches(&text, c)) {
                    if let Some(row) = list.row_at_index(i as i32) {
                        list.select_row(Some(&row));
                    }
                }
            });
        }
        {
            let (list, run) = (list.clone(), run.clone());
            search.connect_activate(move |_| {
                if let Some(row) = list.selected_row() {
                    run(row.index() as usize);
                }
            });
        }
        {
            let list = list.clone();
            search.connect_next_match(move |_| move_selection(&list, 1));
        }
        {
            let list = list.clone();
            search.connect_previous_match(move |_| move_selection(&list, -1));
        }
        let keys = gtk::EventControllerKey::new();
        {
            let list = list.clone();
            keys.connect_key_pressed(move |_, key, _, _| match key {
                gtk::gdk::Key::Down => {
                    move_selection(&list, 1);
                    glib::Propagation::Stop
                }
                gtk::gdk::Key::Up => {
                    move_selection(&list, -1);
                    glib::Propagation::Stop
                }
                _ => glib::Propagation::Proceed,
            });
        }
        search.add_controller(keys);
        if let Some(first) = list.row_at_index(0) {
            list.select_row(Some(&first));
        }
        let scrolled = gtk::ScrolledWindow::builder()
            .child(&list)
            .vexpand(true)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build();
        let content = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(6)
            .margin_start(12)
            .margin_end(12)
            .margin_bottom(12)
            .build();
        content.append(&search);
        content.append(&scrolled);
        let view = adw::ToolbarView::new();
        view.add_top_bar(&adw::HeaderBar::new());
        view.set_content(Some(&content));
        dialog.set_child(Some(&view));
        dialog.set_focus(Some(&search));
        dialog.present(Some(parent));
    }
}

fn move_selection(list: &gtk::ListBox, step: i32) {
    let mut i = list.selected_row().map_or(-1, |r| r.index());
    loop {
        i += step;
        let Some(row) = list.row_at_index(i) else {
            return;
        };
        if row.is_child_visible() {
            list.select_row(Some(&row));
            row.grab_focus();
            return;
        }
    }
}
