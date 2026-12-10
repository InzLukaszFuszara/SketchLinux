// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Preferences (with the diagnostics page), the first-run welcome and the empty state with
//! the component library (ROADMAP §5.2, §5.3, §5.6).

use std::rc::Rc;

use adw::prelude::*;
use sketch_core::{OrbitMode, Unit};

use crate::settings::{Settings, StylePreference};
use crate::viewport::Viewport;

pub type Tr = Rc<dyn Fn(&str) -> String>;

/// English names of the units (message ids).
pub fn unit_name(u: Unit) -> &'static str {
    match u {
        Unit::Millimetre => "millimetres",
        Unit::Centimetre => "centimetres",
        Unit::Metre => "metres",
        Unit::Inch => "inches",
        Unit::Foot => "feet and inches",
    }
}

fn combo(title: &str, items: &[String], selected: usize) -> adw::ComboRow {
    let refs: Vec<&str> = items.iter().map(String::as_str).collect();
    adw::ComboRow::builder()
        .title(title)
        .model(&gtk::StringList::new(&refs))
        .selected(selected as u32)
        .build()
}

fn switch(title: &str, subtitle: &str, active: bool) -> adw::SwitchRow {
    adw::SwitchRow::builder()
        .title(title)
        .subtitle(subtitle)
        .active(active)
        .build()
}

/// Lines of the diagnostics page (label, value), also copied to the clipboard.
pub fn diagnostics_lines(
    viewport: &Viewport,
    window: &impl IsA<gtk::Widget>,
    tr: &dyn Fn(&str) -> String,
) -> Vec<(String, String)> {
    let st = viewport.state.borrow();
    let yes_no = |b: bool| tr(if b { "Yes" } else { "No" });
    let mut lines = vec![(tr("SketchLinux"), env!("CARGO_PKG_VERSION").to_owned())];
    match st.diagnostics() {
        Some(d) => {
            lines.push((tr("Vulkan device"), d.device));
            lines.push((tr("Device type"), tr(device_kind(&d.kind))));
            lines.push((tr("Vulkan version"), d.api_version));
            lines.push((tr("Driver"), d.driver));
            lines.push((tr("dma-buf export"), yes_no(d.dmabuf_supported)));
            if let Some(e) = d.dmabuf_error {
                lines.push((tr("dma-buf error"), e));
            }
            lines.push((tr("Wide lines"), yes_no(d.wide_lines)));
            lines.push((tr("Supersampling"), format!("{}×", d.supersampling)));
        }
        None => lines.push((
            tr("Vulkan device"),
            st.renderer_error
                .clone()
                .unwrap_or_else(|| tr("Not available")),
        )),
    }
    if let Some(t) = st.transfer {
        lines.push((tr("Frame transfer"), tr(t.name())));
    }
    lines.push((tr("Last frame"), format!("{:.1} ms", st.last_frame_ms)));
    lines.push((
        "GTK".into(),
        format!(
            "{}.{}.{}",
            gtk::major_version(),
            gtk::minor_version(),
            gtk::micro_version()
        ),
    ));
    lines.push((
        "libadwaita".into(),
        format!(
            "{}.{}.{}",
            adw::major_version(),
            adw::minor_version(),
            adw::micro_version()
        ),
    ));
    if let Some(r) = window.as_ref().native().and_then(|n| n.renderer()) {
        lines.push((tr("GTK renderer"), r.type_().name().to_owned()));
    }
    lines.push((
        tr("Display"),
        window.as_ref().display().type_().name().to_owned(),
    ));
    lines
}

/// The preferences dialog; `apply` receives every change.
pub fn preferences(
    parent: &adw::ApplicationWindow,
    settings: &Settings,
    viewport: &Viewport,
    tr: Tr,
    apply: Rc<dyn Fn(Settings)>,
    page: Option<&str>,
) {
    let t = |s: &str| tr(s);
    let dialog = adw::PreferencesDialog::builder()
        .title(t("Preferences"))
        .search_enabled(true)
        .build();
    let current = Rc::new(std::cell::RefCell::new(settings.clone()));
    let changed = {
        let (current, apply) = (current.clone(), apply.clone());
        Rc::new(move |f: &dyn Fn(&mut Settings)| {
            f(&mut current.borrow_mut());
            apply(current.borrow().clone());
        })
    };

    // General
    let general = adw::PreferencesPage::builder()
        .title(t("General"))
        .icon_name("preferences-system-symbolic")
        .name("general")
        .build();
    let units = adw::PreferencesGroup::builder().title(t("Units")).build();
    let unit_names: Vec<String> = Unit::ALL
        .iter()
        .map(|u| format!("{} — {}", u.symbol(), t(unit_name(*u))))
        .collect();
    let unit_row = combo(
        &t("Units for input and display"),
        &unit_names,
        Unit::ALL
            .iter()
            .position(|u| *u == settings.unit)
            .unwrap_or(0),
    );
    {
        let changed = changed.clone();
        unit_row.connect_selected_notify(move |r| {
            let u = Unit::ALL[r.selected() as usize];
            changed(&|s| s.unit = u);
        });
    }
    units.add(&unit_row);
    general.add(&units);
    let nav = adw::PreferencesGroup::builder()
        .title(t("Navigation"))
        .build();
    let orbit_row = combo(
        &t("Orbit"),
        &[t("Free trackball"), t("Turntable")],
        usize::from(settings.orbit_mode == OrbitMode::Turntable),
    );
    {
        let changed = changed.clone();
        orbit_row.connect_selected_notify(move |r| {
            let m = if r.selected() == 1 {
                OrbitMode::Turntable
            } else {
                OrbitMode::Trackball
            };
            changed(&|s| s.orbit_mode = m);
        });
    }
    nav.add(&orbit_row);
    let about_cursor = switch(
        &t("Orbit about the point under the cursor"),
        &t("Otherwise the view orbits about its centre"),
        settings.orbit_about_cursor,
    );
    {
        let changed = changed.clone();
        about_cursor.connect_active_notify(move |r| {
            let v = r.is_active();
            changed(&|s| s.orbit_about_cursor = v);
        });
    }
    nav.add(&about_cursor);
    general.add(&nav);
    let start = adw::PreferencesGroup::builder().title(t("Startup")).build();
    let welcome = switch(
        &t("Show the welcome tour"),
        &t("On the next start of SketchLinux"),
        !settings.welcome_shown,
    );
    {
        let changed = changed.clone();
        welcome.connect_active_notify(move |r| {
            let v = !r.is_active();
            changed(&|s| s.welcome_shown = v);
        });
    }
    start.add(&welcome);
    general.add(&start);
    dialog.add(&general);

    // Appearance
    let appearance = adw::PreferencesPage::builder()
        .title(t("Appearance"))
        .icon_name("applications-graphics-symbolic")
        .name("appearance")
        .build();
    let style = adw::PreferencesGroup::builder().title(t("Style")).build();
    let style_names: Vec<String> = StylePreference::ALL.iter().map(|s| t(s.label())).collect();
    let style_row = combo(
        &t("Colour scheme"),
        &style_names,
        StylePreference::ALL
            .iter()
            .position(|s| *s == settings.style)
            .unwrap_or(0),
    );
    {
        let changed = changed.clone();
        style_row.connect_selected_notify(move |r| {
            let v = StylePreference::ALL[r.selected() as usize];
            changed(&|s| s.style = v);
        });
    }
    style.add(&style_row);
    appearance.add(&style);
    let view = adw::PreferencesGroup::builder().title(t("3D view")).build();
    for (title, subtitle, value, set) in [
        (
            "Horizon",
            "Sky and ground behind the object",
            settings.horizon,
            (|s: &mut Settings, v| s.horizon = v) as fn(&mut Settings, bool),
        ),
        (
            "Silhouettes",
            "Outline the contour of the object",
            settings.silhouettes,
            |s: &mut Settings, v| s.silhouettes = v,
        ),
        (
            "Grid and axes",
            "Floor grid with the X, Y and Z axes",
            settings.grid,
            |s: &mut Settings, v| s.grid = v,
        ),
    ] {
        let row = switch(&t(title), &t(subtitle), value);
        let changed = changed.clone();
        row.connect_active_notify(move |r| {
            let v = r.is_active();
            changed(&|s| set(s, v));
        });
        view.add(&row);
    }
    // The floor grid: its spacing and whole width in the document unit; empty is automatic.
    let (unit, comma) = {
        let st = viewport.state.borrow();
        (st.unit, st.locale.starts_with("pl"))
    };
    for (title, value, set) in [
        (
            "Floor grid spacing",
            settings.grid_spacing,
            (|s: &mut Settings, v| s.grid_spacing = v) as fn(&mut Settings, Option<f64>),
        ),
        (
            "Floor grid size",
            settings.grid_size,
            |s: &mut Settings, v| s.grid_size = v,
        ),
    ] {
        let row = adw::EntryRow::builder()
            .title(t(title))
            .text(
                value
                    .map(|v| sketch_core::units::format_length(v, unit, 2, comma))
                    .unwrap_or_default(),
            )
            .show_apply_button(true)
            .input_purpose(gtk::InputPurpose::Number)
            .tooltip_text(t(
                "A length such as 10 mm or 1/2 m, applied with Enter; leave it empty to follow the model and the unit",
            ))
            .build();
        let changed = changed.clone();
        row.connect_apply(move |r| {
            let text = r.text();
            let value = if text.trim().is_empty() {
                Some(None)
            } else {
                sketch_core::units::parse_length(&text, unit)
                    .ok()
                    .filter(|v| v.is_finite() && *v > 0.0)
                    .map(Some)
            };
            match value {
                Some(v) => {
                    r.remove_css_class("error");
                    changed(&|s| set(s, v));
                }
                None => r.add_css_class("error"),
            }
        });
        view.add(&row);
    }
    appearance.add(&view);
    dialog.add(&appearance);

    // Diagnostics
    let diag = adw::PreferencesPage::builder()
        .title(t("Diagnostics"))
        .icon_name("utilities-system-monitor-symbolic")
        .name("diagnostics")
        .build();
    let group = adw::PreferencesGroup::builder()
        .title(t("Renderer"))
        .description(t("Include this information when you report a problem"))
        .build();
    let lines = diagnostics_lines(viewport, parent, &*tr);
    for (k, v) in &lines {
        let row = adw::ActionRow::builder()
            .title(k.as_str())
            .subtitle(v.as_str())
            .subtitle_selectable(true)
            .css_classes(["property"])
            .build();
        group.add(&row);
    }
    let copy = gtk::Button::builder()
        .label(t("Copy to clipboard"))
        .halign(gtk::Align::Center)
        .css_classes(["pill"])
        .margin_top(12)
        .build();
    {
        let (dialog, msg) = (dialog.clone(), t("Copied"));
        let text = lines
            .iter()
            .map(|(k, v)| format!("{k}: {v}"))
            .collect::<Vec<_>>()
            .join("\n");
        copy.connect_clicked(move |b| {
            b.clipboard().set_text(&text);
            let toast = adw::Toast::new(&msg);
            crate::a11y::watch_message(&dialog, &toast);
            dialog.add_toast(toast);
        });
    }
    let copy_group = adw::PreferencesGroup::new();
    copy_group.add(&copy);
    diag.add(&group);
    diag.add(&copy_group);
    dialog.add(&diag);
    if let Some(name) = page {
        dialog.set_visible_page_name(name);
    }
    dialog.present(Some(parent));
}

/// First-run welcome: three short pages about the key ideas.
pub fn welcome(parent: &adw::ApplicationWindow, tr: &dyn Fn(&str) -> String) {
    let dialog = adw::Dialog::builder()
        .title(tr("Welcome"))
        .content_width(560)
        .content_height(460)
        .build();
    let carousel = adw::Carousel::builder()
        .hexpand(true)
        .vexpand(true)
        .allow_long_swipes(false)
        .build();
    let pages = [
        (
            "◈",
            "Welcome to SketchLinux",
            "Sketch Bézier curves on tiltable planes, weave them into 3D and print the result. This short tour shows the basics.",
        ),
        (
            "⟳",
            "Look around",
            "Drag to orbit about the point under the cursor, Shift+drag to pan and scroll to zoom. Click the navigation cube for standard views; Home shows everything.",
        ),
        (
            "◿",
            "Planes and sections",
            "On the Plane tab, type the position 0; 0; 100 to lift the sketch plane by 100 % and the angles 90; 0; 0 to stand it up. On the Section tab, slabs highlight what happens inside the object.",
        ),
    ];
    for (icon, title, text) in pages {
        let page = adw::StatusPage::builder()
            .title(tr(title))
            .description(tr(text))
            .hexpand(true)
            .vexpand(true)
            .build();
        let symbol = gtk::Label::builder()
            .label(icon)
            .css_classes(["welcome-symbol"])
            .build();
        page.set_child(Some(&symbol));
        carousel.append(&page);
    }
    let dots = adw::CarouselIndicatorDots::builder()
        .carousel(&carousel)
        .build();
    let back = gtk::Button::builder()
        .label(tr("Previous"))
        .sensitive(false)
        .build();
    let next = gtk::Button::builder()
        .label(tr("Next"))
        .css_classes(["suggested-action"])
        .build();
    let (start_label, next_label) = (tr("Get Started"), tr("Next"));
    {
        let (carousel, dialog) = (carousel.clone(), dialog.clone());
        next.connect_clicked(move |_| {
            let i = carousel.position().round() as u32;
            if i + 1 >= carousel.n_pages() {
                dialog.close();
            } else {
                carousel.scroll_to(&carousel.nth_page(i + 1), true);
            }
        });
    }
    {
        let carousel = carousel.clone();
        back.connect_clicked(move |_| {
            let i = carousel.position().round() as u32;
            if i > 0 {
                carousel.scroll_to(&carousel.nth_page(i - 1), true);
            }
        });
    }
    {
        let (back, next) = (back.clone(), next.clone());
        carousel.connect_position_notify(move |c| {
            let i = c.position().round() as u32;
            back.set_sensitive(i > 0);
            next.set_label(if i + 1 >= c.n_pages() {
                &start_label
            } else {
                &next_label
            });
        });
    }
    let buttons = gtk::CenterBox::builder()
        .margin_start(12)
        .margin_end(12)
        .margin_bottom(12)
        .build();
    buttons.set_start_widget(Some(&back));
    buttons.set_center_widget(Some(&dots));
    buttons.set_end_widget(Some(&next));
    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(&carousel));
    view.add_bottom_bar(&buttons);
    dialog.set_child(Some(&view));
    dialog.set_focus(Some(&next));
    dialog.present(Some(parent));
}

/// Empty state shown over the 3D view when the document has no object yet: insert parts
/// from the component library, or start on the empty floor plan.
pub fn empty_state(tr: &dyn Fn(&str) -> String, start_empty: Rc<dyn Fn()>) -> adw::StatusPage {
    let page = adw::StatusPage::builder()
        .title(tr("Start sketching"))
        .description(tr(
            "Drag ready-made parts from the component library, or start on the empty floor plan",
        ))
        .css_classes(["empty-state"])
        .build();
    let library = gtk::Button::builder()
        .label(tr("Component library"))
        .css_classes(["pill"])
        .halign(gtk::Align::Center)
        .tooltip_text(tr(
            "Open the component library: drag a part into the 3D view",
        ))
        .build();
    library.set_action_name(Some("win.show-library"));
    let empty = gtk::Button::builder()
        .label(tr("Start on the empty floor plan"))
        .css_classes(["pill", "suggested-action"])
        .halign(gtk::Align::Center)
        .build();
    empty.connect_clicked(move |_| start_empty());
    let column = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .halign(gtk::Align::Center)
        .build();
    column.append(&library);
    column.append(&empty);
    page.set_child(Some(&column));
    page
}

/// Readable name of a Vulkan device type (`CPU` is a software renderer such as lavapipe).
fn device_kind(kind: &str) -> &str {
    match kind {
        "DISCRETE_GPU" => "Discrete GPU",
        "INTEGRATED_GPU" => "Integrated GPU",
        "VIRTUAL_GPU" => "Virtual GPU",
        "CPU" => "Software (CPU)",
        _ => "Other",
    }
}
