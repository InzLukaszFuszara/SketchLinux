// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The tool frame widget of the Modify tab (ROADMAP §3.13, §7 M3.10): one frame for every
//! modelling tool, with its source, its origin in the active unit, its angles in the chosen
//! angle unit (as a plane's) and the lock. The frame is also shown in the status bar and drawn
//! as a gizmo on the Modify tab.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use glam::DVec3;
use sketch_core::units::{format_angle, format_length, parse_angles_in};
use sketch_core::{AngleUnit, PovParseError};
use sketch_doc::{DocError, ElementRef, FrameSource, Input, ToolFrame};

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
        FrameSource::Selection => {
            let st = vp.state.borrow();
            let items: Vec<ElementRef> = st.doc.selection.items().iter().copied().collect();
            let s = st.doc.state();
            s.tool_frame()
                .at_selection(s, &items)
                .ok_or("Nothing selected")
        }
        _ => {
            let st = vp.state.borrow();
            let s = st.doc.state();
            Ok(s.tool_frame().with_source(s, source))
        }
    }
}

/// A one-line description of the frame for the status bar and screen readers: its source,
/// origin and angles, as the plane's.
pub(super) fn frame_text(
    f: &ToolFrame,
    tt: &Tr,
    comma: bool,
    unit: sketch_core::Unit,
    angles: AngleUnit,
) -> String {
    let len = |v: f64| format_length(v, unit, 2, comma);
    let a = f.angles().unwrap_or_default();
    let ang = |v: f64| format_angle(v, angles, 2, comma);
    let mut text = format!(
        "{}: {} ({}; {}; {} · {}; {}; {})",
        tt("Frame"),
        tt(f.source.label()),
        len(f.origin.x),
        len(f.origin.y),
        len(f.origin.z),
        ang(a.x),
        ang(a.y),
        ang(a.z)
    );
    if f.locked {
        text = format!("{text} · {}", tt("locked"));
    }
    text
}

/// A ribbon field for one axis.
fn axis_entry(tooltip: &str, name: &str) -> gtk::Entry {
    let e = gtk::Entry::builder()
        .width_chars(8)
        .input_purpose(gtk::InputPurpose::Number)
        .css_classes(["ribbon-field"])
        .tooltip_text(tooltip)
        .build();
    crate::a11y::name(&e, name);
    e
}

/// Marks fields as wrong or right.
fn mark(fields: &[gtk::Entry], ok: bool) {
    for e in fields {
        e.set_css_classes(if ok {
            &["ribbon-field"]
        } else {
            &["ribbon-field", "error"]
        });
    }
}

/// Builds the Tool frame groups (source and lock; position; angles with the angle unit) and
/// the status bar label, kept in step with the document.
pub(super) fn frame_groups(
    viewport: &Viewport,
    tt: &Tr,
    comma: bool,
    angle_unit: &gtk::DropDown,
    show_error: Rc<dyn Fn(String)>,
) -> (Vec<gtk::Box>, gtk::Label) {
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
            "Where the tool frame comes from: the active plane, the centre of the selection, typed values, the selected face, edge or vertices, the view or the world",
        ))
        .valign(gtk::Align::Center)
        .build();
    crate::a11y::name(&source, &t("Tool frame source"));
    let axes = ["X", "Y", "Z"];
    let position: Vec<gtk::Entry> = axes
        .iter()
        .map(|axis| {
            axis_entry(
                &format!(
                    "{} {axis} (Enter)",
                    t("Position of the tool frame's origin in the active unit, along")
                ),
                &format!("{} {axis}", t("Tool frame position")),
            )
        })
        .collect();
    let angles: Vec<gtk::Entry> = axes
        .iter()
        .map(|axis| {
            axis_entry(
                &format!(
                    "{} {axis} (Enter)",
                    t("Angle of the tool frame about its origin, turning about the world axis")
                ),
                &format!("{} {axis}", t("Tool frame angle")),
            )
        })
        .collect();
    let lock = ribbon_toggle(
        "🔒",
        &t("Lock"),
        &t("Keep the tool frame when you switch tools"),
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
        let apply_position = {
            let (vp, apply, fields) = (viewport.clone(), apply.clone(), position.clone());
            Rc::new(move || {
                let unit = vp.state.borrow().unit;
                let text = fields
                    .iter()
                    .map(|e| e.text().to_string())
                    .collect::<Vec<_>>()
                    .join(";");
                let r = sketch_core::pov::parse_point(&text, unit)
                    .ok_or_else(|| PovParseError::Origin.to_string())
                    .and_then(|o| {
                        vp.state
                            .borrow_mut()
                            .edit_tool_frame(|f| f.origin = o, false)
                            .map_err(|e| e.message_id().to_owned())
                    });
                mark(&fields, r.is_ok());
                apply(r);
            })
        };
        for e in &position {
            let f = apply_position.clone();
            e.connect_activate(move |_| f());
        }
    }
    {
        let apply_angles = {
            let (vp, apply, fields) = (viewport.clone(), apply.clone(), angles.clone());
            Rc::new(move || {
                let unit = vp.state.borrow().angle_unit;
                let text = fields
                    .iter()
                    .map(|e| e.text().to_string())
                    .collect::<Vec<_>>()
                    .join(";");
                let r = parse_angles_in(&text, unit)
                    .ok_or_else(|| "Enter three angles, e.g. 0; 45; 0".to_owned())
                    .and_then(|a| {
                        let current = vp.state.borrow().doc.state().tool_frame();
                        current
                            .turned(DVec3::from(a))
                            .map_err(|e| DocError::Pov(e).message_id().to_owned())
                    })
                    .and_then(|turned| {
                        let frame = ToolFrame {
                            source: FrameSource::Typed,
                            ..turned
                        };
                        vp.state
                            .borrow_mut()
                            .store_tool_frame(frame, false)
                            .map_err(|e| e.message_id().to_owned())
                    });
                mark(&fields, r.is_ok());
                apply(r);
            })
        };
        for e in &angles {
            let f = apply_angles.clone();
            e.connect_activate(move |_| f());
        }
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
    // Fields follow the document (undo, open, gizmo drags, scripts) and the units.
    let refresh = {
        let (vp, tt) = (viewport.clone(), tt.clone());
        let (source, position, angles, lock, status, syncing) = (
            source.clone(),
            position.clone(),
            angles.clone(),
            lock.clone(),
            status.clone(),
            syncing.clone(),
        );
        move || {
            let st = vp.state.borrow();
            let f = st.doc.state().tool_frame();
            let (unit, angle_unit) = (st.unit, st.angle_unit);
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
            for (e, v) in position.iter().zip(f.origin.to_array()) {
                if !e.has_focus() {
                    e.set_text(&format_length(v, unit, 2, comma));
                    e.set_css_classes(&["ribbon-field"]);
                }
            }
            let a = f.angles().unwrap_or_default();
            for (e, v) in angles.iter().zip(a.to_array()) {
                if !e.has_focus() {
                    e.set_text(&format_angle(v, angle_unit, 2, comma));
                    e.set_css_classes(&["ribbon-field"]);
                }
            }
            let text = frame_text(&f, &tt, comma, unit, angle_unit);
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
    let labelled = |fields: &[gtk::Entry]| -> Vec<gtk::Widget> {
        fields
            .iter()
            .zip(axes)
            .map(|(e, l)| labelled_entry(l, e))
            .collect()
    };
    let position_w = labelled(&position);
    let mut angles_w = labelled(&angles);
    angles_w.push(angle_unit.clone().upcast());
    (
        vec![
            group(
                &t("Tool frame"),
                &[source_w.upcast_ref(), lock.upcast_ref()],
            ),
            group(&t("Position"), &position_w.iter().collect::<Vec<_>>()),
            group(&t("Angles"), &angles_w.iter().collect::<Vec<_>>()),
        ],
        status,
    )
}

/// The transform tools of the Modify tab (ROADMAP §7 M3.11): Move, Rotate and Scale in the tool
/// frame, with values typed in the Measurements box or dragged on the gizmo; Mirror, which acts
/// at once; Array, which asks for its count and step; Cut out, which takes what lies in the
/// section out of the selection; and the Copy toggle. They act on what the
/// Select tab selected. Choosing another tool returns an unlocked tool frame to the active plane.
pub(super) fn tools_group(
    viewport: &Viewport,
    tt: &Tr,
    show_error: Rc<dyn Fn(String)>,
) -> (gtk::Box, gtk::ToggleButton) {
    let t = |id: &str| tt(id);
    let tools: [(&str, &str, &str, &str); 3] = [
        (
            "move",
            "↔",
            "Move",
            "Move the selection along U, W or N: type u; w; n",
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
    // Runs one transform on the selection, as the Measurements box does.
    let run = {
        let (vp, show_error, tt, copy) = (
            viewport.clone(),
            show_error.clone(),
            tt.clone(),
            copy.clone(),
        );
        Rc::new(move |tool: &str, text: &str| -> bool {
            let (unit, angles, frame) = {
                let st = vp.state.borrow();
                (st.unit, st.angle_unit, st.doc.state().tool_frame())
            };
            let r = sketch_doc::TransformKind::parse(tool, text, unit, angles, &frame)
                .map_err(str::to_owned)
                .and_then(|kind| vp.state.borrow_mut().transform(kind, copy.is_active()));
            match r {
                Ok(()) => {
                    vp.refresh();
                    vp.notify_document();
                    true
                }
                Err(e) => {
                    show_error(tt(&e));
                    false
                }
            }
        })
    };
    let mirror = ribbon_button(
        "⇋",
        &t("Mirror"),
        &t("Mirror the selection across the tool frame's U–W plane"),
    );
    mirror.add_css_class("tool-mirror");
    {
        let run = run.clone();
        mirror.connect_clicked(move |_| {
            run("mirror", "");
        });
    }
    // Array: a count and a spacing (a row along U) or an angle (a circle about N).
    let array_entry = gtk::Entry::builder()
        .width_chars(14)
        .placeholder_text("5; 100 mm")
        .tooltip_text(t(
            "count; spacing for a row along U, or count; angle° for a circle about N (Enter)",
        ))
        .build();
    crate::a11y::name(&array_entry, &t("Array count and step"));
    // A plain ribbon button, so that its caption lines up with the others; it opens the
    // entry below itself.
    let array = ribbon_button(
        "⋯",
        &t("Array"),
        &t("Copy the selection in a row or a circle: type count; spacing or count; angle°"),
    );
    array.add_css_class("tool-array");
    crate::a11y::name(&array, &t("Array"));
    let popover = gtk::Popover::builder().child(&array_entry).build();
    popover.set_parent(&array);
    {
        let popover = popover.clone();
        array.connect_clicked(move |_| popover.popup());
    }
    {
        // A popover set on a widget by hand is unparented with it.
        let popover = popover.clone();
        array.connect_destroy(move |_| popover.unparent());
    }
    {
        let (run, popover) = (run.clone(), popover.clone());
        array_entry.connect_activate(move |e| {
            if run("array", &e.text()) {
                e.set_text("");
                popover.popdown();
            }
        });
    }
    {
        // The gizmo copies too while the toggle is on.
        let vp = viewport.clone();
        copy.connect_toggled(move |b| vp.state.borrow_mut().copy = b.is_active());
    }
    // Cut out: what lies in the section becomes a child object of its own (ROADMAP §3.15).
    let cut_out = ribbon_button(
        "✂",
        &t("Cut out"),
        &t(
            "Take what lies in the section out of the selected objects or faces as a child object; with Copy the original stays whole",
        ),
    );
    cut_out.add_css_class("tool-cut-out");
    {
        let (vp, show_error, tt, copy) = (
            viewport.clone(),
            show_error.clone(),
            tt.clone(),
            copy.clone(),
        );
        cut_out.connect_clicked(move |_| {
            let r = vp.state.borrow_mut().cut_out(copy.is_active());
            match r {
                Ok(()) => {
                    vp.refresh();
                    vp.notify_document();
                }
                Err(e) => show_error(tt(&e)),
            }
        });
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
        .chain([
            mirror.upcast_ref(),
            array.upcast_ref(),
            cut_out.upcast_ref(),
            copy.upcast_ref(),
            delete.upcast_ref(),
        ])
        .collect();
    (group(&t("Tools"), &widgets), copy)
}
