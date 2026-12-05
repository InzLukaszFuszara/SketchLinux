// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! GNOME user interface (M0: the empty main window of ROADMAP §5.3).

use std::process::ExitCode;

use adw::prelude::*;
use gtk::{gio, glib};

use crate::APP_ID;
use crate::i18n::tr;

/// Runs the GTK application and returns its exit code.
pub fn run(locale: String) -> ExitCode {
    let app = adw::Application::builder().application_id(APP_ID).build();
    app.connect_activate(move |app| build_window(app, &locale));
    // GTK must not see our own command-line options.
    let code = app.run_with_args::<&str>(&["sketchlinux"]);
    ExitCode::from(u8::try_from(code.value()).unwrap_or(1))
}

fn build_window(app: &adw::Application, locale: &str) {
    let t = |id: &str| tr(locale, id);

    let menu = gio::Menu::new();
    menu.append(Some(&t("About SketchLinux")), Some("app.about"));
    menu.append(Some(&t("Quit")), Some("app.quit"));
    let menu_button = gtk::MenuButton::builder()
        .icon_name("open-menu-symbolic")
        .menu_model(&menu)
        .tooltip_text(t("Main Menu"))
        .primary(true)
        .build();

    let header = adw::HeaderBar::builder()
        .title_widget(&adw::WindowTitle::new(&t("SketchLinux"), &t("Untitled")))
        .build();
    header.pack_end(&menu_button);

    let status = adw::StatusPage::builder()
        .icon_name("document-edit-symbolic")
        .title(t("Start sketching"))
        .description(t(
            "The floor plan is ready. Choose a tool to draw your first curve.",
        ))
        .vexpand(true)
        .build();

    // Context bar: instruction, active plane (ROADMAP §5.3).
    let instruction = gtk::Label::builder()
        .label(t("Click to place the first point or type a value"))
        .xalign(0.0)
        .hexpand(true)
        .build();
    let plane = gtk::Label::new(Some(&format!(
        "{}: {} (0 %, 0 %, 0 %)",
        t("Plane"),
        t("Floor plan")
    )));
    let context_bar = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(12)
        .margin_start(12)
        .margin_end(12)
        .margin_top(6)
        .margin_bottom(6)
        .build();
    context_bar.append(&instruction);
    context_bar.append(&plane);
    context_bar.update_property(&[gtk::accessible::Property::Label("Context bar")]);

    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.set_content(Some(&status));
    view.add_bottom_bar(&context_bar);

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title(t("SketchLinux"))
        .default_width(1200)
        .default_height(800)
        .content(&view)
        .build();

    let about = gio::SimpleAction::new("about", None);
    let win = window.clone();
    let summary = t("3D sketching with Bézier curves");
    about.connect_activate(move |_, _| {
        adw::AboutDialog::builder()
            .application_name("SketchLinux")
            .application_icon(APP_ID)
            .version(env!("CARGO_PKG_VERSION"))
            .comments(summary.as_str())
            .website("https://github.com/InzLukaszFuszara/SketchLinux")
            .license_type(gtk::License::Gpl30)
            .developers(vec!["SketchLinux contributors"])
            .build()
            .present(Some(&win));
    });
    app.add_action(&about);

    let quit = gio::SimpleAction::new("quit", None);
    let app_weak = app.downgrade();
    quit.connect_activate(move |_, _| {
        if let Some(app) = app_weak.upgrade() {
            app.quit();
        }
    });
    app.add_action(&quit);
    app.set_accels_for_action("app.quit", &["<primary>q"]);

    window.present();
    let _ = glib::MainContext::default();
}
