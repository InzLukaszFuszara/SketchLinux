// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! GNOME user interface: ribbon with UTF-8 icons and tooltips, 3D viewport, context bar with
//! the Measurements box (ROADMAP §5.3, §3.14–3.16).

use std::process::ExitCode;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, gio};
use sketch_core::units::{format_length, format_number, parse_length};
use sketch_core::{OrbitMode, Pov, StandardView, Unit};
use sketch_render::SectionMode;

use crate::APP_ID;
use crate::i18n::tr;
use crate::render_cli::sample;
use crate::viewport::Viewport;

const CSS: &str = "
.ribbon { padding: 4px 8px 6px 8px; }
.ribbon-tabs { padding: 4px 8px 0 8px; }
.ribbon-button { padding: 2px 8px; min-width: 52px; }
.ribbon-icon { font-size: 20px; }
.ribbon-group-title { font-size: 0.8em; opacity: 0.65; }
.ribbon-field { min-width: 64px; }
";

/// Runs the GTK application and returns its exit code.
pub fn run(locale: String) -> ExitCode {
    let app = adw::Application::builder().application_id(APP_ID).build();
    app.connect_startup(|_| {
        let provider = gtk::CssProvider::new();
        provider.load_from_string(CSS);
        if let Some(display) = gdk::Display::default() {
            gtk::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }
    });
    app.connect_activate(move |app| build_window(app, &locale));
    let code = app.run_with_args::<&str>(&["sketchlinux"]);
    ExitCode::from(u8::try_from(code.value()).unwrap_or(1))
}

fn strings(items: &[String]) -> gtk::StringList {
    let refs: Vec<&str> = items.iter().map(String::as_str).collect();
    gtk::StringList::new(&refs)
}

/// Ribbon button: a UTF-8 symbol above a short caption, with a tooltip.
fn ribbon_content(icon: &str, caption: &str) -> gtk::Box {
    let b = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(0)
        .build();
    b.append(
        &gtk::Label::builder()
            .label(icon)
            .css_classes(["ribbon-icon"])
            .build(),
    );
    b.append(
        &gtk::Label::builder()
            .label(caption)
            .css_classes(["caption"])
            .build(),
    );
    b
}

fn ribbon_button(icon: &str, caption: &str, tooltip: &str) -> gtk::Button {
    let button = gtk::Button::builder()
        .child(&ribbon_content(icon, caption))
        .tooltip_text(tooltip)
        .css_classes(["flat", "ribbon-button"])
        .build();
    button.update_property(&[gtk::accessible::Property::Label(caption)]);
    button
}

fn ribbon_toggle(icon: &str, caption: &str, tooltip: &str) -> gtk::ToggleButton {
    let button = gtk::ToggleButton::builder()
        .child(&ribbon_content(icon, caption))
        .tooltip_text(tooltip)
        .css_classes(["flat", "ribbon-button"])
        .build();
    button.update_property(&[gtk::accessible::Property::Label(caption)]);
    button
}

/// A ribbon group: controls in a row with a title underneath.
fn group(title: &str, widgets: &[&gtk::Widget]) -> gtk::Box {
    let row = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(2)
        .vexpand(true)
        .valign(gtk::Align::Center)
        .build();
    for w in widgets {
        row.append(*w);
    }
    let g = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(2)
        .build();
    g.append(&row);
    g.append(
        &gtk::Label::builder()
            .label(title)
            .css_classes(["ribbon-group-title"])
            .build(),
    );
    g
}

fn page(groups: &[gtk::Box]) -> gtk::Box {
    let p = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(8)
        .css_classes(["ribbon"])
        .build();
    for (i, g) in groups.iter().enumerate() {
        if i > 0 {
            p.append(&gtk::Separator::new(gtk::Orientation::Vertical));
        }
        p.append(g);
    }
    p
}

fn labelled_entry(label: &str, entry: &gtk::Entry) -> gtk::Widget {
    let b = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(2)
        .build();
    b.append(
        &gtk::Label::builder()
            .label(label)
            .css_classes(["caption"])
            .xalign(0.0)
            .build(),
    );
    b.append(entry);
    b.upcast()
}

fn build_window(app: &adw::Application, locale: &str) {
    let locale = locale.to_owned();
    let tt = Rc::new(move |id: &str| tr(&locale, id));
    let t = |id: &str| tt(id);
    let comma = tr("pl", "Floor plan") == t("Floor plan"); // Polish UI uses the decimal comma
    let viewport = Viewport::new();
    let toasts = adw::ToastOverlay::new();

    // ---------------------------------------------------------------- View tab
    let samples = ["vase", "torus", "cylinder"];
    let sample_names: Vec<String> = ["Vase", "Torus", "Cylinder"].iter().map(|s| t(s)).collect();
    let sample_drop = gtk::DropDown::builder()
        .model(&strings(&sample_names))
        .tooltip_text(t("Sample object"))
        .valign(gtk::Align::Center)
        .build();

    let mut view_buttons = Vec::new();
    for (view, icon, key) in [
        (StandardView::Front, "◧", "1"),
        (StandardView::Right, "◨", "3"),
        (StandardView::Top, "◩", "7"),
        (StandardView::Iso, "◈", "0"),
    ] {
        let b = ribbon_button(
            icon,
            &t(view.name()),
            &format!("{} ({key})", t(&format!("{} view", view.name()))),
        );
        let vp = viewport.clone();
        b.connect_clicked(move |_| vp.go_to(view));
        view_buttons.push(b);
    }
    let zoom_in = ribbon_button(
        "⊕",
        &t("Zoom in"),
        &format!("{} (+, {})", t("Zoom in"), t("mouse wheel")),
    );
    let zoom_out = ribbon_button(
        "⊖",
        &t("Zoom out"),
        &format!("{} (−, {})", t("Zoom out"), t("mouse wheel")),
    );
    let extents = ribbon_button(
        "⤢",
        &t("Zoom extents"),
        &format!("{} (Home)", t("Show the whole object")),
    );
    let vp = viewport.clone();
    zoom_in.connect_clicked(move |_| vp.zoom_at(1.25, None));
    let vp = viewport.clone();
    zoom_out.connect_clicked(move |_| vp.zoom_at(0.8, None));
    let vp = viewport.clone();
    extents.connect_clicked(move |_| {
        vp.state.borrow_mut().zoom_extents();
        vp.refresh();
    });
    let turntable = ribbon_toggle("⟳", &t("Turntable"), &t("Keep Z up while orbiting"));
    let vp = viewport.clone();
    turntable.connect_toggled(move |b| {
        vp.set_orbit_mode(if b.is_active() {
            OrbitMode::Turntable
        } else {
            OrbitMode::Trackball
        });
        vp.refresh();
    });
    let ortho = ribbon_toggle(
        "◫",
        &t("Parallel"),
        &t("Parallel projection instead of perspective"),
    );
    let vp = viewport.clone();
    ortho.connect_toggled(move |b| {
        vp.state.borrow_mut().camera.orthographic = b.is_active();
        vp.refresh();
    });
    let unit_names: Vec<String> = Unit::ALL
        .iter()
        .map(|u| format!("{} — {}", u.symbol(), t(unit_name(*u))))
        .collect();
    let unit_drop = gtk::DropDown::builder()
        .model(&strings(&unit_names))
        .tooltip_text(t("Units for input and display"))
        .valign(gtk::Align::Center)
        .build();

    let view_page = page(&[
        group(&t("Object"), &[sample_drop.upcast_ref()]),
        group(
            &t("Views"),
            &view_buttons
                .iter()
                .map(|b| b.upcast_ref::<gtk::Widget>())
                .collect::<Vec<_>>(),
        ),
        group(
            &t("Zoom"),
            &[
                zoom_in.upcast_ref(),
                zoom_out.upcast_ref(),
                extents.upcast_ref(),
            ],
        ),
        group(&t("Orbit"), &[turntable.upcast_ref(), ortho.upcast_ref()]),
        group(&t("Units"), &[unit_drop.upcast_ref()]),
    ]);

    // ---------------------------------------------------------------- Plane tab
    let pov_fields: Vec<gtk::Entry> = ["X", "Y", "Z"]
        .iter()
        .map(|axis| {
            let e = gtk::Entry::builder()
                .text("0")
                .width_chars(6)
                .input_purpose(gtk::InputPurpose::Number)
                .css_classes(["ribbon-field"])
                .tooltip_text(format!("{} {axis} [%]", t("Offset of")))
                .build();
            e.update_property(&[gtk::accessible::Property::Label(&format!("{axis} %"))]);
            e
        })
        .collect();
    let apply_pov = ribbon_button(
        "✓",
        &t("Apply"),
        &format!("{} (Enter)", t("Apply the typed percentages")),
    );
    let tilt_label = gtk::Label::builder().xalign(0.0).width_chars(28).build();
    let presets: Vec<(Pov, &str, String)> = vec![
        (Pov::FLOOR_PLAN, "▭", t("Floor plan")),
        (Pov::FRONT, "▯", t("Front")),
        (Pov::RIGHT, "◫", t("Right")),
        (Pov::new(0.0, 0.0, 100.0), "◿", t("45° slope")),
    ];
    let preset_buttons: Vec<gtk::Button> = presets
        .iter()
        .map(|(p, icon, name)| {
            ribbon_button(
                icon,
                name,
                &format!("{name}: {} %; {} %; {} %", p.x, p.y, p.z),
            )
        })
        .collect();
    let fields_box: Vec<gtk::Widget> = pov_fields
        .iter()
        .zip(["X %", "Y %", "Z %"])
        .map(|(e, l)| labelled_entry(l, e))
        .collect();
    let mut vector_widgets: Vec<&gtk::Widget> = fields_box.iter().collect();
    vector_widgets.push(apply_pov.upcast_ref());
    let plane_page = page(&[
        group(
            &t("Plane vector (percent offsets from the X axis)"),
            &vector_widgets,
        ),
        group(
            &t("Presets"),
            &preset_buttons
                .iter()
                .map(|b| b.upcast_ref::<gtk::Widget>())
                .collect::<Vec<_>>(),
        ),
        group(&t("Tilt"), &[tilt_label.upcast_ref()]),
    ]);

    // ---------------------------------------------------------------- Section tab
    let mode_icons = ["○", "◐", "◌", "◒", "▤"];
    let mut mode_buttons: Vec<gtk::ToggleButton> = Vec::new();
    for (mode, icon) in SectionMode::ALL.iter().zip(mode_icons) {
        let b = ribbon_toggle(icon, &t(mode.name()), &t(section_tooltip(*mode)));
        if let Some(first) = mode_buttons.first() {
            b.set_group(Some(first));
        }
        mode_buttons.push(b);
    }
    mode_buttons[0].set_active(true);
    let height_entry = gtk::Entry::builder()
        .width_chars(9)
        .css_classes(["ribbon-field"])
        .tooltip_text(t("Slab height, e.g. 50 mm or 2 in"))
        .build();
    let depth_entry = gtk::Entry::builder()
        .width_chars(9)
        .css_classes(["ribbon-field"])
        .tooltip_text(t("Slab depth, e.g. 16 mm or 5/8\""))
        .build();
    height_entry.update_property(&[gtk::accessible::Property::Label(&t("Slab height"))]);
    depth_entry.update_property(&[gtk::accessible::Property::Label(&t("Slab depth"))]);
    let height_w = labelled_entry(&t("Height"), &height_entry);
    let depth_w = labelled_entry(&t("Depth"), &depth_entry);
    let section_page = page(&[
        group(
            &t("Section view"),
            &mode_buttons
                .iter()
                .map(|b| b.upcast_ref::<gtk::Widget>())
                .collect::<Vec<_>>(),
        ),
        group(&t("Slab"), &[&height_w, &depth_w]),
    ]);

    let stack = gtk::Stack::builder()
        .transition_type(gtk::StackTransitionType::Crossfade)
        .build();
    stack.add_titled(&view_page, Some("view"), &t("View"));
    stack.add_titled(&plane_page, Some("plane"), &t("Plane"));
    stack.add_titled(&section_page, Some("section"), &t("Section"));
    let switcher = gtk::StackSwitcher::builder()
        .stack(&stack)
        .halign(gtk::Align::Start)
        .css_classes(["ribbon-tabs"])
        .build();
    let ribbon = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .build();
    ribbon.append(&switcher);
    ribbon.append(&stack);
    ribbon.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    ribbon.update_property(&[gtk::accessible::Property::Label(&t("Ribbon"))]);

    // ---------------------------------------------------------------- viewport overlay
    let overlay = gtk::Overlay::builder().child(&viewport.area).build();
    let instruction = gtk::Label::builder()
        .label(t("Drag to orbit, Shift+drag to pan, scroll to zoom"))
        .halign(gtk::Align::Start)
        .valign(gtk::Align::End)
        .margin_start(12)
        .margin_bottom(10)
        .css_classes(["dim-label"])
        .build();
    overlay.add_overlay(&instruction);
    let status = gtk::Label::builder()
        .halign(gtk::Align::End)
        .valign(gtk::Align::End)
        .margin_end(12)
        .margin_bottom(10)
        .css_classes(["dim-label", "caption"])
        .build();
    overlay.add_overlay(&status);

    // ---------------------------------------------------------------- context bar
    let measurements = gtk::Entry::builder().width_chars(18).placeholder_text("0; 0; 100")
        .tooltip_text(t("Measurements: type the plane vector (e.g. 0; 0; 100) or, on the Section tab, height; depth (e.g. 50 mm; 4 mm)")).build();
    measurements.update_property(&[gtk::accessible::Property::Label(&t("Measurements"))]);
    let plane_label = gtk::Label::new(None);
    let unit_label = gtk::Label::builder().css_classes(["dim-label"]).build();
    let context_bar = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(8)
        .margin_start(12)
        .margin_end(12)
        .margin_top(6)
        .margin_bottom(6)
        .build();
    context_bar.append(&gtk::Label::new(Some(&format!("{}:", t("Measurements")))));
    context_bar.append(&measurements);
    context_bar.append(&gtk::Box::builder().hexpand(true).build());
    context_bar.append(&plane_label);
    context_bar.append(&gtk::Separator::new(gtk::Orientation::Vertical));
    context_bar.append(&unit_label);
    context_bar.update_property(&[gtk::accessible::Property::Label(&t("Context bar"))]);

    // ---------------------------------------------------------------- synchronisation
    let sync = {
        let vp = viewport.clone();
        let (fields, tilt_label, plane_label, unit_label) = (
            pov_fields.clone(),
            tilt_label.clone(),
            plane_label.clone(),
            unit_label.clone(),
        );
        let (height_entry, depth_entry) = (height_entry.clone(), depth_entry.clone());
        let tt = tt.clone();
        Rc::new(move || {
            let st = vp.state.borrow();
            let p = st.plane_pov;
            for (e, v) in fields.iter().zip([p.x, p.y, p.z]) {
                e.set_text(&format_number(v, 3, comma));
                e.remove_css_class("error");
            }
            let pct = |v: f64| format!("{} %", format_number(v, 2, comma));
            let tilt = p.tilt().ok();
            let tilt_text = match tilt {
                Some(t) if t.angle_deg.abs() < 1e-9 => tt("Horizontal (floor plan)"),
                Some(tl) => {
                    let dir = tl
                        .rising_towards
                        .map(|d| direction_name(d.x, d.y))
                        .unwrap_or_else(|| tt("vertical"));
                    format!(
                        "{} {}°, {} {dir}",
                        tt("Tilt"),
                        format_number(tl.angle_deg, 1, comma),
                        tt("rising towards")
                    )
                }
                None => String::new(),
            };
            tilt_label.set_label(&tilt_text);
            let name = if p == Pov::FLOOR_PLAN {
                tt("Floor plan")
            } else {
                tt("Custom plane")
            };
            plane_label.set_label(&format!(
                "{}: {name} ({}; {}; {})",
                tt("Plane"),
                pct(p.x),
                pct(p.y),
                pct(p.z)
            ));
            unit_label.set_label(&format!("{}: {}", tt("Units"), st.unit.symbol()));
            height_entry.set_text(&format_length(st.slab_height, st.unit, 2, comma));
            depth_entry.set_text(&format_length(st.slab_depth, st.unit, 2, comma));
        })
    };
    sync();

    let show_error = {
        let toasts = toasts.clone();
        move |message: String| {
            toasts.add_toast(adw::Toast::builder().title(message).timeout(4).build())
        }
    };

    // Typed plane vector: three fields, Enter in any of them or the ✓ button applies.
    let apply_fields = {
        let (vp, fields, sync, show_error, tt) = (
            viewport.clone(),
            pov_fields.clone(),
            sync.clone(),
            show_error.clone(),
            tt.clone(),
        );
        Rc::new(move || {
            let text = fields
                .iter()
                .map(|e| e.text().to_string())
                .collect::<Vec<_>>()
                .join(";");
            match Pov::parse(&text) {
                Ok(p) if p.plane_normal().is_ok() => {
                    vp.state.borrow_mut().plane_pov = p;
                    sync();
                    vp.refresh();
                }
                Ok(_) => {
                    fields.iter().for_each(|e| e.add_css_class("error"));
                    show_error(tt("The vector has zero length"));
                }
                Err(e) => {
                    fields.iter().for_each(|e| e.add_css_class("error"));
                    show_error(tt(&e.to_string()));
                }
            }
        })
    };
    for e in &pov_fields {
        let f = apply_fields.clone();
        e.connect_activate(move |_| f());
    }
    let f = apply_fields.clone();
    apply_pov.connect_clicked(move |_| f());
    for (button, (pov, _, _)) in preset_buttons.iter().zip(presets.clone()) {
        let (vp, sync) = (viewport.clone(), sync.clone());
        button.connect_clicked(move |_| {
            vp.state.borrow_mut().plane_pov = pov;
            sync();
            vp.refresh();
        });
    }

    // Slab height and depth with units.
    for (entry, is_height) in [(height_entry.clone(), true), (depth_entry.clone(), false)] {
        let (vp, sync, show_error, tt) = (
            viewport.clone(),
            sync.clone(),
            show_error.clone(),
            tt.clone(),
        );
        entry.connect_activate(move |e| {
            let unit = vp.state.borrow().unit;
            match parse_length(&e.text(), unit) {
                Ok(mm) if is_height || mm > 0.0 => {
                    {
                        let mut st = vp.state.borrow_mut();
                        if is_height {
                            st.slab_height = mm
                        } else {
                            st.slab_depth = mm
                        }
                    }
                    sync();
                    vp.refresh();
                }
                _ => {
                    e.add_css_class("error");
                    show_error(tt("Not a length"));
                }
            }
        });
    }

    // Measurements box: plane vector, or "height; depth" on the Section tab.
    {
        let (vp, sync, show_error, tt, stack) = (
            viewport.clone(),
            sync.clone(),
            show_error.clone(),
            tt.clone(),
            stack.clone(),
        );
        measurements.connect_activate(move |e| {
            let text = e.text().to_string();
            let on_section = stack.visible_child_name().as_deref() == Some("section");
            if on_section {
                let unit = vp.state.borrow().unit;
                let parts: Vec<&str> = text.split(';').collect();
                let lengths: Result<Vec<f64>, _> =
                    parts.iter().map(|p| parse_length(p, unit)).collect();
                match lengths.as_deref() {
                    Ok([h]) => vp.state.borrow_mut().slab_height = *h,
                    Ok([h, d]) if *d > 0.0 => {
                        let mut st = vp.state.borrow_mut();
                        st.slab_height = *h;
                        st.slab_depth = *d;
                    }
                    _ => return show_error(tt("Not a length")),
                }
            } else {
                match Pov::parse(&text) {
                    Ok(p) if p.plane_normal().is_ok() => vp.state.borrow_mut().plane_pov = p,
                    Ok(_) => return show_error(tt("The vector has zero length")),
                    Err(err) => return show_error(tt(&err.to_string())),
                }
            }
            e.set_text("");
            sync();
            vp.refresh();
        });
    }

    for (i, b) in mode_buttons.iter().enumerate() {
        let vp = viewport.clone();
        b.connect_toggled(move |b| {
            if b.is_active() {
                vp.state.borrow_mut().mode = SectionMode::ALL[i];
                vp.refresh();
            }
        });
    }
    {
        let (vp, sync) = (viewport.clone(), sync.clone());
        unit_drop.connect_selected_notify(move |d| {
            vp.state.borrow_mut().unit = Unit::ALL[d.selected() as usize];
            sync();
            vp.refresh();
        });
    }
    {
        let (vp, sync) = (viewport.clone(), sync.clone());
        sample_drop.connect_selected_notify(move |d| {
            if let Some(mesh) = sample(samples[d.selected() as usize]) {
                vp.state.borrow_mut().set_mesh(mesh);
                sync();
                vp.refresh();
            }
        });
    }
    {
        let vp = viewport.clone();
        let renderer_label = t("Renderer");
        viewport.connect_changed(move || {
            let st = vp.state.borrow();
            let zoom = format_length(st.camera.distance, st.unit, 1, comma);
            status.set_label(&format!(
                "{renderer_label}: {} · {:.0} ms · ⟷ {zoom}",
                st.device, st.last_frame_ms
            ));
        });
    }

    // ---------------------------------------------------------------- window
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

    toasts.set_child(Some(&overlay));
    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.add_top_bar(&ribbon);
    view.set_content(Some(&toasts));
    view.add_bottom_bar(&context_bar);
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title(t("SketchLinux"))
        .default_width(1280)
        .default_height(860)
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
    let env = |k: &str| std::env::var(k).ok();
    if let Some(name) = env("SKETCHLINUX_SAMPLE") {
        if let Some(i) = samples.iter().position(|s| *s == name) {
            sample_drop.set_selected(i as u32);
        }
    }
    if let Some(mode) = env("SKETCHLINUX_SECTION_MODE") {
        if let Some(i) = SectionMode::ALL
            .iter()
            .position(|m| m.name().eq_ignore_ascii_case(&mode))
        {
            mode_buttons[i].set_active(true);
        }
    }
    if let Some(u) = env("SKETCHLINUX_UNIT").and_then(|u| Unit::from_symbol(&u)) {
        unit_drop.set_selected(Unit::ALL.iter().position(|x| *x == u).unwrap_or(0) as u32);
    }
    if let Some(text) = env("SKETCHLINUX_PLANE") {
        if let Ok(p) = Pov::parse(&text) {
            viewport.state.borrow_mut().plane_pov = p;
            sync();
        }
    }
    if let Some(tab) = env("SKETCHLINUX_TAB") {
        stack.set_visible_child_name(&tab);
    }
    window.present();
    viewport.area.grab_focus();
}

fn unit_name(u: Unit) -> &'static str {
    match u {
        Unit::Millimetre => "millimetres",
        Unit::Centimetre => "centimetres",
        Unit::Metre => "metres",
        Unit::Inch => "inches",
        Unit::Foot => "feet and inches",
    }
}

fn section_tooltip(m: SectionMode) -> &'static str {
    match m {
        SectionMode::Off => "Normal display; the slab is not shown",
        SectionMode::Highlight => "Highlight the slab inside the object, dim the rest",
        SectionMode::XRay => "See through the object; the slab stays opaque",
        SectionMode::Cut => "Hide everything above the slab",
        SectionMode::Slab => "Show only the slab",
    }
}

fn direction_name(x: f64, y: f64) -> String {
    let axis = |v: f64, pos: &str, neg: &str| {
        if v >= 0.0 {
            pos.to_string()
        } else {
            neg.to_string()
        }
    };
    if x.abs() > 0.92 {
        axis(x, "+X", "−X")
    } else if y.abs() > 0.92 {
        axis(y, "+Y", "−Y")
    } else {
        format!("{}{}", axis(x, "+X", "−X"), axis(y, "+Y", "−Y"))
    }
}
