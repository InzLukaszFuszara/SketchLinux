// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The tool frame widget of the Modify tab (ROADMAP §3.13, §7 M3.10): one frame for every
//! modelling tool, with its source, the three percentages, the scale of 100 %, the origin and
//! the lock. The frame is also shown in the status bar and drawn as a gizmo on the Modify tab.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use sketch_core::units::{format_length, format_number, parse_length};
use sketch_core::{Pov, PovParseError};
use sketch_doc::{ElementRef, FrameSource, Input, ToolFrame};

use super::{group, labelled_entry, ribbon_button, ribbon_toggle, strings};
use crate::viewport::Viewport;

type Tr = Rc<dyn Fn(&str) -> String>;

/// The frame of the current selection: a face, an edge, or two or three vertices.
fn picked(vp: &Viewport) -> Result<ToolFrame, &'static str> {
    let st = vp.state.borrow();
    let inputs: Vec<Input> = st
        .doc
        .selection
        .items()
        .iter()
        .filter_map(|e| match *e {
            ElementRef::Face { body, f } => Some(Input::Face { body, f }),
            ElementRef::Edge { body, a, b } => Some(Input::Edge { body, a, b }),
            ElementRef::Vertex { body, v } => Some(Input::Vertex { body, v }),
            _ => None,
        })
        .collect();
    let s = st.doc.state();
    sketch_doc::construct::picked_tool_frame(s, s.tool_frame(), &inputs)
        .map_err(|_| "Select a face, an edge, or two or three vertices to take the frame from")
}

/// The frame of a source chosen in the drop-down.
fn from_source(vp: &Viewport, source: FrameSource) -> Result<ToolFrame, &'static str> {
    match source {
        FrameSource::Picked => picked(vp),
        FrameSource::View => {
            let st = vp.state.borrow();
            let current = st.doc.state().tool_frame();
            current
                .facing(source, st.camera.eye() - st.camera.pivot)
                .map_err(|_| "The view has no direction")
        }
        _ => {
            let st = vp.state.borrow();
            let s = st.doc.state();
            Ok(s.tool_frame().with_source(s, source))
        }
    }
}

/// A one-line description of the frame for the status bar and screen readers.
pub(super) fn frame_text(f: &ToolFrame, tt: &Tr, comma: bool, unit: sketch_core::Unit) -> String {
    let pct = |v: f64| format!("{} %", format_number(v, 2, comma));
    let mut text = format!(
        "{}: {} ({}; {}; {}; 100 % = {})",
        tt("Frame"),
        tt(f.source.label()),
        pct(f.pov.x),
        pct(f.pov.y),
        pct(f.pov.z),
        format_length(f.scale, unit, 2, comma)
    );
    if f.locked {
        text = format!("{text} · {}", tt("locked"));
    }
    text
}

/// Builds the Tool frame group and the status bar label, kept in step with the document.
pub(super) fn frame_group(
    viewport: &Viewport,
    tt: &Tr,
    comma: bool,
    show_error: Rc<dyn Fn(String)>,
) -> (gtk::Box, gtk::Label) {
    let t = |id: &str| tt(id);
    let syncing = Rc::new(Cell::new(false));
    let source = gtk::DropDown::builder()
        .model(&strings(
            &FrameSource::ALL
                .iter()
                .map(|s| t(s.label()))
                .collect::<Vec<_>>(),
        ))
        .tooltip_text(t(
            "Where the tool frame comes from: the active plane, a typed vector, the selected face, edge or vertices, the view or the world",
        ))
        .valign(gtk::Align::Center)
        .build();
    crate::a11y::name(&source, &t("Tool frame source"));
    let vector = gtk::Entry::builder()
        .width_chars(13)
        .css_classes(["ribbon-field"])
        .tooltip_text(t("Tool frame vector: x; y; z in %, e.g. 0; 0; 100 (Enter)"))
        .build();
    crate::a11y::name(&vector, &t("Tool frame vector"));
    let scale = gtk::Entry::builder()
        .width_chars(8)
        .css_classes(["ribbon-field"])
        .tooltip_text(t("Scale of 100 % of the tool frame, e.g. 1 m (Enter)"))
        .build();
    crate::a11y::name(&scale, &t("Tool frame scale of 100 %"));
    let origin = gtk::Entry::builder()
        .width_chars(14)
        .css_classes(["ribbon-field"])
        .tooltip_text(t("Tool frame origin: x; y; z, e.g. 0; 0; 50 mm (Enter)"))
        .build();
    crate::a11y::name(&origin, &t("Tool frame origin"));
    let lock = ribbon_toggle(
        "🔒",
        &t("Lock"),
        &t("Keep the tool frame and its scale when you switch tools"),
    );
    let status = gtk::Label::builder().xalign(0.0).build();

    let apply = {
        let (vp, tt, show_error) = (viewport.clone(), tt.clone(), show_error.clone());
        Rc::new(move |r: Result<(), String>| match r {
            Ok(()) => {
                vp.refresh();
                vp.notify_document();
            }
            Err(e) => show_error(tt(&e)),
        })
    };
    {
        let (vp, syncing, apply) = (viewport.clone(), syncing.clone(), apply.clone());
        source.connect_selected_notify(move |d| {
            if syncing.get() {
                return;
            }
            let Some(s) = FrameSource::ALL.get(d.selected() as usize).copied() else {
                return;
            };
            let r = from_source(&vp, s).map_err(str::to_owned).and_then(|f| {
                vp.state
                    .borrow_mut()
                    .store_tool_frame(f, false)
                    .map_err(|e| e.message_id().to_owned())
            });
            apply(r);
        });
    }
    {
        let (vp, apply) = (viewport.clone(), apply.clone());
        vector.connect_activate(move |e| {
            let r = Pov::parse(&e.text())
                .map_err(|err| err.to_string())
                .and_then(|pov| {
                    vp.state
                        .borrow_mut()
                        .edit_tool_frame(
                            |f| {
                                f.pov = pov;
                                f.source = FrameSource::Typed;
                            },
                            false,
                        )
                        .map_err(|e| e.message_id().to_owned())
                });
            e.set_css_classes(if r.is_ok() {
                &["ribbon-field"]
            } else {
                &["ribbon-field", "error"]
            });
            apply(r);
        });
    }
    {
        let (vp, apply) = (viewport.clone(), apply.clone());
        scale.connect_activate(move |e| {
            let unit = vp.state.borrow().unit;
            let r = parse_length(&e.text(), unit)
                .ok()
                .and_then(|mm| sketch_core::check_scale(mm).ok())
                .ok_or_else(|| PovParseError::Scale.to_string())
                .and_then(|mm| {
                    vp.state
                        .borrow_mut()
                        .edit_tool_frame(|f| f.scale = mm, false)
                        .map_err(|e| e.message_id().to_owned())
                });
            e.set_css_classes(if r.is_ok() {
                &["ribbon-field"]
            } else {
                &["ribbon-field", "error"]
            });
            apply(r);
        });
    }
    {
        let (vp, apply) = (viewport.clone(), apply.clone());
        origin.connect_activate(move |e| {
            let unit = vp.state.borrow().unit;
            let r = sketch_core::pov::parse_point(&e.text(), unit)
                .ok_or_else(|| PovParseError::Origin.to_string())
                .and_then(|o| {
                    vp.state
                        .borrow_mut()
                        .edit_tool_frame(|f| f.origin = o, false)
                        .map_err(|e| e.message_id().to_owned())
                });
            e.set_css_classes(if r.is_ok() {
                &["ribbon-field"]
            } else {
                &["ribbon-field", "error"]
            });
            apply(r);
        });
    }
    {
        let (vp, syncing, apply) = (viewport.clone(), syncing.clone(), apply.clone());
        lock.connect_toggled(move |b| {
            if syncing.get() {
                return;
            }
            let on = b.is_active();
            let r = vp
                .state
                .borrow_mut()
                .edit_tool_frame(|f| f.locked = on, false)
                .map_err(|e| e.message_id().to_owned());
            apply(r);
        });
    }
    // Fields follow the document (undo, open, gizmo drags, scripts).
    let refresh = {
        let (vp, tt) = (viewport.clone(), tt.clone());
        let (source, vector, scale, origin, lock, status, syncing) = (
            source.clone(),
            vector.clone(),
            scale.clone(),
            origin.clone(),
            lock.clone(),
            status.clone(),
            syncing.clone(),
        );
        move || {
            let st = vp.state.borrow();
            let f = st.doc.state().tool_frame();
            let unit = st.unit;
            syncing.set(true);
            let i = FrameSource::ALL
                .iter()
                .position(|s| *s == f.source)
                .unwrap_or(0) as u32;
            if source.selected() != i {
                source.set_selected(i);
            }
            if lock.is_active() != f.locked {
                lock.set_active(f.locked);
            }
            syncing.set(false);
            if !vector.has_focus() {
                vector.set_text(&format!(
                    "{}; {}; {}",
                    format_number(f.pov.x, 2, comma),
                    format_number(f.pov.y, 2, comma),
                    format_number(f.pov.z, 2, comma)
                ));
                vector.set_css_classes(&["ribbon-field"]);
            }
            if !scale.has_focus() {
                scale.set_text(&format_length(f.scale, unit, 3, comma));
                scale.set_css_classes(&["ribbon-field"]);
            }
            if !origin.has_focus() {
                origin.set_text(&format!(
                    "{}; {}; {}",
                    format_length(f.origin.x, unit, 2, comma),
                    format_length(f.origin.y, unit, 2, comma),
                    format_length(f.origin.z, unit, 2, comma)
                ));
                origin.set_css_classes(&["ribbon-field"]);
            }
            let text = frame_text(&f, &tt, comma, unit);
            status.set_label(&text);
            crate::a11y::describe(&source, &text);
        }
    };
    refresh();
    viewport.connect_document(refresh);

    let source_w = {
        let b = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(2)
            .valign(gtk::Align::Center)
            .build();
        b.append(
            &gtk::Label::builder()
                .label(t("Source"))
                .css_classes(["caption", "ribbon-caption"])
                .xalign(0.0)
                .build(),
        );
        b.append(&source);
        b
    };
    let vector_w = labelled_entry(&t("Vector"), &vector);
    let scale_w = labelled_entry(&t("100 % ="), &scale);
    let origin_w = labelled_entry(&t("Origin"), &origin);
    (
        group(
            &t("Tool frame"),
            &[
                source_w.upcast_ref(),
                &vector_w,
                &scale_w,
                &origin_w,
                lock.upcast_ref(),
            ],
        ),
        status,
    )
}

/// The transform tools of the Modify tab (ROADMAP §7 M3.11): Move, Rotate, Scale, Mirror and
/// Array in the tool frame, with values typed in the Measurements box, and the Copy toggle.
/// Choosing another tool returns an unlocked tool frame to the active plane.
pub(super) fn tools_group(
    viewport: &Viewport,
    tt: &Tr,
    show_error: Rc<dyn Fn(String)>,
) -> (gtk::Box, gtk::ToggleButton) {
    let t = |id: &str| tt(id);
    let tools: [(&str, &str, &str, &str); 5] = [
        (
            "move",
            "↔",
            "Move",
            "Move the selection along U, W or N, or by the frame's vector: type u; w; n or V",
        ),
        (
            "rotate",
            "⟳",
            "Rotate",
            "Rotate the selection about N through the frame's origin: type an angle, or u 45",
        ),
        (
            "scale",
            "⤢",
            "Scale",
            "Scale the selection about the frame's origin: type a factor, or u; w; n factors",
        ),
        (
            "mirror",
            "⇋",
            "Mirror",
            "Mirror the selection across the frame's U–W plane: press Enter in the Measurements box",
        ),
        (
            "array",
            "⋯",
            "Array",
            "Copy the selection in a row or a circle: type count; spacing or count; angle°",
        ),
    ];
    let mut buttons: Vec<gtk::ToggleButton> = Vec::new();
    for (name, icon, caption, tip) in tools {
        let b = ribbon_toggle(icon, &t(caption), &t(tip));
        // Found by `SKETCHLINUX_TOOL`, which presses it as a click does (tests).
        b.add_css_class(&format!("tool-{name}"));
        if let Some(first) = buttons.first() {
            b.set_group(Some(first));
        }
        let (vp, show_error, tt) = (viewport.clone(), show_error.clone(), tt.clone());
        b.connect_toggled(move |b| {
            let tool = if b.is_active() {
                name
            } else if vp.state.borrow().tool == name {
                "select"
            } else {
                return;
            };
            // The borrow must end before `refresh` renders, which borrows the state again (a
            // temporary in a `match` scrutinee lives until the end of the `match`).
            let result = vp.state.borrow_mut().set_tool(tool);
            match result {
                Ok(()) => {
                    vp.refresh();
                    vp.notify_document();
                }
                Err(e) => show_error(tt(e.message_id())),
            }
        });
        buttons.push(b);
    }
    let copy = ribbon_toggle(
        "⧉",
        &t("Copy"),
        &t("Keep the original and transform a copy with new ids"),
    );
    {
        // The gizmo copies too while the toggle is on.
        let vp = viewport.clone();
        copy.connect_toggled(move |b| vp.state.borrow_mut().copy = b.is_active());
    }
    // Deletes what is selected: vertices, edges, faces and objects (one undoable step).
    let delete = ribbon_button(
        "✕",
        &t("Delete"),
        &t("Delete the selected vertices, edges, faces and objects (Delete)"),
    );
    delete.set_action_name(Some("win.delete"));
    let widgets: Vec<&gtk::Widget> = buttons
        .iter()
        .map(|b| b.upcast_ref())
        .chain([copy.upcast_ref(), delete.upcast_ref()])
        .collect();
    (group(&t("Tools"), &widgets), copy)
}
