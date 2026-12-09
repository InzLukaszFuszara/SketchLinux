// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! GNOME user interface (ROADMAP §5): header bar with the command palette, ribbon with UTF-8
//! symbols, captions, tooltips, Alt+letter tabs and collapsing, 3D viewport with the navigation
//! cube, inspector sidebar, context bar with the Measurements box, adaptive breakpoints,
//! preferences, keyboard shortcuts, first-run welcome and the empty state.

use std::cell::{Cell, RefCell};
use std::process::ExitCode;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, gio};
use sketch_core::units::{format_length, format_number, parse_length, parse_length_or_percent};
use sketch_core::{CubeView, METRE_PRESETS, OrbitMode, Pov, PovEntry, StandardView, Unit};
use sketch_render::{SectionMode, Theme};

use crate::APP_ID;
use crate::commands::Commands;
use crate::dialogs::{self, unit_name};
use crate::files::{self, Files};
use crate::i18n::{tr, trn};
use crate::inspector::{Inspector, selection_summary};
use crate::navcube::NavCube;
use crate::panels;
use crate::physics::Physics;
use crate::settings::{Settings, StylePreference};
use crate::viewport::Viewport;
use sketch_doc::{Kind, Operator, PickMethod};

mod modify;
mod ribbon;
mod soft;

/// Translates a plural pair for a count.
type Plural = dyn Fn(&str, &str, u64) -> String;

const CSS: &str = "
.ribbon { padding: 4px 8px 6px 8px; }
.ribbon-tabs { padding: 4px 8px 0 8px; }
.ribbon-arrow { min-width: 24px; padding: 0 2px; border-radius: 0; background: alpha(@window_bg_color, 0.92); }
.ribbon-arrow:hover { background: mix(@window_bg_color, @window_fg_color, 0.08); }
.ribbon-button { padding: 2px 8px; min-width: 52px; }
.ribbon-icon { font-size: 20px; }
.ribbon-group-title { font-size: 0.8em; opacity: 0.65; }
.ribbon-field { min-width: 64px; }
.welcome-symbol { font-size: 72px; opacity: 0.8; }
.empty-state { background: alpha(@view_bg_color, 0.92); }
.viewport-hint { background: alpha(@view_bg_color, 0.75); border-radius: 6px; padding: 2px 8px; }
";

/// Runs the GTK application and returns its exit code.
pub fn run(locale: String, file: Option<std::path::PathBuf>) -> ExitCode {
    let mut flags = gio::ApplicationFlags::empty();
    if std::env::var_os("SKETCHLINUX_A11Y_REPORT").is_some() {
        // Reports run beside a user's open window; never hand over to it.
        flags |= gio::ApplicationFlags::NON_UNIQUE;
    }
    let app = adw::Application::builder()
        .application_id(APP_ID)
        .flags(flags)
        .build();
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
    app.connect_activate(move |app| build_window(app, &locale, file.clone()));
    let code = app.run_with_args::<&str>(&["sketchlinux"]);
    ExitCode::from(u8::try_from(code.value()).unwrap_or(1))
}

fn strings(items: &[String]) -> gtk::StringList {
    let refs: Vec<&str> = items.iter().map(String::as_str).collect();
    gtk::StringList::new(&refs)
}

/// Ribbon button content: a UTF-8 symbol above a short caption.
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
            .css_classes(["caption", "ribbon-caption"])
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
        .halign(gtk::Align::Center)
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
    g.update_property(&[gtk::accessible::Property::Label(title)]);
    g
}

/// A ribbon page, centred in the window; scrolls sideways with arrows when the window is too
/// narrow (ROADMAP §5.4).
fn page(tr: &dyn Fn(&str) -> String, groups: &[gtk::Box]) -> gtk::Overlay {
    let p = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(8)
        .halign(gtk::Align::Center)
        .css_classes(["ribbon"])
        .build();
    for (i, g) in groups.iter().enumerate() {
        if i > 0 {
            p.append(&gtk::Separator::new(gtk::Orientation::Vertical));
        }
        p.append(g);
    }
    ribbon::scrolling(&p, tr)
}

fn labelled_entry(label: &str, entry: &gtk::Entry) -> gtk::Widget {
    let b = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(2)
        .build();
    b.append(
        &gtk::Label::builder()
            .label(label)
            .css_classes(["caption", "ribbon-caption"])
            .xalign(0.0)
            .build(),
    );
    b.append(entry);
    b.upcast()
}

/// All descendants carrying a CSS class (captions hidden on narrow windows).
fn find_with_class(root: &gtk::Widget, class: &str, out: &mut Vec<gtk::Widget>) {
    if root.has_css_class(class) {
        out.push(root.clone());
    }
    let mut child = root.first_child();
    while let Some(c) = child {
        find_with_class(&c, class, out);
        child = c.next_sibling();
    }
}

#[allow(clippy::too_many_lines)]
fn build_window(app: &adw::Application, locale: &str, file: Option<std::path::PathBuf>) {
    let locale_owned = locale.to_owned();
    let tt: Rc<dyn Fn(&str) -> String> = {
        let l = locale_owned.clone();
        Rc::new(move |id: &str| tr(&l, id))
    };
    let tn: Rc<Plural> = {
        let l = locale_owned.clone();
        Rc::new(move |one: &str, many: &str, n: u64| trn(&l, one, many, n))
    };
    let t = |id: &str| tt(id);
    let comma = tr("pl", "Floor plan") == t("Floor plan"); // Polish UI uses the decimal comma
    let settings = Rc::new(RefCell::new(Settings::load()));
    let viewport = Viewport::new();
    viewport.state.borrow_mut().locale = locale_owned.clone();
    let toasts = adw::ToastOverlay::new();
    let commands = Commands::default();
    let empty_dismissed = Rc::new(Cell::new(false));
    let syncing = Rc::new(Cell::new(false));
    // Set once the window exists; opening samples asks about unsaved changes through it.
    let files_cell: Rc<RefCell<Option<Files>>> = Rc::default();

    // ---------------------------------------------------------------- settings → view
    let style_manager = adw::StyleManager::default();
    let apply_settings: Rc<dyn Fn()> = {
        let (vp, settings, sm) = (viewport.clone(), settings.clone(), style_manager.clone());
        Rc::new(move || {
            let s = settings.borrow();
            sm.set_color_scheme(match s.style {
                StylePreference::System => adw::ColorScheme::Default,
                StylePreference::Light => adw::ColorScheme::ForceLight,
                StylePreference::Dark => adw::ColorScheme::ForceDark,
            });
            {
                let mut st = vp.state.borrow_mut();
                st.horizon = s.horizon;
                st.silhouettes = s.silhouettes;
                st.grid = s.grid;
                st.orbit_about_cursor = s.orbit_about_cursor;
                st.theme = if sm.is_dark() {
                    Theme::Dark
                } else {
                    Theme::Light
                };
            }
            vp.set_orbit_mode(s.orbit_mode);
        })
    };
    if let Ok(scheme) = std::env::var("SKETCHLINUX_THEME") {
        settings.borrow_mut().style = match scheme.as_str() {
            "dark" => StylePreference::Dark,
            "light" => StylePreference::Light,
            _ => StylePreference::System,
        };
    }
    apply_settings();
    {
        let vp = viewport.clone();
        style_manager.connect_dark_notify(move |sm| {
            vp.state.borrow_mut().theme = if sm.is_dark() {
                Theme::Dark
            } else {
                Theme::Light
            };
            vp.refresh();
        });
    }

    // ---------------------------------------------------------------- View tab
    let new_button = ribbon_button(
        "▢",
        &t("New"),
        &format!("{} (Ctrl+N)", t("New empty document")),
    );
    new_button.set_action_name(Some("win.new"));
    // Ready-made objects come from the component library (it replaced the sample files).
    let library_button = ribbon_button(
        "⊞",
        &t("Library"),
        &t("Open the component library: drag a part into the 3D view"),
    );
    library_button.set_action_name(Some("win.show-library"));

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
        b.set_action_name(Some(&format!("win.view-{}", view.name().to_lowercase())));
        view_buttons.push(b);
    }
    let zoom_in = ribbon_button(
        "⊕",
        &t("Zoom in"),
        &format!("{} (+, {})", t("Zoom in"), t("mouse wheel")),
    );
    zoom_in.set_action_name(Some("win.zoom-in"));
    let zoom_out = ribbon_button(
        "⊖",
        &t("Zoom out"),
        &format!("{} (−, {})", t("Zoom out"), t("mouse wheel")),
    );
    zoom_out.set_action_name(Some("win.zoom-out"));
    let extents = ribbon_button(
        "⤢",
        &t("Zoom extents"),
        &format!("{} (Home)", t("Show the whole object")),
    );
    extents.set_action_name(Some("win.zoom-extents"));
    let turntable = ribbon_toggle("⟳", &t("Turntable"), &t("Keep Z up while orbiting"));
    turntable.set_active(settings.borrow().orbit_mode == OrbitMode::Turntable);
    {
        let (vp, settings) = (viewport.clone(), settings.clone());
        turntable.connect_toggled(move |b| {
            let mode = if b.is_active() {
                OrbitMode::Turntable
            } else {
                OrbitMode::Trackball
            };
            settings.borrow_mut().orbit_mode = mode;
            settings.borrow().save();
            vp.set_orbit_mode(mode);
            vp.refresh();
        });
    }
    let ortho = ribbon_toggle(
        "◫",
        &t("Parallel"),
        &format!("{} (5)", t("Parallel projection instead of perspective")),
    );
    {
        let vp = viewport.clone();
        ortho.connect_toggled(move |b| {
            vp.state.borrow_mut().camera.orthographic = b.is_active();
            vp.refresh();
        });
    }
    let unit_names: Vec<String> = Unit::ALL
        .iter()
        .map(|u| format!("{} — {}", u.symbol(), t(unit_name(*u))))
        .collect();
    let unit_drop = gtk::DropDown::builder()
        .model(&strings(&unit_names))
        .tooltip_text(t("Units for input and display"))
        .valign(gtk::Align::Center)
        .selected(
            Unit::ALL
                .iter()
                .position(|u| *u == settings.borrow().unit)
                .unwrap_or(0) as u32,
        )
        .build();
    unit_drop.update_property(&[gtk::accessible::Property::Label(&t("Units"))]);

    let view_page = page(
        &t,
        &[
            group(
                &t("Document"),
                &[new_button.upcast_ref(), library_button.upcast_ref()],
            ),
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
        ],
    );

    // ---------------------------------------------------------------- Plane tab
    // Position of the plane's origin in percent of the scale of 100 % along the world axes,
    // and its angles about them in degrees ([MATH-2.9]).
    let axis_field = |tooltip: String, label: String| {
        let e = gtk::Entry::builder()
            .text("0")
            .width_chars(6)
            .input_purpose(gtk::InputPurpose::Number)
            .css_classes(["ribbon-field"])
            .tooltip_text(tooltip)
            .build();
        e.update_property(&[gtk::accessible::Property::Label(&label)]);
        e
    };
    let pov_fields: Vec<gtk::Entry> = ["X", "Y", "Z"]
        .iter()
        .map(|axis| {
            axis_field(
                format!(
                    "{} {axis} [%] (Enter)",
                    t("Position of the plane's origin in percent of the scale of 100 % along")
                ),
                format!("{} {axis} %", t("Position")),
            )
        })
        .collect();
    let apply_pov = ribbon_button(
        "✓",
        &t("Apply"),
        &format!("{} (Enter)", t("Move the origin to the typed percentages")),
    );
    let angle_fields: Vec<gtk::Entry> = ["X", "Y", "Z"]
        .iter()
        .map(|axis| {
            axis_field(
                format!(
                    "{} {axis} [°] (Enter)",
                    t("Angle of the plane about its origin, turning about the world axis")
                ),
                format!("{} {axis} °", t("Angle")),
            )
        })
        .collect();
    let apply_angles = ribbon_button(
        "✓",
        &t("Turn"),
        &format!(
            "{} (Enter)",
            t("Turn the plane by the typed angles: about X, then Y, then Z")
        ),
    );
    let tilt_label = gtk::Label::builder().xalign(0.0).width_chars(28).build();
    let presets: Vec<(glam::DVec3, &str, &str, String)> = vec![
        (glam::DVec3::ZERO, "▭", "floor", t("Floor plan")),
        (glam::DVec3::new(90.0, 0.0, 0.0), "▯", "front", t("Front")),
        (glam::DVec3::new(90.0, 0.0, 90.0), "◫", "right", t("Right")),
        (
            glam::DVec3::new(0.0, -45.0, 0.0),
            "◿",
            "slope",
            t("45° slope"),
        ),
    ];
    let preset_buttons: Vec<gtk::Button> = presets
        .iter()
        .map(|(a, icon, key, name)| {
            let b = ribbon_button(icon, name, &format!("{name}: {}°; {}°; {}°", a.x, a.y, a.z));
            b.set_action_name(Some(&format!("win.plane-{key}")));
            b
        })
        .collect();
    let fields_box: Vec<gtk::Widget> = pov_fields
        .iter()
        .zip(["X %", "Y %", "Z %"])
        .map(|(e, l)| labelled_entry(l, e))
        .collect();
    let mut angle_widgets: Vec<gtk::Widget> = angle_fields
        .iter()
        .zip(["X °", "Y °", "Z °"])
        .map(|(e, l)| labelled_entry(l, e))
        .collect();
    angle_widgets.push(apply_angles.clone().upcast());
    // Scale of 100 % (ROADMAP §3.1): a length in any unit, with metre presets.
    let scale_entry = gtk::Entry::builder()
        .width_chars(9)
        .css_classes(["ribbon-field"])
        .tooltip_text(t(
            "Scale of 100 %: the length that 100 % stands for (any unit, e.g. 2 m)",
        ))
        .build();
    scale_entry.update_property(&[gtk::accessible::Property::Label(&t("Scale of 100 %"))]);
    let scale_menu = gio::Menu::new();
    for (i, &mm) in METRE_PRESETS.iter().enumerate() {
        scale_menu.append(
            Some(&format_length(mm, Unit::Metre, 1, comma)),
            Some(&format!("win.scale-preset-{i}")),
        );
    }
    let scale_presets = gtk::MenuButton::builder()
        .icon_name("pan-down-symbolic")
        .menu_model(&scale_menu)
        .tooltip_text(t("Metre presets of the scale of 100 %"))
        .valign(gtk::Align::End)
        .build();
    scale_presets.update_property(&[gtk::accessible::Property::Label(&t(
        "Metre presets of the scale of 100 %",
    ))]);
    let scale_box = gtk::Box::builder().spacing(2).build();
    scale_box.append(&labelled_entry("100 % =", &scale_entry));
    scale_box.append(&scale_presets);
    let mut vector_widgets: Vec<&gtk::Widget> = fields_box.iter().collect();
    vector_widgets.push(scale_box.upcast_ref());
    vector_widgets.push(apply_pov.upcast_ref());
    // Origin, view and named planes (ROADMAP §7 M3.3).
    let origin_entry = gtk::Entry::builder()
        .width_chars(16)
        .css_classes(["ribbon-field"])
        .tooltip_text(t(
            "Origin of the plane: x; y; z in any unit, e.g. 0; 0; 3 m (Enter)",
        ))
        .build();
    origin_entry.update_property(&[gtk::accessible::Property::Label(&t("Plane origin"))]);
    let pick_origin = ribbon_toggle(
        "⌖",
        &t("Pick origin"),
        &t("Click a point in the 3D view to place the origin (snaps to vertices and faces)"),
    );
    let look_button = ribbon_button(
        "⊡",
        &t("Look at plane"),
        &format!(
            "{} (Shift+V)",
            t("Look straight at the plane, U to the right")
        ),
    );
    look_button.set_action_name(Some("win.look-at-plane"));
    let grid_toggle = ribbon_toggle(
        "#",
        &t("Plane grid"),
        &t("Show the grid of the active plane"),
    );
    grid_toggle.set_active(true);
    let gizmo_toggle = ribbon_toggle(
        "✥",
        &t("Gizmo"),
        &t(
            "Show the plane gizmo: drag the arrows to move the origin, the rings to tilt; Shift+arrows on the keyboard",
        ),
    );
    gizmo_toggle.set_active(true);
    let planes_model = gtk::StringList::new(&[]);
    let planes_drop = gtk::DropDown::builder()
        .model(&planes_model)
        .tooltip_text(t("Named planes: choose one to make it active"))
        .valign(gtk::Align::End)
        .build();
    planes_drop.update_property(&[gtk::accessible::Property::Label(&t("Named planes"))]);
    let plane_ids: Rc<RefCell<Vec<sketch_doc::Id>>> = Rc::default();
    let plane_name_entry = gtk::Entry::builder()
        .width_chars(8)
        .css_classes(["ribbon-field"])
        .placeholder_text(t("Name"))
        .tooltip_text(t("Name of the plane to save"))
        .build();
    plane_name_entry.update_property(&[gtk::accessible::Property::Label(&t(
        "Name of the plane to save",
    ))]);
    let save_plane = ribbon_button(
        "＋",
        &t("Save plane"),
        &t("Save the active plane under the name"),
    );
    let delete_plane = ribbon_button(
        "－",
        &t("Delete plane"),
        &t("Delete the active named plane; the floor plan stays"),
    );
    // Not an action name: the button greys out on the floor plan, which the action cannot.
    delete_plane.connect_clicked(|b| {
        let _ = b.activate_action("win.delete-plane", None);
    });
    let origin_box = labelled_entry(&t("Origin"), &origin_entry);
    // Size of the active plane: width; height in any unit or in percent of its scale.
    let size_entry = gtk::Entry::builder()
        .width_chars(14)
        .css_classes(["ribbon-field"])
        .placeholder_text(t("auto"))
        .tooltip_text(t(
            "Size of the active plane: width; height, e.g. 2 m; 1 m or 50 %; 50 %; empty or auto sizes it to the model (Enter)",
        ))
        .build();
    size_entry.update_property(&[gtk::accessible::Property::Label(&t("Plane size"))]);
    let size_box = labelled_entry(&t("Width; height"), &size_entry);
    let planes_box = gtk::Box::builder().spacing(2).build();
    planes_box.append(&planes_drop);
    planes_box.append(&labelled_entry(&t("Name"), &plane_name_entry));
    let plane_page = page(
        &t,
        &[
            group(
                &t("Position (percent of the scale of 100 %)"),
                &vector_widgets,
            ),
            group(&t("Angles"), &angle_widgets.iter().collect::<Vec<_>>()),
            group(
                &t("Origin"),
                &[
                    origin_box.upcast_ref(),
                    pick_origin.upcast_ref(),
                    gizmo_toggle.upcast_ref(),
                ],
            ),
            group(
                &t("View"),
                &[look_button.upcast_ref(), grid_toggle.upcast_ref()],
            ),
            group(&t("Size"), &[size_box.upcast_ref()]),
            group(
                &t("Named planes"),
                &[
                    planes_box.upcast_ref(),
                    save_plane.upcast_ref(),
                    delete_plane.upcast_ref(),
                ],
            ),
            group(
                &t("Presets"),
                &preset_buttons
                    .iter()
                    .map(|b| b.upcast_ref::<gtk::Widget>())
                    .collect::<Vec<_>>(),
            ),
            group(&t("Tilt"), &[tilt_label.upcast_ref()]),
        ],
    );

    // ---------------------------------------------------------------- Section tab
    let mode_icons = ["○", "◐", "◌", "◒", "▤"];
    let mut mode_buttons: Vec<gtk::ToggleButton> = Vec::new();
    for (mode, icon) in SectionMode::ALL.iter().zip(mode_icons) {
        let b = ribbon_toggle(
            icon,
            &t(mode.name()),
            &format!("{} (Ctrl+M: {})", t(section_tooltip(*mode)), t("next mode")),
        );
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
    // Slab vector, placement, isolate and moves (ROADMAP §7 M3.5).
    let slab_vector_entry = gtk::Entry::builder()
        .width_chars(14)
        .css_classes(["ribbon-field"])
        .tooltip_text(t(
            "Slab vector: x; y; z in %, may add the origin, e.g. -100; -100; 0 or origin 0; 0; 50 (Enter)",
        ))
        .build();
    slab_vector_entry.update_property(&[gtk::accessible::Property::Label(&t("Slab vector"))]);
    let slab_vector_w = labelled_entry(&t("Vector"), &slab_vector_entry);
    let centred_toggle = ribbon_toggle(
        "⊟",
        &t("Centred"),
        &t("The slab reaches half its depth to each side of its plane"),
    );
    let in_front_toggle = ribbon_toggle(
        "⊏",
        &t("In front"),
        &t("The slab reaches its whole depth in front of its plane"),
    );
    in_front_toggle.set_group(Some(&centred_toggle));
    centred_toggle.set_active(true);
    let isolate_toggle = ribbon_toggle("◻", &t("Isolate"), &t("Draw only what is inside the slab"));
    let slice_back = ribbon_button(
        "⇤",
        &t("Slice back"),
        &format!("{} ([)", t("Step the slab back by its depth")),
    );
    slice_back.set_action_name(Some("win.slice-back"));
    let slice_forward = ribbon_button(
        "⇥",
        &t("Slice forward"),
        &format!("{} (])", t("Step the slab through the model by its depth")),
    );
    slice_forward.set_action_name(Some("win.slice-forward"));
    let follow_view = ribbon_button(
        "⊙",
        &t("Follow view"),
        &t("Turn the slab to face the camera"),
    );
    follow_view.set_action_name(Some("win.slab-follow-view"));
    let select_slab = ribbon_button(
        "⬚",
        &t("Select in slab"),
        &format!(
            "{} (Shift+S)",
            t("Add everything inside the slab to the selection, with the filter")
        ),
    );
    select_slab.set_action_name(Some("win.select-in-slab"));
    let add_section_plane = ribbon_button(
        "⊘",
        &t("Add section plane"),
        &t(
            "Keep a cut through the model at the slab, or at the active plane while the slab is off; switch it on and off in the outliner",
        ),
    );
    add_section_plane.set_action_name(Some("win.add-section-plane"));
    let section_page = page(
        &t,
        &[
            group(
                &t("Section view"),
                &mode_buttons
                    .iter()
                    .map(|b| b.upcast_ref::<gtk::Widget>())
                    .collect::<Vec<_>>(),
            ),
            group(&t("Slab"), &[&height_w, &depth_w, &slab_vector_w]),
            group(
                &t("Placement"),
                &[
                    centred_toggle.upcast_ref(),
                    in_front_toggle.upcast_ref(),
                    isolate_toggle.upcast_ref(),
                ],
            ),
            group(
                &t("Move"),
                &[
                    slice_back.upcast_ref(),
                    slice_forward.upcast_ref(),
                    follow_view.upcast_ref(),
                ],
            ),
            group(&t("Pick"), &[select_slab.upcast_ref()]),
            group(&t("Section planes"), &[add_section_plane.upcast_ref()]),
        ],
    );

    // ---------------------------------------------------------------- Select tab
    let mut filter_buttons: Vec<(gtk::ToggleButton, Vec<Kind>)> = Vec::new();
    for (icon, label, tip, kinds) in [
        ("•", "Vertices", "Pick only vertices", vec![Kind::Vertex]),
        ("╱", "Edges", "Pick only edges", vec![Kind::Edge]),
        ("▱", "Faces", "Pick only faces", vec![Kind::Face]),
        (
            "◫",
            "Objects",
            "Pick only bodies, groups and components",
            vec![Kind::Body, Kind::Group, Kind::Instance],
        ),
    ] {
        filter_buttons.push((
            ribbon_toggle(
                icon,
                &t(label),
                &format!("{} ({})", t(tip), t("none on: every kind")),
            ),
            kinds,
        ));
    }
    let filter_buttons = Rc::new(filter_buttons);
    for (b, _) in filter_buttons.iter() {
        let (vp, fb, syncing) = (viewport.clone(), filter_buttons.clone(), syncing.clone());
        b.connect_toggled(move |_| {
            if syncing.get() {
                return;
            }
            let kinds: Vec<Kind> = fb
                .iter()
                .filter(|(b, _)| b.is_active())
                .flat_map(|(_, k)| k.iter().copied())
                .collect();
            vp.state.borrow_mut().doc.selection.filter = sketch_doc::Filter::of(kinds);
            vp.notify_document();
        });
    }
    let operator_names = ["Replace", "Add", "Subtract", "Toggle", "Intersect"];
    let sticky_drop = gtk::DropDown::builder()
        .model(&strings(
            &operator_names.iter().map(|o| t(o)).collect::<Vec<_>>(),
        ))
        .tooltip_text(t("Operator used by clicks without modifiers (sticky mode)"))
        .valign(gtk::Align::Center)
        .build();
    sticky_drop.update_property(&[gtk::accessible::Property::Label(&t("Sticky operator"))]);
    {
        let (vp, syncing) = (viewport.clone(), syncing.clone());
        sticky_drop.connect_selected_notify(move |d| {
            if syncing.get() {
                return;
            }
            let op = match d.selected() {
                1 => Some(Operator::Add),
                2 => Some(Operator::Subtract),
                3 => Some(Operator::Toggle),
                4 => Some(Operator::Intersect),
                _ => None,
            };
            vp.state.borrow_mut().doc.selection.sticky = op;
            vp.notify_document();
        });
    }
    let mut select_buttons = Vec::new();
    for (icon, label, tip, action) in [
        (
            "■",
            "All",
            "Select everything the filter allows (Ctrl+A)",
            "select-all",
        ),
        ("□", "None", "Clear the selection (Esc)", "clear-selection"),
        (
            "◩",
            "Invert",
            "Select everything not selected (Ctrl+I)",
            "select-invert",
        ),
        (
            "⊞",
            "Grow",
            "Add one ring of neighbours (Ctrl+])",
            "select-grow",
        ),
        (
            "⊟",
            "Shrink",
            "Remove the outer ring (Ctrl+[)",
            "select-shrink",
        ),
        (
            "⛓",
            "Connected",
            "Add everything connected",
            "select-connected",
        ),
        (
            "?",
            "Query",
            "Select by a query, e.g. face.area < 1 mm² (Ctrl+F)",
            "select-query",
        ),
    ] {
        let b = ribbon_button(icon, &t(label), &t(tip));
        b.set_action_name(Some(&format!("win.{action}")));
        select_buttons.push(b);
    }
    let box_toggle = ribbon_toggle(
        "⬚",
        &t("Box select"),
        &format!(
            "{} (B)",
            t("Drag a rectangle to select: left to right encloses, right to left crosses")
        ),
    );
    {
        let vp = viewport.clone();
        box_toggle.connect_toggled(move |b| {
            let changed = {
                let mut st = vp.state.borrow_mut();
                let changed = st.box_select != b.is_active();
                st.box_select = b.is_active();
                changed
            };
            if changed {
                vp.refresh();
            }
        });
        let (vp, b) = (viewport.clone(), box_toggle.clone());
        viewport.connect_changed(move || {
            let on = vp.state.borrow().box_select;
            if b.is_active() != on {
                b.set_active(on);
            }
        });
    }
    let soft_group = {
        let toasts = toasts.clone();
        let error: Rc<dyn Fn(String)> = Rc::new(move |message: String| {
            toasts.add_toast(adw::Toast::builder().title(message).timeout(4).build());
        });
        soft::soft_group(&viewport, &tt, comma, error)
    };
    let select_page = page(
        &t,
        &[
            group(
                &t("Pick"),
                &filter_buttons
                    .iter()
                    .map(|(b, _)| b.upcast_ref::<gtk::Widget>())
                    .collect::<Vec<_>>(),
            ),
            group(&t("Operator"), &[sticky_drop.upcast_ref()]),
            group(
                &t("Select"),
                &select_buttons
                    .iter()
                    .map(|b| b.upcast_ref::<gtk::Widget>())
                    .collect::<Vec<_>>(),
            ),
            group(&t("Region"), &[box_toggle.upcast_ref()]),
            soft_group,
        ],
    );

    // ---------------------------------------------------------------- Modify tab
    let (frame_group, frame_label, tools_group, copy_toggle) = {
        let toasts = toasts.clone();
        let error: Rc<dyn Fn(String)> = Rc::new(move |message: String| {
            toasts.add_toast(adw::Toast::builder().title(message).timeout(4).build());
        });
        let (frame, label) = modify::frame_group(&viewport, &tt, comma, error.clone());
        let (tools, copy) = modify::tools_group(&viewport, &tt, error);
        (frame, label, tools, copy)
    };
    frame_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    let modify_page = page(&t, &[tools_group, frame_group]);

    // ---------------------------------------------------------------- ribbon
    let stack = gtk::Stack::builder()
        .transition_type(gtk::StackTransitionType::Crossfade)
        .build();
    // Underlined letters are the Alt+letter shortcuts of the tabs (ROADMAP §5.3).
    for (child, name, title) in [
        (view_page.upcast_ref::<gtk::Widget>(), "view", "_View"),
        (plane_page.upcast_ref(), "plane", "_Plane"),
        (section_page.upcast_ref(), "section", "_Section"),
        (select_page.upcast_ref(), "select", "Se_lect"),
        (modify_page.upcast_ref(), "modify", "_Modify"),
    ] {
        let p = stack.add_titled(child, Some(name), &t(title));
        p.set_use_underline(true);
    }
    let switcher = gtk::StackSwitcher::builder()
        .stack(&stack)
        .halign(gtk::Align::Center)
        .hexpand(true)
        .css_classes(["ribbon-tabs"])
        .build();
    let collapse_button = gtk::ToggleButton::builder()
        .label("⌃")
        .css_classes(["flat", "circular"])
        .valign(gtk::Align::Center)
        .margin_end(8)
        .tooltip_text(format!(
            "{} (Ctrl+F1, {})",
            t("Collapse the ribbon to its tabs"),
            t("or double-click a tab")
        ))
        .build();
    collapse_button.update_property(&[gtk::accessible::Property::Label(&t("Collapse the ribbon"))]);
    // On narrow windows the tabs become a menu (the breakpoints below swap them).
    let tab_menu = ribbon::tab_menu(
        &stack,
        &[
            ("view", t("_View")),
            ("plane", t("_Plane")),
            ("section", t("_Section")),
            ("select", t("Se_lect")),
            ("modify", t("_Modify")),
        ],
        &t,
    );
    // The tabs are centred in the window, whatever sits at the ends of the row.
    let tab_row = gtk::CenterBox::builder()
        .start_widget(&tab_menu)
        .center_widget(&switcher)
        .end_widget(&collapse_button)
        .build();
    let ribbon = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .build();
    ribbon.append(&tab_row);
    ribbon.append(&stack);
    ribbon.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    ribbon.update_property(&[gtk::accessible::Property::Label(&t("Ribbon"))]);
    {
        let stack = stack.clone();
        collapse_button.connect_toggled(move |b| {
            stack.set_visible(!b.is_active());
            b.set_label(if b.is_active() { "⌄" } else { "⌃" });
        });
    }
    {
        // Double-click a tab to collapse or expand the ribbon.
        let click = gtk::GestureClick::new();
        click.set_propagation_phase(gtk::PropagationPhase::Capture);
        let b = collapse_button.clone();
        click.connect_pressed(move |_, n, _, _| {
            if n == 2 {
                b.set_active(!b.is_active());
            }
        });
        switcher.add_controller(click);
        // Choosing a tab of a collapsed ribbon shows it again.
        let b = collapse_button.clone();
        stack.connect_visible_child_notify(move |_| b.set_active(false));
    }

    // ---------------------------------------------------------------- viewport overlay
    let overlay = gtk::Overlay::builder().child(&viewport.widget).build();
    viewport
        .widget
        .update_property(&[gtk::accessible::Property::Label(&t("3D view"))]);
    let cube = NavCube::new(&viewport, tt.clone());
    overlay.add_overlay(&cube.area);
    // Hint and renderer status share one strip so that long translations never overlap.
    let instruction = gtk::Label::builder()
        .label(t(
            "Drag to orbit, Shift+drag to pan, scroll to zoom, click to select",
        ))
        .xalign(0.0)
        .hexpand(true)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .css_classes(["dim-label", "viewport-hint"])
        .build();
    let status = gtk::Label::builder()
        .ellipsize(gtk::pango::EllipsizeMode::Start)
        .hexpand(true)
        .xalign(1.0)
        .css_classes(["dim-label", "caption", "viewport-hint"])
        .build();
    let hint_strip = gtk::Box::builder()
        .spacing(12)
        .valign(gtk::Align::End)
        .margin_start(12)
        .margin_end(12)
        .margin_bottom(10)
        .can_target(false)
        .build();
    hint_strip.append(&instruction);
    hint_strip.append(&status);
    overlay.add_overlay(&hint_strip);
    let load_sample: Rc<dyn Fn(&str)> = {
        let (vp, tt, files_cell) = (viewport.clone(), tt.clone(), files_cell.clone());
        Rc::new(move |name: &str| {
            let (vp, tt, name) = (vp.clone(), tt.clone(), name.to_owned());
            let load = move || {
                if let Some(doc) = sketch_doc::samples::document(&name) {
                    let mut title = name.clone();
                    title[..1].make_ascii_uppercase();
                    vp.state.borrow_mut().set_document(doc, &tt(&title), None);
                    vp.refresh();
                    vp.notify_document();
                }
            };
            let files = files_cell.borrow().clone();
            match files {
                Some(f) => f.confirm_discard(Box::new(load)),
                None => load(),
            }
        })
    };
    let start_empty: Rc<dyn Fn()> = {
        let (vp, dismissed) = (viewport.clone(), empty_dismissed.clone());
        Rc::new(move || {
            dismissed.set(true);
            vp.refresh();
        })
    };
    let empty = dialogs::empty_state(&*tt, start_empty.clone());
    overlay.add_overlay(&empty);

    // ---------------------------------------------------------------- context bar
    let measurements = gtk::Entry::builder().width_chars(18).placeholder_text("0; 0; 100")
        .tooltip_text(t("Measurements: type the position of the plane's origin in percent of 100 % (e.g. 0; 0; 100), with the scale of 100 % (0; 0; 100; 2 m), only the scale (100 % = 2 m) or the angles (angles 90; 0; 0); on the Section tab, height; depth (e.g. 50 mm; 4 mm)")).build();
    measurements.update_property(&[gtk::accessible::Property::Label(&t("Measurements"))]);
    let plane_label = gtk::Label::builder()
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .build();
    let selection_label = gtk::Label::builder()
        .css_classes(["dim-label"])
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .build();
    let section_label = gtk::Label::builder()
        .css_classes(["dim-label", "context-detail"])
        .build();
    // The open groups and components (*Table › Leg*), hidden at the top level (M3.12).
    let breadcrumbs_label = gtk::Label::builder()
        .css_classes(["heading"])
        .ellipsize(gtk::pango::EllipsizeMode::Start)
        .tooltip_text(t("Editing in place: Esc or a click outside closes it"))
        .visible(false)
        .build();
    let unit_label = gtk::Label::builder()
        .css_classes(["dim-label", "context-detail"])
        .build();
    let context_bar = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(8)
        .margin_start(12)
        .margin_end(12)
        .margin_top(6)
        .margin_bottom(6)
        .build();
    let measurements_title = gtk::Label::new(Some(&format!("{}:", t("Measurements"))));
    context_bar.append(&measurements_title);
    context_bar.append(&measurements);
    context_bar.append(&gtk::Box::builder().hexpand(true).build());
    context_bar.append(&breadcrumbs_label);
    context_bar.append(&selection_label);
    context_bar.append(&gtk::Separator::new(gtk::Orientation::Vertical));
    context_bar.append(&plane_label);
    for label in [&frame_label, &section_label, &unit_label] {
        context_bar.append(
            &gtk::Separator::builder()
                .orientation(gtk::Orientation::Vertical)
                .css_classes(["context-detail"])
                .build(),
        );
        context_bar.append(label);
    }
    context_bar.update_property(&[gtk::accessible::Property::Label(&t("Context bar"))]);

    // ---------------------------------------------------------------- inspector
    let panels_changed: Rc<dyn Fn()> = {
        let vp = viewport.clone();
        Rc::new(move || {
            vp.refresh();
            vp.notify_document();
        })
    };
    let new_inspector = {
        let (vp, tt, changed) = (viewport.clone(), tt.clone(), panels_changed.clone());
        move || {
            let physics = Physics::new(&vp, tt.clone(), comma, changed.clone());
            Inspector::new(tt.clone(), comma, physics)
        }
    };
    let inspector = new_inspector();
    let outliner = panels::Outliner::new(&viewport, tt.clone(), panels_changed.clone());
    let history = panels::HistoryPanel::new(&viewport, tt.clone(), panels_changed.clone());
    let timeline = panels::TimelineStrip::new(&viewport, tt.clone(), panels_changed.clone());
    let library = {
        let toasts = toasts.clone();
        let error: Rc<dyn Fn(String)> = Rc::new(move |message: String| {
            toasts.add_toast(adw::Toast::builder().title(message).timeout(4).build());
        });
        crate::library_panel::LibraryPanel::new(
            &viewport,
            tt.clone(),
            settings.clone(),
            panels_changed.clone(),
            error,
        )
    };
    library.connect_drop(&viewport.widget);
    let side_stack = adw::ViewStack::builder().vexpand(true).build();
    for (widget, name, title, icon) in [
        (
            inspector.widget.upcast_ref::<gtk::Widget>(),
            "properties",
            "Properties",
            "document-properties-symbolic",
        ),
        (
            outliner.widget.upcast_ref(),
            "outliner",
            "Outliner",
            "view-list-symbolic",
        ),
        (
            history.widget.upcast_ref(),
            "history",
            "History",
            "document-open-recent-symbolic",
        ),
        (
            library.widget.upcast_ref(),
            "library",
            "Library",
            "package-x-generic-symbolic",
        ),
    ] {
        side_stack.add_titled_with_icon(widget, Some(name), &t(title), icon);
    }
    let side_switcher = adw::ViewSwitcher::builder()
        .stack(&side_stack)
        .policy(adw::ViewSwitcherPolicy::Narrow)
        .margin_start(6)
        .margin_end(6)
        .margin_top(6)
        .build();
    let sidebar = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .build();
    sidebar.append(&side_switcher);
    sidebar.append(&side_stack);
    {
        let (o, h, tl, vp) = (
            outliner.clone(),
            history.clone(),
            timeline.clone(),
            viewport.clone(),
        );
        let refresh = move || {
            o.update();
            h.update();
            tl.update();
            tl.widget.set_visible(vp.state.borrow().doc.parametric);
        };
        refresh();
        viewport.connect_document(refresh);
    }
    let split = adw::OverlaySplitView::builder()
        .sidebar_position(gtk::PackType::End)
        .sidebar(&sidebar)
        .min_sidebar_width(260.0)
        .max_sidebar_width(340.0)
        .show_sidebar(std::env::var("SKETCHLINUX_INSPECTOR").as_deref() != Ok("0"))
        .build();
    toasts.set_child(Some(&overlay));
    split.set_content(Some(&toasts));

    // ---------------------------------------------------------------- synchronisation
    let sync = {
        let vp = viewport.clone();
        let scale_entry = scale_entry.clone();
        let size_entry = size_entry.clone();
        let angle_fields = angle_fields.clone();
        let (fields, tilt_label, plane_label, unit_label, section_label) = (
            pov_fields.clone(),
            tilt_label.clone(),
            plane_label.clone(),
            unit_label.clone(),
            section_label.clone(),
        );
        let (height_entry, depth_entry) = (height_entry.clone(), depth_entry.clone());
        let (slab_vector_entry, centred_toggle, in_front_toggle, isolate_toggle) = (
            slab_vector_entry.clone(),
            centred_toggle.clone(),
            in_front_toggle.clone(),
            isolate_toggle.clone(),
        );
        let delete_plane = delete_plane.clone();
        let (origin_entry, planes_model, planes_drop, plane_ids) = (
            origin_entry.clone(),
            planes_model.clone(),
            planes_drop.clone(),
            plane_ids.clone(),
        );
        let (mode_buttons, unit_drop, syncing) =
            (mode_buttons.clone(), unit_drop.clone(), syncing.clone());
        let tt = tt.clone();
        Rc::new(move || {
            let st = vp.state.borrow();
            // Controls follow the document (undo, open, timeline edits) without re-applying.
            syncing.set(true);
            if let Some(i) = SectionMode::ALL.iter().position(|m| *m == st.mode)
                && !mode_buttons[i].is_active()
            {
                mode_buttons[i].set_active(true);
            }
            let unit_index = Unit::ALL.iter().position(|u| *u == st.unit).unwrap_or(0) as u32;
            if unit_drop.selected() != unit_index {
                unit_drop.set_selected(unit_index);
            }
            // Named planes, in id order (the floor plan first).
            let planes: Vec<(sketch_doc::Id, String)> = st
                .doc
                .state()
                .planes
                .iter()
                .map(|(id, p)| (*id, tt(&p.name)))
                .collect();
            if *plane_ids.borrow() != planes.iter().map(|p| p.0).collect::<Vec<_>>()
                || (0..planes_model.n_items())
                    .filter_map(|i| planes_model.string(i))
                    .map(|s| s.to_string())
                    .ne(planes.iter().map(|p| p.1.clone()))
            {
                let names: Vec<&str> = planes.iter().map(|p| p.1.as_str()).collect();
                planes_model.splice(0, planes_model.n_items(), &names);
                *plane_ids.borrow_mut() = planes.iter().map(|p| p.0).collect();
            }
            let active = st.doc.state().active_plane;
            delete_plane.set_sensitive(active != sketch_doc::FLOOR_PLAN);
            if let Some(i) = plane_ids.borrow().iter().position(|id| *id == active)
                && planes_drop.selected() != i as u32
            {
                planes_drop.set_selected(i as u32);
            }
            syncing.set(false);
            let o = st.plane_origin;
            if !origin_entry.has_focus() {
                origin_entry.set_text(&format!(
                    "{}; {}; {}",
                    format_length(o.x, st.unit, 2, comma),
                    format_length(o.y, st.unit, 2, comma),
                    format_length(o.z, st.unit, 2, comma)
                ));
            }
            origin_entry.remove_css_class("error");
            let plane = st.doc.active_plane();
            let p = plane.origin_percent();
            for (e, v) in fields.iter().zip([p.x, p.y, p.z]) {
                if !e.has_focus() {
                    e.set_text(&format_number(v, 3, comma));
                }
                e.remove_css_class("error");
            }
            let a = plane.angles;
            for (e, v) in angle_fields.iter().zip([a.x, a.y, a.z]) {
                if !e.has_focus() {
                    e.set_text(&format_number(v, 3, comma));
                }
                e.remove_css_class("error");
            }
            scale_entry.set_text(&format_length(st.plane_scale, st.unit, 3, comma));
            scale_entry.remove_css_class("error");
            if !size_entry.has_focus() {
                size_entry.set_text(&plane.size.map_or(String::new(), |s| {
                    format!(
                        "{}; {}",
                        format_length(s.x, st.unit, 2, comma),
                        format_length(s.y, st.unit, 2, comma)
                    )
                }));
            }
            size_entry.remove_css_class("error");
            let pct = |v: f64| format!("{} %", format_number(v, 2, comma));
            let tilt_text = match plane.pov().tilt().ok() {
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
            let name = tt(&st.doc.active_plane().name);
            let deg = |v: f64| format!("{}°", format_number(v, 2, comma));
            plane_label.set_label(&format!(
                "{}: {name} ({}; {}; {} · {}; {}; {})",
                tt("Plane"),
                pct(p.x),
                pct(p.y),
                pct(p.z),
                deg(a.x),
                deg(a.y),
                deg(a.z)
            ));
            section_label.set_label(&format!("{}: {}", tt("Section"), tt(st.mode.name())));
            unit_label.set_label(&format!("{}: {}", tt("Units"), st.unit.symbol()));
            height_entry.set_text(&format_length(st.slab_height, st.unit, 2, comma));
            depth_entry.set_text(&format_length(st.slab_depth, st.unit, 2, comma));
            let section = &st.doc.state().section;
            if !slab_vector_entry.has_focus() {
                let v = section.pov;
                slab_vector_entry.set_text(&format!(
                    "{}; {}; {}",
                    format_number(v.x, 2, comma),
                    format_number(v.y, 2, comma),
                    format_number(v.z, 2, comma)
                ));
            }
            slab_vector_entry.remove_css_class("error");
            syncing.set(true);
            match section.placement {
                sketch_core::SlabMode::Centred => centred_toggle.set_active(true),
                sketch_core::SlabMode::InFront => in_front_toggle.set_active(true),
            }
            isolate_toggle.set_active(section.isolate);
            syncing.set(false);
        })
    };
    sync();
    {
        let s = sync.clone();
        viewport.connect_document(move || s());
        // Selection controls follow the document's filter and sticky operator.
        let (vp, fb, sticky_drop, syncing) = (
            viewport.clone(),
            filter_buttons.clone(),
            sticky_drop.clone(),
            syncing.clone(),
        );
        viewport.connect_document(move || {
            let (filter, sticky) = {
                let st = vp.state.borrow();
                (st.doc.selection.filter.clone(), st.doc.selection.sticky)
            };
            syncing.set(true);
            for (b, kinds) in fb.iter() {
                let on = !filter.0.is_empty() && kinds.iter().all(|k| filter.0.contains(k));
                if b.is_active() != on {
                    b.set_active(on);
                }
            }
            let i = match sticky {
                None | Some(Operator::Replace) => 0,
                Some(Operator::Add) => 1,
                Some(Operator::Subtract) => 2,
                Some(Operator::Toggle) => 3,
                Some(Operator::Intersect) => 4,
            };
            if sticky_drop.selected() != i {
                sticky_drop.set_selected(i);
            }
            syncing.set(false);
        });
    }

    let show_error = {
        let toasts = toasts.clone();
        move |message: String| {
            toasts.add_toast(adw::Toast::builder().title(message).timeout(4).build())
        }
    };

    // Typed position (percent of 100 %) and angles (degrees): three fields each, Enter in any
    // of them or their ✓ button applies.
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
            let r = match Pov::parse(&text) {
                Ok(p) => vp
                    .state
                    .borrow_mut()
                    .set_plane_origin_percent(glam::DVec3::new(p.x, p.y, p.z))
                    .map_err(|e| e.message_id().to_owned()),
                Err(e) => Err(e.to_string()),
            };
            match r {
                Ok(()) => {
                    sync();
                    vp.refresh();
                    vp.notify_document();
                    vp.announce_plane();
                }
                Err(message) => {
                    fields.iter().for_each(|e| e.add_css_class("error"));
                    show_error(tt(&message));
                }
            }
        })
    };
    let apply_angle_fields = {
        let (vp, fields, sync, show_error, tt) = (
            viewport.clone(),
            angle_fields.clone(),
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
            let r = match sketch_core::parse_angles(&text) {
                Some(a) => vp
                    .state
                    .borrow_mut()
                    .set_plane_angles(a)
                    .map_err(|e| e.message_id().to_owned()),
                None => Err("Enter three angles in degrees, e.g. 0; 45; 0".to_owned()),
            };
            match r {
                Ok(()) => {
                    sync();
                    vp.refresh();
                    vp.notify_document();
                    vp.announce_plane();
                }
                Err(message) => {
                    fields.iter().for_each(|e| e.add_css_class("error"));
                    show_error(tt(&message));
                }
            }
        })
    };
    for e in &angle_fields {
        let f = apply_angle_fields.clone();
        e.connect_activate(move |_| f());
    }
    {
        let f = apply_angle_fields.clone();
        apply_angles.connect_clicked(move |_| f());
    }
    for e in &pov_fields {
        let f = apply_fields.clone();
        e.connect_activate(move |_| f());
    }
    let f = apply_fields.clone();
    apply_pov.connect_clicked(move |_| f());

    // Plane origin: "x; y; z" in any unit (also "origin …").
    {
        let (vp, sync, show_error, tt) = (
            viewport.clone(),
            sync.clone(),
            show_error.clone(),
            tt.clone(),
        );
        origin_entry.connect_activate(move |e| {
            let unit = vp.state.borrow().unit;
            let text = e.text().to_string();
            let origin = sketch_core::pov::parse_point(&text, unit).or_else(|| {
                PovEntry::parse(&text, unit)
                    .ok()
                    .and_then(|entry| entry.origin)
            });
            match origin.map(|o| vp.state.borrow_mut().set_plane_origin(o, false)) {
                Some(Ok(())) => {
                    sync();
                    vp.refresh();
                    vp.notify_document();
                    vp.announce_plane();
                }
                Some(Err(err)) => {
                    e.add_css_class("error");
                    show_error(tt(err.message_id()));
                }
                None => {
                    e.add_css_class("error");
                    show_error(tt(&sketch_core::PovParseError::Origin.to_string()));
                }
            }
        });
    }
    {
        let vp = viewport.clone();
        pick_origin.connect_toggled(move |b| {
            vp.state.borrow_mut().pick_origin = b.is_active();
            if b.is_active() {
                vp.widget.grab_focus();
            }
        });
        // The toggle follows the viewport: the click that places the origin ends picking.
        let (vp, b) = (viewport.clone(), pick_origin.clone());
        viewport.connect_document(move || {
            let picking = vp.state.borrow().pick_origin;
            if b.is_active() != picking {
                b.set_active(picking);
            }
        });
    }
    {
        let vp = viewport.clone();
        grid_toggle.connect_toggled(move |b| {
            vp.state.borrow_mut().plane_grid = b.is_active();
            vp.refresh();
        });
    }
    // The gizmo shows while the Plane tab is open.
    let update_gizmo: Rc<dyn Fn()> = {
        let (vp, stack, toggle) = (viewport.clone(), stack.clone(), gizmo_toggle.clone());
        Rc::new(move || {
            // On the Section tab the gizmo moves and turns the slab while a mode is on.
            let tab = stack.visible_child_name();
            let on_slab =
                tab.as_deref() == Some("section") && vp.state.borrow().mode != SectionMode::Off;
            // On the Modify tab it moves and turns the tool frame.
            let on_frame = tab.as_deref() == Some("modify");
            let show =
                toggle.is_active() && (tab.as_deref() == Some("plane") || on_slab || on_frame);
            let changed = {
                let st = vp.state.borrow();
                st.gizmo != show || st.slab_gizmo != on_slab || st.frame_gizmo != on_frame
            };
            if changed {
                {
                    let mut st = vp.state.borrow_mut();
                    st.gizmo = show;
                    st.slab_gizmo = on_slab;
                    st.frame_gizmo = on_frame;
                }
                vp.refresh();
                if on_slab {
                    vp.announce_slab();
                } else {
                    vp.announce_plane();
                }
            }
        })
    };
    {
        let f = update_gizmo.clone();
        gizmo_toggle.connect_toggled(move |_| f());
        let f = update_gizmo.clone();
        stack.connect_visible_child_notify(move |_| f());
        let f = update_gizmo.clone();
        viewport.connect_document(move || f());
        update_gizmo();
    }
    {
        let (vp, ids, syncing, sync) = (
            viewport.clone(),
            plane_ids.clone(),
            syncing.clone(),
            sync.clone(),
        );
        planes_drop.connect_selected_notify(move |d| {
            if syncing.get() {
                return;
            }
            let id = ids.borrow().get(d.selected() as usize).copied();
            if let Some(id) = id {
                let r = vp.state.borrow_mut().activate_plane(id);
                if let Err(e) = r {
                    eprintln!("{}", e.message_id());
                }
                sync();
                vp.refresh();
                vp.notify_document();
                vp.announce_plane();
            }
        });
    }
    let save_active_plane: Rc<dyn Fn()> = {
        let (vp, sync, entry, tt) = (
            viewport.clone(),
            sync.clone(),
            plane_name_entry.clone(),
            tt.clone(),
        );
        Rc::new(move || {
            let mut name = entry.text().trim().to_owned();
            if name.is_empty() {
                let n = vp.state.borrow().doc.state().planes.len();
                name = format!("{} {n}", tt("Plane"));
            }
            let r = vp.state.borrow_mut().save_plane_as(&name);
            match r {
                Ok(_) => entry.set_text(""),
                Err(e) => eprintln!("{}", e.message_id()),
            }
            sync();
            vp.refresh();
            vp.notify_document();
        })
    };
    {
        let f = save_active_plane.clone();
        save_plane.connect_clicked(move |_| f());
        let f = save_active_plane.clone();
        plane_name_entry.connect_activate(move |_| f());
    }

    // Size of the active plane: "2 m; 1 m", "50 %; 50 %", "1 m" (a square) or "auto".
    {
        let (vp, sync, show_error, tt) = (
            viewport.clone(),
            sync.clone(),
            show_error.clone(),
            tt.clone(),
        );
        size_entry.connect_activate(move |e| {
            let result = vp.state.borrow_mut().set_plane_size_text(&e.text());
            match result {
                Ok(()) => {
                    sync();
                    vp.refresh();
                    vp.notify_document();
                }
                Err(err) => {
                    e.add_css_class("error");
                    show_error(tt(err.message_id()));
                }
            }
        });
    }

    // Scale of 100 %: "2 m", "3' 6\"", "100 % = 2 m" or "scale 2 m".
    {
        let (vp, sync, show_error, tt) = (
            viewport.clone(),
            sync.clone(),
            show_error.clone(),
            tt.clone(),
        );
        scale_entry.connect_activate(move |e| {
            let unit = vp.state.borrow().unit;
            let text = e.text().to_string();
            let scale = if text.contains('%') || text.trim().chars().any(char::is_alphabetic) {
                PovEntry::parse(&text, unit)
                    .ok()
                    .and_then(|entry| entry.scale)
            } else {
                None
            }
            .or_else(|| parse_length(&text, unit).ok());
            let result = match scale {
                Some(mm) => vp.state.borrow_mut().set_plane_scale(mm),
                None => Err(sketch_doc::DocError::Pov(sketch_core::PovError::Scale)),
            };
            match result {
                Ok(()) => {
                    sync();
                    vp.refresh();
                    vp.notify_document();
                }
                Err(err) => {
                    e.add_css_class("error");
                    show_error(tt(err.message_id()));
                }
            }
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
            let (unit, scale) = {
                let st = vp.state.borrow();
                (st.unit, st.plane_scale)
            };
            match parse_length_or_percent(&e.text(), unit, scale) {
                Ok(mm) if is_height || mm > 0.0 => {
                    {
                        let mut st = vp.state.borrow_mut();
                        let _ = if is_height {
                            st.set_section(None, Some(mm), None, false)
                        } else {
                            st.set_section(None, None, Some(mm), false)
                        };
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
        let (vp, sync, show_error, tt, stack, copy_toggle) = (
            viewport.clone(),
            sync.clone(),
            show_error.clone(),
            tt.clone(),
            stack.clone(),
            copy_toggle.clone(),
        );
        measurements.connect_activate(move |e| {
            let text = e.text().to_string();
            let on_section = stack.visible_child_name().as_deref() == Some("section");
            let on_modify = stack.visible_child_name().as_deref() == Some("modify");
            let tool = vp.state.borrow().tool.clone();
            let for_frame = matches!(
                sketch_core::FrameEntry::parse(&text, vp.state.borrow().unit, 1.0),
                Ok(sketch_core::FrameEntry::Pov(_)
                    | sketch_core::FrameEntry::Scale(_)
                    | sketch_core::FrameEntry::Origin(_))
            );
            if on_modify && tool != "select" && !for_frame {
                // A transform tool: the value is its amount in the tool frame (ROADMAP §3.13).
                let (unit, frame) = {
                    let st = vp.state.borrow();
                    (st.unit, st.doc.state().tool_frame())
                };
                let r = sketch_doc::TransformKind::parse(&tool, &text, unit, &frame)
                    .map_err(str::to_owned)
                    .and_then(|kind| {
                        vp.state
                            .borrow_mut()
                            .transform(kind, copy_toggle.is_active())
                    });
                if let Err(err) = r {
                    return show_error(tt(&err));
                }
                e.set_text("");
                sync();
                vp.refresh();
                vp.notify_document();
                return;
            }
            if on_modify {
                // The tool frame: "u; w; n" moves its origin in frame coordinates, "pov 0 0
                // 100" overrides its vector, "100 % = 2 m" sets its scale (ROADMAP §3.13).
                let (unit, frame) = {
                    let st = vp.state.borrow();
                    (st.unit, st.doc.state().tool_frame())
                };
                let entry = match sketch_core::FrameEntry::parse(&text, unit, frame.scale) {
                    Ok(entry) => entry,
                    Err(err) => return show_error(tt(&err.to_string())),
                };
                let r = vp.state.borrow_mut().edit_tool_frame(
                    |f| match entry {
                        sketch_core::FrameEntry::Coords(local) => {
                            if let Some(fr) = frame.frame() {
                                f.origin = fr.to_world(local);
                            }
                        }
                        sketch_core::FrameEntry::Pov(pov) => {
                            f.pov = pov;
                            f.source = sketch_doc::FrameSource::Typed;
                        }
                        sketch_core::FrameEntry::Scale(mm) => f.scale = mm,
                        sketch_core::FrameEntry::Origin(o) => f.origin = o,
                    },
                    false,
                );
                if let Err(err) = r {
                    return show_error(tt(err.message_id()));
                }
                e.set_text("");
                sync();
                vp.refresh();
                vp.notify_document();
                return;
            }
            if on_section {
                let (unit, scale) = {
                    let st = vp.state.borrow();
                    (st.unit, st.plane_scale)
                };
                let parts: Vec<&str> = text.split(';').collect();
                let lengths: Result<Vec<f64>, _> = parts
                    .iter()
                    .map(|p| parse_length_or_percent(p, unit, scale))
                    .collect();
                let result = match lengths.as_deref() {
                    Ok([h]) => vp
                        .state
                        .borrow_mut()
                        .set_section(None, Some(*h), None, false),
                    Ok([h, d]) if *d > 0.0 => {
                        vp.state
                            .borrow_mut()
                            .set_section(None, Some(*h), Some(*d), false)
                    }
                    _ => return show_error(tt("Not a length")),
                };
                if let Err(e) = result {
                    return show_error(tt(e.message_id()));
                }
            } else {
                // "0; 0; 100", "0; 0; 100; 2 m", "100 % = 2 m" or "scale 2 m".
                let unit = vp.state.borrow().unit;
                match PovEntry::parse(&text, unit) {
                    Ok(entry) => {
                        if let Err(err) = vp.state.borrow_mut().set_plane_entry(entry) {
                            return show_error(tt(err.message_id()));
                        }
                    }
                    Err(err) => return show_error(tt(&err.to_string())),
                }
            }
            e.set_text("");
            sync();
            vp.refresh();
        });
    }

    // Slab vector: "-100; -100; 0" turns the slab about its reference point; "origin 0; 0; 50"
    // moves it.
    {
        let (vp, sync, show_error, tt) = (
            viewport.clone(),
            sync.clone(),
            show_error.clone(),
            tt.clone(),
        );
        slab_vector_entry.connect_activate(move |e| {
            let unit = vp.state.borrow().unit;
            let entry = match PovEntry::parse(&e.text(), unit) {
                Ok(entry) if entry.pov.is_some() || entry.origin.is_some() => entry,
                Ok(_) => {
                    e.add_css_class("error");
                    return show_error(tt("Type the slab vector, e.g. -100; -100; 0"));
                }
                Err(err) => {
                    e.add_css_class("error");
                    return show_error(tt(&err.to_string()));
                }
            };
            if let Some(pov) = entry.pov
                && let Err(err) = pov.plane_normal()
            {
                e.add_css_class("error");
                return show_error(tt(&err.to_string()));
            }
            let r = vp.state.borrow_mut().edit_section(
                |s| {
                    if let Some(pov) = entry.pov {
                        if let Some(f) = s.frame() {
                            s.origin = f.origin;
                            s.height = 0.0;
                        }
                        s.pov = pov;
                    }
                    if let Some(o) = entry.origin {
                        s.origin = o;
                        s.height = 0.0;
                    }
                },
                false,
            );
            if let Err(err) = r {
                return show_error(tt(err.message_id()));
            }
            sync();
            vp.refresh();
            vp.notify_document();
            vp.announce_slab();
        });
    }
    for (toggle, placement) in [
        (&centred_toggle, sketch_core::SlabMode::Centred),
        (&in_front_toggle, sketch_core::SlabMode::InFront),
    ] {
        let (vp, sync, syncing) = (viewport.clone(), sync.clone(), syncing.clone());
        toggle.connect_toggled(move |b| {
            if b.is_active() && !syncing.get() {
                let _ = vp
                    .state
                    .borrow_mut()
                    .edit_section(|s| s.placement = placement, false);
                sync();
                vp.refresh();
                vp.notify_document();
                vp.announce_slab();
            }
        });
    }
    {
        let (vp, sync, syncing) = (viewport.clone(), sync.clone(), syncing.clone());
        isolate_toggle.connect_toggled(move |b| {
            if !syncing.get() {
                let on = b.is_active();
                let _ = vp
                    .state
                    .borrow_mut()
                    .edit_section(|s| s.isolate = on, false);
                sync();
                vp.refresh();
                vp.notify_document();
                vp.announce_slab();
            }
        });
    }
    for (i, b) in mode_buttons.iter().enumerate() {
        let (vp, sync, syncing) = (viewport.clone(), sync.clone(), syncing.clone());
        b.connect_toggled(move |b| {
            if b.is_active() && !syncing.get() {
                let _ =
                    vp.state
                        .borrow_mut()
                        .set_section(Some(SectionMode::ALL[i]), None, None, false);
                sync();
                vp.refresh();
                vp.notify_document();
                vp.announce_slab();
            }
        });
    }
    {
        let (vp, sync, settings, syncing) = (
            viewport.clone(),
            sync.clone(),
            settings.clone(),
            syncing.clone(),
        );
        unit_drop.connect_selected_notify(move |d| {
            if syncing.get() {
                return;
            }
            let unit = Unit::ALL[d.selected() as usize];
            let _ = vp.state.borrow_mut().set_unit(unit);
            // The choice is also the default for new documents.
            settings.borrow_mut().unit = unit;
            settings.borrow().save();
            sync();
            vp.refresh();
            vp.notify_document();
        });
    }
    let window_title = adw::WindowTitle::new(&t("SketchLinux"), &t("Untitled"));
    {
        let vp = viewport.clone();
        let window_title = window_title.clone();
        let (renderer_label, tt, tn) = (t("Renderer"), tt.clone(), tn.clone());
        let (inspector, empty, dismissed, selection_label, breadcrumbs_label) = (
            inspector.clone(),
            empty.clone(),
            empty_dismissed.clone(),
            selection_label.clone(),
            breadcrumbs_label.clone(),
        );
        viewport.connect_changed(move || {
            let st = vp.state.borrow();
            let zoom = format_length(st.camera.distance, st.unit, 1, comma);
            let device = if st.device.is_empty() {
                tt("no Vulkan device")
            } else {
                st.device.clone()
            };
            let transfer = st.transfer.map(|t| tt(t.name())).unwrap_or_default();
            status.set_label(&format!(
                "{renderer_label}: {device} · {transfer} · {:.0} ms · ⟷ {zoom}",
                st.last_frame_ms
            ));
            empty.set_visible(st.is_empty() && !dismissed.get());
            selection_label.set_label(&selection_summary(&st, &*tt, &*tn));
            let crumbs = sketch_doc::editing::names(st.doc.state(), st.doc.editing()).join(" › ");
            breadcrumbs_label.set_visible(!crumbs.is_empty());
            if breadcrumbs_label.label() != crumbs {
                breadcrumbs_label.set_label(&crumbs);
                breadcrumbs_label.update_property(&[gtk::accessible::Property::Label(&format!(
                    "{}: {crumbs}",
                    tt("Editing")
                ))]);
            }
            let mut document = if st.name.is_empty() {
                tt("Untitled")
            } else {
                st.name.clone()
            };
            if st.doc.is_dirty() {
                document = format!("• {document}");
            }
            if window_title.subtitle() != document {
                window_title.set_subtitle(&document);
            }
            inspector.update(&st);
        });
    }

    // ---------------------------------------------------------------- header bar
    let menu = gio::Menu::new();
    let file_section = gio::Menu::new();
    file_section.append(Some(&t("New")), Some("win.new"));
    file_section.append(Some(&t("Open…")), Some("win.open"));
    let recent_menu = gio::Menu::new();
    file_section.append_submenu(Some(&t("Open recent")), &recent_menu);
    file_section.append(Some(&t("Save")), Some("win.save"));
    file_section.append(Some(&t("Save As…")), Some("win.save-as"));
    file_section.append(Some(&t("Export to MuJoCo…")), Some("win.export-mjcf"));
    let edit_section = gio::Menu::new();
    edit_section.append(Some(&t("Parametric timeline")), Some("win.parametric"));
    // Also buttons in the header bar, which narrow windows hide (the breakpoints below).
    edit_section.append(Some(&t("Command palette")), Some("win.command-palette"));
    edit_section.append(Some(&t("Inspector")), Some("win.toggle-inspector"));
    let rebuild_recent: Rc<dyn Fn()> = {
        let (recent_menu, none) = (recent_menu.clone(), t("No recent documents"));
        Rc::new(move || {
            recent_menu.remove_all();
            let recent = files::recent_files(8);
            if recent.is_empty() {
                recent_menu.append(Some(&none), Some("win.no-recent"));
            }
            for path in recent {
                let item = gio::MenuItem::new(Some(&files::title_of(&path)), None);
                item.set_action_and_target_value(
                    Some("win.open-recent"),
                    Some(&path.to_string_lossy().to_variant()),
                );
                recent_menu.append_item(&item);
            }
        })
    };
    rebuild_recent();
    menu.append_section(None, &file_section);
    menu.append_section(None, &edit_section);
    let app_section = gio::Menu::new();
    app_section.append(Some(&t("Preferences")), Some("win.preferences"));
    app_section.append(
        Some(&t("Keyboard Shortcuts")),
        Some("win.show-help-overlay"),
    );
    app_section.append(Some(&t("Diagnostics")), Some("win.diagnostics"));
    app_section.append(Some(&t("Welcome Tour")), Some("win.welcome"));
    app_section.append(Some(&t("About SketchLinux")), Some("app.about"));
    app_section.append(Some(&t("Quit")), Some("app.quit"));
    menu.append_section(None, &app_section);
    let menu_button = gtk::MenuButton::builder()
        .icon_name("open-menu-symbolic")
        .menu_model(&menu)
        .tooltip_text(t("Main Menu"))
        .primary(true)
        .build();
    menu_button.update_property(&[gtk::accessible::Property::Label(&t("Main Menu"))]);
    let palette_button = gtk::Button::builder()
        .icon_name("system-search-symbolic")
        .action_name("win.command-palette")
        .tooltip_text(format!("{} (Ctrl+K)", t("Command palette")))
        .build();
    palette_button.update_property(&[gtk::accessible::Property::Label(&t("Command palette"))]);
    let inspector_button = gtk::ToggleButton::builder()
        .icon_name("sidebar-show-right-symbolic")
        .tooltip_text(format!("{} (F9)", t("Inspector")))
        .active(split.shows_sidebar())
        .build();
    inspector_button.update_property(&[gtk::accessible::Property::Label(&t("Inspector"))]);
    let header = adw::HeaderBar::builder()
        .title_widget(&window_title)
        .build();
    header.pack_end(&menu_button);
    header.pack_end(&inspector_button);
    header.pack_end(&palette_button);
    let header_button = |icon: &str, action: &str, tip: String, name: String| {
        let b = gtk::Button::builder()
            .icon_name(icon)
            .action_name(action)
            .tooltip_text(tip)
            .build();
        b.update_property(&[gtk::accessible::Property::Label(&name)]);
        b
    };
    let open_button = header_button(
        "document-open-symbolic",
        "win.open",
        format!("{} (Ctrl+O)", t("Open a document")),
        t("Open"),
    );
    let save_button = header_button(
        "document-save-symbolic",
        "win.save",
        format!("{} (Ctrl+S)", t("Save the document")),
        t("Save"),
    );
    let undo_button = header_button(
        "edit-undo-symbolic",
        "win.undo",
        format!("{} (Ctrl+Z)", t("Undo")),
        t("Undo"),
    );
    let redo_button = header_button(
        "edit-redo-symbolic",
        "win.redo",
        format!("{} (Ctrl+Shift+Z)", t("Redo")),
        t("Redo"),
    );
    header.pack_start(&open_button);
    header.pack_start(&save_button);
    header.pack_start(&undo_button);
    header.pack_start(&redo_button);

    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.add_top_bar(&ribbon);
    view.set_content(Some(&split));
    view.add_bottom_bar(&timeline.widget);
    view.add_bottom_bar(&context_bar);
    let (width, height) = std::env::var("SKETCHLINUX_SIZE")
        .ok()
        .and_then(|s| {
            let (w, h) = s.split_once('x')?;
            Some((w.parse().ok()?, h.parse().ok()?))
        })
        .unwrap_or((1280, 860));
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title(t("SketchLinux"))
        .default_width(width)
        .default_height(height)
        .width_request(360)
        .height_request(400)
        .content(&view)
        .build();
    let files = {
        let (vp, rebuild_recent) = (viewport.clone(), rebuild_recent.clone());
        Files::new(
            &window,
            &viewport,
            &toasts,
            tt.clone(),
            Rc::new(move || {
                vp.notify_document();
                rebuild_recent();
            }),
        )
    };
    *files_cell.borrow_mut() = Some(files.clone());
    files.connect_close();
    files.start_autosave();
    files.connect_drop(&view);

    // ---------------------------------------------------------------- adaptive layout
    let narrow = Rc::new(Cell::new(false));
    let mut captions = Vec::new();
    find_with_class(ribbon.upcast_ref(), "ribbon-caption", &mut captions);
    let mut titles = Vec::new();
    find_with_class(ribbon.upcast_ref(), "ribbon-group-title", &mut titles);
    let captions = Rc::new(captions);
    let titles = Rc::new(titles);
    let mut details = Vec::new();
    find_with_class(context_bar.upcast_ref(), "context-detail", &mut details);
    details.push(selection_label.clone().upcast());
    let details = Rc::new(details);
    let compact = {
        let (captions, titles, details) = (captions.clone(), titles.clone(), details.clone());
        let (instruction, measurements_title) = (instruction.clone(), measurements_title.clone());
        Rc::new(move |level: u8| {
            // 0 wide, 1 medium (captions hidden), 2 narrow (group titles and hints too).
            for c in captions.iter() {
                c.set_visible(level == 0);
            }
            for c in titles.iter() {
                c.set_visible(level < 2);
            }
            for c in details.iter() {
                c.set_visible(level < 2);
            }
            instruction.set_visible(level < 2);
            measurements_title.set_visible(level < 2);
        })
    };
    for (condition, level) in [("max-width: 1000sp", 1u8), ("max-width: 640sp", 2u8)] {
        let bp = adw::Breakpoint::new(
            adw::BreakpointCondition::parse(condition).expect("valid breakpoint"),
        );
        bp.add_setter(&split, "collapsed", Some(&true.to_value()));
        if level == 2 {
            bp.add_setter(&switcher, "visible", Some(&false.to_value()));
            bp.add_setter(&tab_menu, "visible", Some(&true.to_value()));
            // The header bar keeps undo and redo; the rest is in the main menu.
            for b in [
                open_button.upcast_ref::<gtk::Widget>(),
                save_button.upcast_ref(),
                palette_button.upcast_ref(),
                inspector_button.upcast_ref(),
            ] {
                bp.add_setter(b, "visible", Some(&false.to_value()));
            }
        }
        {
            let (compact, narrow) = (compact.clone(), narrow.clone());
            bp.connect_apply(move |_| {
                compact(level);
                narrow.set(level == 2);
            });
        }
        {
            let (compact, narrow) = (compact.clone(), narrow.clone());
            bp.connect_unapply(move |_| {
                compact(0);
                narrow.set(false);
            });
        }
        window.add_breakpoint(bp);
    }
    {
        let ib = inspector_button.clone();
        split.connect_show_sidebar_notify(move |s| ib.set_active(s.shows_sidebar()));
    }

    // ---------------------------------------------------------------- actions
    let section = |s: &str| t(s);
    let w = &window;
    let vp = viewport.clone();
    let reset_empty = empty_dismissed.clone();
    let settings_new = settings.clone();
    commands.add(
        w,
        "new",
        t("New empty document"),
        section("Document"),
        Some("<primary>n"),
        None,
        {
            let files = files.clone();
            move || {
                let (reset_empty, settings_new, vp) =
                    (reset_empty.clone(), settings_new.clone(), vp.clone());
                files.confirm_discard(Box::new(move || {
                    reset_empty.set(false);
                    let unit = settings_new.borrow().unit;
                    let base = sketch_doc::DocumentState {
                        unit,
                        ..Default::default()
                    };
                    let doc = sketch_doc::Document::from_parts(base, Default::default());
                    vp.state.borrow_mut().set_document(doc, "", None);
                    vp.refresh();
                    vp.notify_document();
                }));
            }
        },
    );
    add_document_actions(
        w,
        &commands,
        &files,
        &viewport,
        &toasts,
        tt.clone(),
        &[undo_button.clone(), redo_button.clone()],
    );
    for (view, key) in [
        (StandardView::Front, Some("1")),
        (StandardView::Back, None),
        (StandardView::Right, Some("3")),
        (StandardView::Left, None),
        (StandardView::Top, Some("7")),
        (StandardView::Bottom, None),
        (StandardView::Iso, Some("0")),
    ] {
        let vp = viewport.clone();
        commands.add(
            w,
            &format!("view-{}", view.name().to_lowercase()),
            t(&format!("{} view", view.name())),
            section("View"),
            None,
            key,
            move || vp.go_to(CubeView::from(view)),
        );
    }
    let vp = viewport.clone();
    commands.add(
        w,
        "zoom-in",
        t("Zoom in"),
        section("View"),
        Some("<primary>plus"),
        Some("plus"),
        move || vp.zoom_at(1.25, None),
    );
    let vp = viewport.clone();
    commands.add(
        w,
        "zoom-out",
        t("Zoom out"),
        section("View"),
        Some("<primary>minus"),
        Some("minus"),
        move || vp.zoom_at(0.8, None),
    );
    let vp = viewport.clone();
    commands.add(
        w,
        "zoom-extents",
        t("Zoom extents"),
        section("View"),
        None,
        Some("Home"),
        move || {
            vp.state.borrow_mut().zoom_extents();
            vp.refresh();
        },
    );
    let o = ortho.clone();
    commands.add(
        w,
        "toggle-parallel",
        t("Parallel projection instead of perspective"),
        section("View"),
        None,
        Some("5"),
        move || o.set_active(!o.is_active()),
    );
    let tb = turntable.clone();
    commands.add(
        w,
        "toggle-turntable",
        t("Keep Z up while orbiting"),
        section("View"),
        None,
        None,
        move || tb.set_active(!tb.is_active()),
    );
    let vp = viewport.clone();
    commands.add(
        w,
        "orbit-left",
        t("Orbit left by 15°"),
        section("View"),
        None,
        Some("Left"),
        move || {
            vp.state.borrow_mut().camera.orbit_step(true, -15.0);
            vp.refresh();
        },
    );
    let vp = viewport.clone();
    commands.add(
        w,
        "orbit-up",
        t("Orbit up by 15°"),
        section("View"),
        None,
        Some("Up"),
        move || {
            vp.state.borrow_mut().camera.orbit_step(false, -15.0);
            vp.refresh();
        },
    );
    let vp = viewport.clone();
    commands.add(
        w,
        "clear-selection",
        t("Clear the selection"),
        section("Selection"),
        None,
        Some("Escape"),
        move || vp.clear_selection(),
    );
    // Editing groups and components in place (ROADMAP §7 M3.12).
    let vp = viewport.clone();
    commands.add(
        w,
        "open-editing",
        t("Open the selected group or component"),
        section("Selection"),
        None,
        None,
        move || {
            let target = {
                let st = vp.state.borrow();
                let mut objects = st.doc.selection.items().iter().filter_map(|e| match e {
                    sketch_doc::ElementRef::Object(id) => Some(*id),
                    _ => None,
                });
                objects
                    .next()
                    .filter(|id| st.doc.state().container_of(*id).is_some())
            };
            if let Some(id) = target {
                let _ = vp.open_editing(id);
            }
        },
    );
    let vp = viewport.clone();
    commands.add(
        w,
        "close-editing",
        t("Close the open group or component"),
        section("Selection"),
        None,
        Some("Escape"),
        move || {
            vp.close_editing(false);
        },
    );
    let vp = viewport.clone();
    commands.add(
        w,
        "close-all-editing",
        t("Close every open group and component"),
        section("Selection"),
        None,
        None,
        move || {
            vp.close_editing(true);
        },
    );
    for (angles, _, key, name) in presets.iter().cloned() {
        let (vp, sync) = (viewport.clone(), sync.clone());
        commands.add(
            w,
            &format!("plane-{key}"),
            format!("{}: {name}", t("Plane")),
            section("Plane"),
            None,
            None,
            move || {
                let _ = vp.state.borrow_mut().set_plane_angles(angles);
                sync();
                vp.refresh();
                vp.notify_document();
            },
        );
    }
    {
        let vp = viewport.clone();
        commands.add(
            w,
            "look-at-plane",
            t("Look at plane"),
            section("Plane"),
            Some("<shift>v"),
            None,
            move || vp.look_at_plane(),
        );
        let (vp2, sync2, show_error2, tt2) = (
            viewport.clone(),
            sync.clone(),
            show_error.clone(),
            tt.clone(),
        );
        commands.add(
            w,
            "delete-plane",
            t("Delete plane"),
            section("Plane"),
            None,
            None,
            move || {
                let r = vp2.state.borrow_mut().delete_active_plane();
                if let Err(e) = r {
                    return show_error2(tt2(e.message_id()));
                }
                sync2();
                vp2.refresh();
                vp2.notify_document();
            },
        );
        let b = pick_origin.clone();
        commands.add(
            w,
            "pick-plane-origin",
            t("Pick the origin of the plane"),
            section("Plane"),
            None,
            None,
            move || b.set_active(true),
        );
        let b = grid_toggle.clone();
        commands.add(
            w,
            "plane-grid",
            t("Show or hide the plane grid"),
            section("Plane"),
            None,
            None,
            move || b.set_active(!b.is_active()),
        );
        let f = save_active_plane.clone();
        commands.add(
            w,
            "save-plane",
            t("Save the active plane under the name"),
            section("Plane"),
            None,
            None,
            move || f(),
        );
    }
    for (i, &mm) in METRE_PRESETS.iter().enumerate() {
        let (vp, sync) = (viewport.clone(), sync.clone());
        commands.add(
            w,
            &format!("scale-preset-{i}"),
            format!(
                "{} = {}",
                t("Scale of 100 %"),
                format_length(mm, Unit::Metre, 1, comma)
            ),
            section("Plane"),
            None,
            None,
            move || {
                let _ = vp.state.borrow_mut().set_plane_scale(mm);
                sync();
                vp.refresh();
                vp.notify_document();
            },
        );
    }
    for (i, mode) in SectionMode::ALL.iter().enumerate() {
        let b = mode_buttons[i].clone();
        commands.add(
            w,
            &format!("section-{}", mode.name().to_lowercase()),
            format!("{}: {}", t("Section view"), t(mode.name())),
            section("Section"),
            None,
            None,
            move || b.set_active(true),
        );
    }
    {
        let (vp, buttons) = (viewport.clone(), mode_buttons.clone());
        commands.add(
            w,
            "section-next",
            t("Next section display mode"),
            section("Section"),
            Some("<primary>m"),
            None,
            move || {
                let next = vp.state.borrow().mode.next();
                let i = SectionMode::ALL
                    .iter()
                    .position(|m| *m == next)
                    .unwrap_or(0);
                buttons[i].set_active(true);
            },
        );
    }
    {
        let (vp, sync, show_error, tt) = (
            viewport.clone(),
            sync.clone(),
            show_error.clone(),
            tt.clone(),
        );
        commands.add(
            w,
            "add-section-plane",
            t("Add section plane"),
            section("Section"),
            None,
            None,
            move || {
                let name = tt("Section plane");
                if let Err(e) = vp.state.borrow_mut().add_section_plane(&name) {
                    return show_error(tt(e.message_id()));
                }
                sync();
                vp.refresh();
                vp.notify_document();
            },
        );
    }
    for (name, label, accel, steps) in [
        ("slice-forward", "Slice forward", None, 1.0),
        ("slice-back", "Slice back", None, -1.0),
    ] {
        let (vp, sync) = (viewport.clone(), sync.clone());
        commands.add(
            w,
            name,
            t(label),
            section("Section"),
            accel,
            None,
            move || {
                if let Err(e) = vp.state.borrow_mut().slice_through(steps) {
                    eprintln!("slab: {}", e.message_id());
                }
                sync();
                vp.refresh();
                vp.notify_document();
                vp.announce_slab();
            },
        );
    }
    {
        let (vp, sync, show_error, tt) = (
            viewport.clone(),
            sync.clone(),
            show_error.clone(),
            tt.clone(),
        );
        commands.add(
            w,
            "slab-follow-view",
            t("Slab follows the view"),
            section("Section"),
            None,
            None,
            move || {
                if let Err(e) = vp.state.borrow_mut().slab_follow_view() {
                    return show_error(tt(e.message_id()));
                }
                sync();
                vp.refresh();
                vp.notify_document();
                vp.announce_slab();
            },
        );
    }
    {
        let (vp, show_error, tt) = (viewport.clone(), show_error.clone(), tt.clone());
        commands.add(
            w,
            "select-in-slab",
            t("Select in slab"),
            section("Selection"),
            Some("<shift>s"),
            None,
            move || {
                if let Err(e) = vp.state.borrow_mut().select_in_slab(None) {
                    return show_error(tt(e.message_id()));
                }
                vp.refresh();
                vp.notify_document();
            },
        );
    }
    for (unit, i) in Unit::ALL.iter().zip(0u32..) {
        let d = unit_drop.clone();
        commands.add(
            w,
            &format!("units-{}", unit.symbol()),
            format!("{}: {}", t("Units"), t(unit_name(*unit))),
            section("Units"),
            None,
            None,
            move || d.set_selected(i),
        );
    }
    for (name, tab) in [
        ("tab-view", "view"),
        ("tab-plane", "plane"),
        ("tab-section", "section"),
        ("tab-select", "select"),
    ] {
        let s = stack.clone();
        let label = match tab {
            "view" => t("View"),
            "plane" => t("Plane"),
            "select" => t("Select"),
            _ => t("Section"),
        };
        commands.add(
            w,
            name,
            format!("{}: {label}", t("Ribbon tab")),
            section("Window"),
            None,
            None,
            move || s.set_visible_child_name(tab),
        );
    }
    let cb = collapse_button.clone();
    commands.add(
        w,
        "toggle-ribbon",
        t("Collapse the ribbon"),
        section("Window"),
        Some("<primary>F1"),
        None,
        move || cb.set_active(!cb.is_active()),
    );
    {
        let (split, side_stack, dismissed, vp) = (
            split.clone(),
            side_stack.clone(),
            empty_dismissed.clone(),
            viewport.clone(),
        );
        commands.add(
            w,
            "show-library",
            t("Component library"),
            section("Window"),
            None,
            None,
            move || {
                // The parts are dragged onto the floor plan, so the empty state steps aside.
                dismissed.set(true);
                split.set_show_sidebar(true);
                side_stack.set_visible_child_name("library");
                vp.refresh();
            },
        );
    }
    {
        let (split, narrow, win, tt, vp) = (
            split.clone(),
            narrow.clone(),
            window.clone(),
            tt.clone(),
            viewport.clone(),
        );
        let sheet: Rc<RefCell<Option<Inspector>>> = Rc::default();
        commands.add(
            w,
            "toggle-inspector",
            t("Inspector"),
            section("Window"),
            Some("F9"),
            None,
            move || {
                if narrow.get() {
                    // Narrow windows: the inspector opens as a sheet (an AdwDialog becomes a bottom
                    // sheet on narrow windows).
                    let inspector = sheet
                        .borrow_mut()
                        .get_or_insert_with(|| {
                            let i = new_inspector();
                            let (i2, vp2) = (i.clone(), vp.clone());
                            vp.connect_changed(move || i2.update(&vp2.state.borrow()));
                            i
                        })
                        .clone();
                    inspector.update(&vp.state.borrow());
                    let dialog = adw::Dialog::builder()
                        .title(tt("Inspector"))
                        .content_height(420)
                        .build();
                    if let Some(parent) = inspector.widget.parent()
                        && let Some(d) = parent.downcast_ref::<adw::ToolbarView>()
                    {
                        d.set_content(None::<&gtk::Widget>);
                    }
                    let tv = adw::ToolbarView::new();
                    tv.add_top_bar(&adw::HeaderBar::new());
                    tv.set_content(Some(&inspector.widget));
                    dialog.set_child(Some(&tv));
                    dialog.present(Some(&win));
                } else {
                    split.set_show_sidebar(!split.shows_sidebar());
                }
            },
        );
    }
    {
        let win = window.clone();
        inspector_button.connect_clicked(move |b| {
            // The button mirrors the sidebar; the action decides between sidebar and sheet.
            let _ = WidgetExt::activate_action(&win, "win.toggle-inspector", None);
            let _ = b;
        });
    }
    let open_prefs = {
        let (win, settings, vp, tt, apply_settings, unit_drop, turntable) = (
            window.clone(),
            settings.clone(),
            viewport.clone(),
            tt.clone(),
            apply_settings.clone(),
            unit_drop.clone(),
            turntable.clone(),
        );
        Rc::new(move |page: Option<&str>| {
            let apply: Rc<dyn Fn(Settings)> = {
                let (settings, vp, apply_settings, unit_drop, turntable) = (
                    settings.clone(),
                    vp.clone(),
                    apply_settings.clone(),
                    unit_drop.clone(),
                    turntable.clone(),
                );
                Rc::new(move |s: Settings| {
                    s.save();
                    let unit_index = Unit::ALL.iter().position(|u| *u == s.unit).unwrap_or(0);
                    let turn = s.orbit_mode == OrbitMode::Turntable;
                    *settings.borrow_mut() = s;
                    apply_settings();
                    unit_drop.set_selected(unit_index as u32);
                    turntable.set_active(turn);
                    vp.refresh();
                })
            };
            dialogs::preferences(&win, &settings.borrow(), &vp, tt.clone(), apply, page);
        })
    };
    let p = open_prefs.clone();
    commands.add(
        w,
        "preferences",
        t("Preferences"),
        section("Window"),
        Some("<primary>comma"),
        None,
        move || p(None),
    );
    let p = open_prefs.clone();
    commands.add(
        w,
        "diagnostics",
        t("Diagnostics"),
        section("Window"),
        None,
        None,
        move || p(Some("diagnostics")),
    );
    {
        let (win, tt) = (window.clone(), tt.clone());
        commands.add(
            w,
            "welcome",
            t("Welcome Tour"),
            section("Window"),
            None,
            None,
            move || dialogs::welcome(&win, &*tt),
        );
    }
    {
        let (win, cmds, title, placeholder) = (
            window.clone(),
            commands.clone(),
            t("Command palette"),
            t("Type a command, e.g. top view"),
        );
        commands.add(
            w,
            "command-palette",
            t("Command palette"),
            section("Window"),
            Some("<primary>k"),
            None,
            move || cmds.palette(&win, &title, &placeholder),
        );
    }
    commands.describe(
        "win.show-help-overlay",
        t("Keyboard Shortcuts"),
        section("Window"),
        Some("<primary>question"),
    );
    commands.describe("app.about", t("About SketchLinux"), section("Window"), None);
    commands.describe("app.quit", t("Quit"), section("Window"), Some("<primary>q"));
    window.set_help_overlay(Some(&commands.shortcuts_window(&t("SketchLinux"))));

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
            .issue_url("https://github.com/InzLukaszFuszara/SketchLinux/issues")
            .license_type(gtk::License::Gpl30)
            .developers(vec!["SketchLinux contributors"])
            .build()
            .present(Some(&win));
    });
    app.add_action(&about);
    let quit = gio::SimpleAction::new("quit", None);
    // Quitting closes the windows like their close buttons do, so unsaved changes are asked
    // about and the autosave of a closed document is removed (app.quit() would skip both).
    let app_weak = app.downgrade();
    quit.connect_activate(move |_, _| {
        if let Some(app) = app_weak.upgrade() {
            for w in app.windows() {
                w.close();
            }
        }
    });
    app.add_action(&quit);
    app.set_accels_for_action("app.quit", &["<primary>q"]);
    app.set_accels_for_action("win.show-help-overlay", &["<primary>question"]);

    // Optional start-up state for screenshots and demos.
    let env = |k: &str| std::env::var(k).ok();
    // Built-in test documents (box, table, torus…) for screenshots and the window scenarios;
    // they are not offered in the interface, where the component library replaced them.
    if let Some(name) = env("SKETCHLINUX_SAMPLE") {
        load_sample(&name);
    }
    if let Some(mode) = env("SKETCHLINUX_SECTION_MODE")
        && let Some(i) = SectionMode::ALL
            .iter()
            .position(|m| m.name().eq_ignore_ascii_case(&mode))
    {
        mode_buttons[i].set_active(true);
    }
    if let Some(u) = env("SKETCHLINUX_UNIT").and_then(|u| Unit::from_symbol(&u)) {
        unit_drop.set_selected(Unit::ALL.iter().position(|x| *x == u).unwrap_or(0) as u32);
    }
    if let Some(text) = env("SKETCHLINUX_PLANE") {
        // Like the Measurements box: "0; 0; 100" (origin in %), "angles 90; 0; 0" or "100 % = 2 m".
        let unit = viewport.state.borrow().unit;
        if let Ok(entry) = PovEntry::parse(&text, unit) {
            let _ = viewport.state.borrow_mut().set_plane_entry(entry);
            sync();
        }
    }
    if let Some(view) = env("SKETCHLINUX_VIEW").and_then(|v| CubeView::parse(&v)) {
        viewport.state.borrow_mut().camera.orientation = view.orientation();
    }
    if let Some(tab) = env("SKETCHLINUX_TAB") {
        stack.set_visible_child_name(&tab);
    }
    window.present();
    viewport.widget.grab_focus();
    // Controls, panels and undo buttons start from the document's state.
    viewport.notify_document();
    if let Some(path) = file {
        files.open_path(&path);
    } else if env("SKETCHLINUX_A11Y_REPORT").is_none() && env("SKETCHLINUX_NO_RECOVERY").is_none() {
        files.offer_recovery();
    }
    let first_run = !settings.borrow().welcome_shown;
    if first_run && env("SKETCHLINUX_NO_WELCOME").is_none() {
        settings.borrow_mut().welcome_shown = true;
        settings.borrow().save();
        dialogs::welcome(&window, &*tt);
    }
    if let Some(panel) = env("SKETCHLINUX_PANEL") {
        side_stack.set_visible_child_name(&panel);
    }
    if let Some(actions) = env("SKETCHLINUX_ACTION") {
        // Several actions run in order: `win.select-all,win.parametric`.
        for action in actions.split(',') {
            let _ = WidgetExt::activate_action(&window, action.trim(), None);
        }
    }
    if let Some(tools) = env("SKETCHLINUX_TOOL") {
        // Presses tool buttons of the Modify tab in order, as clicks do: `move,rotate,select`
        // (`select` presses the active tool again to release it).
        for tool in tools.split(',').map(str::trim) {
            let mut found = Vec::new();
            let class = if tool == "select" {
                format!("tool-{}", viewport.state.borrow().tool)
            } else {
                format!("tool-{tool}")
            };
            find_with_class(window.upcast_ref(), &class, &mut found);
            match found
                .first()
                .and_then(|w| w.downcast_ref::<gtk::ToggleButton>())
            {
                Some(b) if tool == "select" => b.set_active(false),
                Some(b) => b.set_active(true),
                None => eprintln!("sketchlinux: no tool button {tool:?}"),
            }
        }
    }
    if let Some(id) = env("SKETCHLINUX_OPEN").and_then(|v| v.parse().ok()) {
        // Opens a group or instance to edit it in place, by id (screenshots, a11y checks).
        if let Err(e) = viewport.open_editing(sketch_doc::Id(id)) {
            eprintln!("sketchlinux: cannot open {id}: {e}");
        }
    }
    if let Some(id) = env("SKETCHLINUX_SELECT").and_then(|v| v.parse().ok()) {
        // Selects an object by id, so that the inspector shows its physics (a11y checks).
        viewport.state.borrow_mut().select(
            sketch_doc::PickMethod::Elements {
                elements: vec![sketch_doc::ElementRef::Object(sketch_doc::Id(id))],
                how: "outliner".into(),
            },
            Some(sketch_doc::Operator::Replace),
        );
        viewport.refresh();
        viewport.notify_document();
    }
    if let Some(path) = env("SKETCHLINUX_A11Y_REPORT") {
        // Give dialogs time to finish their opening animation, then report and quit.
        let (win, app, locale) = (window.clone(), app.clone(), locale_owned.clone());
        let vp = viewport.clone();
        gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(1500), move || {
            let (view, tool, planes) = {
                let st = vp.state.borrow();
                let doc = st.doc.state();
                let named = |name: &str, origin: glam::DVec3, pov: sketch_core::Pov| {
                    serde_json::json!({
                        "name": name,
                        "origin": [origin.x, origin.y, origin.z],
                        "pov": [pov.x, pov.y, pov.z],
                    })
                };
                let planes = serde_json::json!({
                    "active": doc.planes.get(&doc.active_plane).map(|p| p.name.clone()),
                    "planes": doc.planes.values()
                        .map(|p| {
                            let mut v = named(&p.name, p.origin, p.pov());
                            v["angles"] = serde_json::json!([p.angles.x, p.angles.y, p.angles.z]);
                            v
                        }).collect::<Vec<_>>(),
                    "section_planes": doc.section_planes.values()
                        .map(|p| named(&p.name, p.origin, p.pov)).collect::<Vec<_>>(),
                });
                (st.description.clone(), st.tool.to_string(), planes)
            };
            crate::a11y::write_report(&win, &path, &locale, &view, &tool, planes);
            app.quit();
        });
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

/// File, undo, selection and timeline actions (ROADMAP §5.2–5.3).
fn add_document_actions(
    w: &adw::ApplicationWindow,
    commands: &Commands,
    files: &Files,
    viewport: &Viewport,
    toasts: &adw::ToastOverlay,
    tt: Rc<dyn Fn(&str) -> String>,
    undo_redo: &[gtk::Button; 2],
) {
    let t = |s: &str| tt(s);
    let section = |s: &str| t(s);
    let f = files.clone();
    commands.add(
        w,
        "open",
        t("Open a document"),
        section("Document"),
        Some("<primary>o"),
        None,
        move || f.open_dialog(),
    );
    let f = files.clone();
    commands.add(
        w,
        "save",
        t("Save the document"),
        section("Document"),
        Some("<primary>s"),
        None,
        move || f.save(None),
    );
    let f = files.clone();
    commands.add(
        w,
        "save-as",
        t("Save the document as"),
        section("Document"),
        Some("<primary><shift>s"),
        None,
        move || f.save_as(None),
    );
    let f = files.clone();
    commands.add(
        w,
        "export-mjcf",
        t("Export to MuJoCo (MJCF)"),
        section("Document"),
        None,
        None,
        move || f.export_mjcf(),
    );
    let open_recent = gio::SimpleAction::new("open-recent", Some(gtk::glib::VariantTy::STRING));
    let f = files.clone();
    open_recent.connect_activate(move |_, v| {
        if let Some(path) = v.and_then(|v| v.get::<String>()) {
            let (g, path) = (f.clone(), std::path::PathBuf::from(path));
            f.confirm_discard(Box::new(move || g.open_path(&path)));
        }
    });
    w.add_action(&open_recent);
    let no_recent = gio::SimpleAction::new("no-recent", None);
    no_recent.set_enabled(false);
    w.add_action(&no_recent);

    // Undo and redo name what they undo in a toast.
    for (name, redo, accel, label) in [
        ("undo", false, "<primary>z", "Undo the last edit"),
        ("redo", true, "<primary><shift>z", "Redo the edit"),
    ] {
        let (vp, toasts, tt) = (viewport.clone(), toasts.clone(), tt.clone());
        commands.add(
            w,
            name,
            t(label),
            section("Edit"),
            Some(accel),
            None,
            move || {
                let done = {
                    let mut st = vp.state.borrow_mut();
                    let label = if redo {
                        st.doc.redo_labels().first().copied()
                    } else {
                        st.doc.undo_labels().last().copied()
                    };
                    let r = if redo { st.doc.redo() } else { st.doc.undo() };
                    st.sync();
                    r.ok().and(label)
                };
                if let Some(label) = done {
                    let verb = if redo { tt("Redone") } else { tt("Undone") };
                    toasts.add_toast(
                        adw::Toast::builder()
                            .title(format!("{verb}: {}", tt(label)))
                            .timeout(2)
                            .build(),
                    );
                }
                vp.refresh();
                vp.notify_document();
            },
        );
    }
    {
        // Buttons and actions follow the undo stacks; tooltips name the next step.
        let (vp, w, tt) = (viewport.clone(), w.clone(), tt.clone());
        let [undo_button, redo_button] = undo_redo.clone();
        viewport.connect_document(move || {
            let (undo, redo) = {
                let st = vp.state.borrow();
                (
                    st.doc.undo_labels().last().copied(),
                    st.doc.redo_labels().first().copied(),
                )
            };
            for (name, label, button, verb, key) in [
                ("undo", undo, &undo_button, "Undo", "Ctrl+Z"),
                ("redo", redo, &redo_button, "Redo", "Ctrl+Shift+Z"),
            ] {
                if let Some(a) = w
                    .lookup_action(name)
                    .and_then(|a| a.downcast::<gio::SimpleAction>().ok())
                {
                    a.set_enabled(label.is_some());
                }
                let tip = match label {
                    Some(l) => format!("{}: {} ({key})", tt(verb), tt(l)),
                    None => format!("{} ({key})", tt(verb)),
                };
                button.set_tooltip_text(Some(&tip));
            }
        });
    }
    for (name, redo, accel, label) in [
        (
            "selection-undo",
            false,
            "<primary><alt>z",
            "Undo the last selection step",
        ),
        (
            "selection-redo",
            true,
            "<primary><alt><shift>z",
            "Redo the selection step",
        ),
    ] {
        let vp = viewport.clone();
        commands.add(
            w,
            name,
            t(label),
            section("Selection"),
            Some(accel),
            None,
            move || {
                {
                    let mut st = vp.state.borrow_mut();
                    let r = if redo {
                        st.doc.selection.redo_step()
                    } else {
                        st.doc.selection.undo_step()
                    };
                    if r.is_ok() {
                        st.doc.selection_changed();
                    }
                    st.sync();
                }
                vp.refresh();
                vp.notify_document();
            },
        );
    }
    for (name, method, accel, label) in [
        (
            "select-all",
            PickMethod::All,
            Some("<primary>a"),
            "Select everything the filter allows",
        ),
        (
            "select-invert",
            PickMethod::Invert,
            Some("<primary>i"),
            "Invert the selection",
        ),
        (
            "select-grow",
            PickMethod::Grow,
            Some("<primary>bracketright"),
            "Grow the selection",
        ),
        (
            "select-shrink",
            PickMethod::Shrink,
            Some("<primary>bracketleft"),
            "Shrink the selection",
        ),
        (
            "select-connected",
            PickMethod::Connected,
            None,
            "Select everything connected",
        ),
    ] {
        let vp = viewport.clone();
        commands.add(
            w,
            name,
            t(label),
            section("Selection"),
            accel,
            None,
            move || {
                vp.state.borrow_mut().select(method.clone(), None);
                vp.refresh();
                vp.notify_document();
            },
        );
    }
    {
        let (vp, w2, tt) = (viewport.clone(), w.clone(), tt.clone());
        commands.add(
            w,
            "select-query",
            t("Select by a query"),
            section("Selection"),
            Some("<primary>f"),
            None,
            move || query_dialog(&w2, &vp, tt.clone(), "", None),
        );
    }
    {
        let (vp, toasts, tt) = (viewport.clone(), toasts.clone(), tt.clone());
        commands.add(
            w,
            "delete",
            t("Delete the selection"),
            section("Edit"),
            None,
            Some("Delete"),
            move || {
                let r = {
                    let mut st = vp.state.borrow_mut();
                    let elements: Vec<_> = st.doc.selection.items().iter().copied().collect();
                    if elements.is_empty() {
                        return;
                    }
                    st.edit(sketch_doc::Operation::Delete { elements })
                };
                if let Err(e) = r {
                    toasts.add_toast(adw::Toast::new(&tt(e.message_id())));
                }
                vp.refresh();
                vp.notify_document();
            },
        );
    }
    {
        let parametric = gio::SimpleAction::new_stateful("parametric", None, &false.to_variant());
        let vp = viewport.clone();
        parametric.connect_activate(move |a, _| {
            let on = !a.state().and_then(|s| s.get::<bool>()).unwrap_or(false);
            a.set_state(&on.to_variant());
            vp.state.borrow_mut().doc.parametric = on;
            vp.notify_document();
        });
        let (vp, p) = (viewport.clone(), parametric.clone());
        viewport.connect_document(move || {
            let on = vp.state.borrow().doc.parametric;
            if p.state().and_then(|s| s.get::<bool>()) != Some(on) {
                p.set_state(&on.to_variant());
            }
        });
        w.add_action(&parametric);
        commands.describe(
            "win.parametric",
            t("Parametric timeline"),
            section("Edit"),
            None,
        );
    }
}

/// The query dialog: a selection query with an operator; errors point at their column.
fn query_dialog(
    win: &adw::ApplicationWindow,
    vp: &Viewport,
    tt: Rc<dyn Fn(&str) -> String>,
    text: &str,
    problem: Option<String>,
) {
    let t = |s: &str| tt(s);
    let entry = adw::EntryRow::builder()
        .title(t("Query, e.g. face.area < 1 mm² and normal.z > 0.9"))
        .use_markup(false)
        .text(text)
        .build();
    let error = gtk::Label::builder()
        .wrap(true)
        .xalign(0.0)
        .css_classes(["error"])
        .visible(problem.is_some())
        .label(problem.clone().unwrap_or_default())
        .build();
    if problem.is_some() {
        entry.add_css_class("error");
    }
    let group = adw::PreferencesGroup::new();
    group.add(&entry);
    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(8)
        .build();
    content.append(&group);
    content.append(&error);
    let dialog = adw::AlertDialog::builder()
        .heading(t("Select by a query"))
        .body(t("Properties: kind, area, length, x, y, z, normal.z, vertices, tag, name, locked. Numbers may have units."))
        .extra_child(&content)
        .default_response("replace")
        .close_response("cancel")
        .build();
    dialog.add_responses(&[
        ("cancel", &t("Cancel")),
        ("add", &t("Add")),
        ("replace", &t("Select")),
    ]);
    dialog.set_response_appearance("replace", adw::ResponseAppearance::Suggested);
    dialog.set_close_response("cancel");
    let (vp, win2) = (vp.clone(), win.clone());
    let tt2 = tt.clone();
    dialog.connect_response(None, move |_, response| {
        let op = match response {
            "add" => Operator::Add,
            "replace" => Operator::Replace,
            _ => return,
        };
        let text = entry.text().to_string();
        let _ = &error;
        let r = {
            let mut st = vp.state.borrow_mut();
            let doc_state = st.doc.state().clone();
            let r = st
                .doc
                .selection
                .pick(&doc_state, PickMethod::Query { text }, Some(op));
            st.doc.selection_changed();
            st.sync();
            r
        };
        match r {
            Ok(_) => {
                vp.refresh();
                vp.notify_document();
            }
            Err(e) => {
                // Ask again with the text kept and the problem shown.
                let problem = match &e {
                    sketch_doc::SelectionError::Query(q) => {
                        format!("{} ({} {})", tt2(q.message_id()), tt2("column"), q.column)
                    }
                    other => tt2(other.message_id()),
                };
                let (win, vp, tt) = (win2.clone(), vp.clone(), tt2.clone());
                let text = entry.text().to_string();
                gtk::glib::idle_add_local_once(move || {
                    query_dialog(&win, &vp, tt, &text, Some(problem))
                });
            }
        }
    });
    dialog.present(Some(win));
}
