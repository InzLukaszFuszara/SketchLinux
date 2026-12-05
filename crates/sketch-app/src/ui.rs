// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! GNOME user interface: main window with the 3D viewport, navigation and section display
//! modes (ROADMAP §5.3, §3.14–3.15).

use std::process::ExitCode;

use adw::prelude::*;
use gtk::gio;
use sketch_core::{OrbitMode, StandardView};
use sketch_render::SectionMode;

use crate::APP_ID;
use crate::i18n::tr;
use crate::render_cli::sample;
use crate::viewport::Viewport;

/// Runs the GTK application and returns its exit code.
pub fn run(locale: String) -> ExitCode {
    let app = adw::Application::builder().application_id(APP_ID).build();
    app.connect_activate(move |app| build_window(app, &locale));
    // GTK must not see our own command-line options.
    let code = app.run_with_args::<&str>(&["sketchlinux"]);
    ExitCode::from(u8::try_from(code.value()).unwrap_or(1))
}

fn strings(items: &[String]) -> gtk::StringList {
    let refs: Vec<&str> = items.iter().map(String::as_str).collect();
    gtk::StringList::new(&refs)
}

fn build_window(app: &adw::Application, locale: &str) {
    let t = |id: &str| tr(locale, id);
    let viewport = Viewport::new();

    // Header bar: sample object, title, main menu.
    let menu = gio::Menu::new();
    menu.append(Some(&t("About SketchLinux")), Some("app.about"));
    menu.append(Some(&t("Quit")), Some("app.quit"));
    let menu_button = gtk::MenuButton::builder()
        .icon_name("open-menu-symbolic")
        .menu_model(&menu)
        .tooltip_text(t("Main Menu"))
        .primary(true)
        .build();
    let samples = ["vase", "torus", "cylinder"];
    let sample_names: Vec<String> = ["Vase", "Torus", "Cylinder"].iter().map(|s| t(s)).collect();
    let sample_drop = gtk::DropDown::builder()
        .model(&strings(&sample_names))
        .tooltip_text(t("Sample"))
        .build();
    let header = adw::HeaderBar::builder()
        .title_widget(&adw::WindowTitle::new(&t("SketchLinux"), &t("Untitled")))
        .build();
    header.pack_start(&sample_drop);
    header.pack_end(&menu_button);

    // Navigation overlay: standard views (slerp), zoom extents, turntable.
    let nav = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .halign(gtk::Align::End)
        .valign(gtk::Align::Start)
        .margin_top(12)
        .margin_end(12)
        .css_classes(["linked", "osd"])
        .build();
    for view in [
        StandardView::Front,
        StandardView::Right,
        StandardView::Top,
        StandardView::Iso,
    ] {
        let button = gtk::Button::builder()
            .label(t(view.name()))
            .tooltip_text(t(view.name()))
            .build();
        let vp = viewport.clone();
        button.connect_clicked(move |_| vp.go_to(view));
        nav.append(&button);
    }
    let extents = gtk::Button::builder()
        .icon_name("zoom-fit-best-symbolic")
        .tooltip_text(t("Zoom extents"))
        .build();
    let vp = viewport.clone();
    extents.connect_clicked(move |_| {
        vp.state.borrow_mut().zoom_extents();
        vp.refresh();
    });
    nav.append(&extents);
    let turntable = gtk::ToggleButton::builder()
        .label(t("Turntable"))
        .tooltip_text(t("Keep Z up while orbiting"))
        .build();
    let vp = viewport.clone();
    turntable.connect_toggled(move |b| {
        vp.set_orbit_mode(if b.is_active() {
            OrbitMode::Turntable
        } else {
            OrbitMode::Trackball
        });
        vp.refresh();
    });
    nav.append(&turntable);
    let overlay = gtk::Overlay::builder().child(&viewport.area).build();
    overlay.add_overlay(&nav);

    // Context bar (ROADMAP §5.3): instruction, section display mode, slab, plane, renderer.
    // Instruction and renderer status live on the viewport so the context bar keeps its space.
    let instruction = gtk::Label::builder()
        .label(t("Drag to orbit, Shift+drag to pan, scroll to zoom"))
        .halign(gtk::Align::Start)
        .valign(gtk::Align::End)
        .margin_start(12)
        .margin_bottom(10)
        .css_classes(["dim-label"])
        .build();
    overlay.add_overlay(&instruction);
    let mode_names: Vec<String> = SectionMode::ALL.iter().map(|m| t(m.name())).collect();
    let mode_drop = gtk::DropDown::builder()
        .model(&strings(&mode_names))
        .tooltip_text(t("Section view"))
        .build();
    let height = gtk::SpinButton::with_range(-500.0, 500.0, 1.0);
    let depth = gtk::SpinButton::with_range(0.5, 500.0, 0.5);
    height.set_digits(1);
    depth.set_digits(1);
    {
        let st = viewport.state.borrow();
        height.set_value(st.slab_height);
        depth.set_value(st.slab_depth);
    }
    height.update_property(&[gtk::accessible::Property::Label(&t("Slab height"))]);
    depth.update_property(&[gtk::accessible::Property::Label(&t("Slab depth"))]);
    let set_sensitive = {
        let (h, d) = (height.clone(), depth.clone());
        move |on: bool| {
            h.set_sensitive(on);
            d.set_sensitive(on);
        }
    };
    set_sensitive(false);
    let vp = viewport.clone();
    let height_spin = height.clone();
    sample_drop.connect_selected_notify(move |d| {
        if let Some(mesh) = sample(samples[d.selected() as usize]) {
            let h = {
                let mut st = vp.state.borrow_mut();
                st.set_mesh(mesh);
                st.slab_height
            };
            height_spin.set_value(h); // keeps the context bar in sync with the new object
            vp.refresh();
        }
    });
    let vp = viewport.clone();
    mode_drop.connect_selected_notify(move |d| {
        let mode = SectionMode::ALL[d.selected() as usize];
        vp.state.borrow_mut().mode = mode;
        set_sensitive(mode != SectionMode::Off);
        vp.refresh();
    });
    let vp = viewport.clone();
    height.connect_value_changed(move |s| {
        vp.state.borrow_mut().slab_height = s.value();
        vp.refresh();
    });
    let vp = viewport.clone();
    depth.connect_value_changed(move |s| {
        vp.state.borrow_mut().slab_depth = s.value();
        vp.refresh();
    });
    let plane = gtk::Label::new(Some(&format!(
        "{}: {} (0 %, 0 %, 0 %)",
        t("Plane"),
        t("Floor plan")
    )));
    let status = gtk::Label::builder()
        .halign(gtk::Align::End)
        .valign(gtk::Align::End)
        .margin_end(12)
        .margin_bottom(10)
        .css_classes(["dim-label", "caption"])
        .build();
    overlay.add_overlay(&status);
    let spacer = gtk::Box::builder().hexpand(true).build();
    let context_bar = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(8)
        .margin_start(12)
        .margin_end(12)
        .margin_top(6)
        .margin_bottom(6)
        .build();
    context_bar.append(&gtk::Label::new(Some(&format!("{}:", t("Section view")))));
    context_bar.append(&mode_drop);
    context_bar.append(&gtk::Label::new(Some(&format!("{} [mm]", t("Height")))));
    context_bar.append(&height);
    context_bar.append(&gtk::Label::new(Some(&format!("{} [mm]", t("Depth")))));
    context_bar.append(&depth);
    context_bar.append(&gtk::Separator::new(gtk::Orientation::Vertical));
    context_bar.append(&spacer);
    context_bar.append(&plane);
    context_bar.update_property(&[gtk::accessible::Property::Label(&t("Context bar"))]);
    let vp = viewport.clone();
    let renderer_label = t("Renderer");
    viewport.connect_changed(move || {
        let st = vp.state.borrow();
        status.set_label(&format!(
            "{}: {} · {:.0} ms",
            renderer_label, st.device, st.last_frame_ms
        ));
    });

    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.set_content(Some(&overlay));
    view.add_bottom_bar(&context_bar);

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title(t("SketchLinux"))
        .default_width(1280)
        .default_height(820)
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

    // Optional start-up state for screenshots and demos.
    if let Ok(name) = std::env::var("SKETCHLINUX_SAMPLE") {
        if let Some(i) = samples.iter().position(|s| *s == name) {
            sample_drop.set_selected(i as u32);
        }
    }
    if let Ok(mode) = std::env::var("SKETCHLINUX_SECTION_MODE") {
        if let Some(i) = SectionMode::ALL
            .iter()
            .position(|m| m.name().eq_ignore_ascii_case(&mode))
        {
            mode_drop.set_selected(i as u32);
        }
    }
    window.present();
    viewport.area.grab_focus();
}
