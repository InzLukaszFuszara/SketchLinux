// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Soft group of the Select tab (ROADMAP §3.8, §7 M3.9): heat map on or off, inner and
//! outer radius typed in any unit or in percent, profile, centre on the selection, and the
//! legend of the colour-blind-safe heat map.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use sketch_core::Falloff;
use sketch_core::units::{format_length, parse_length_or_percent};

use super::{group, labelled_entry, ribbon_button, ribbon_toggle, strings};
use crate::viewport::Viewport;

/// Profiles in the order of the drop-down, with their message ids.
const PROFILES: [(Falloff, &str); 5] = [
    (Falloff::Smoothstep, "Smoothstep"),
    (Falloff::Cosine, "Cosine"),
    (Falloff::Gaussian, "Gaussian"),
    (Falloff::Linear, "Linear"),
    (Falloff::Constant, "Constant"),
];

/// The legend: the heat ramp from no effect (left) to full strength (right).
fn legend(tt: &Rc<dyn Fn(&str) -> String>) -> gtk::Widget {
    let area = gtk::DrawingArea::builder()
        .content_width(96)
        .content_height(12)
        .valign(gtk::Align::Center)
        .build();
    area.set_draw_func(|_, cr, w, h| {
        let n = 48;
        for i in 0..n {
            let [r, g, b] = sketch_render::heat_colour(f64::from(i) / f64::from(n - 1));
            cr.set_source_rgb(f64::from(r), f64::from(g), f64::from(b));
            let x0 = f64::from(w) * f64::from(i) / f64::from(n);
            cr.rectangle(x0, 0.0, f64::from(w) / f64::from(n) + 0.5, f64::from(h));
            let _ = cr.fill();
        }
    });
    let text = format!("{} → {}", tt("No effect"), tt("Full strength"));
    crate::a11y::name(&area, &tt("Heat map legend"));
    area.update_property(&[gtk::accessible::Property::Description(&text)]);
    let b = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(2)
        .valign(gtk::Align::Center)
        .build();
    b.append(&area);
    let row = gtk::Box::builder().build();
    row.append(
        &gtk::Label::builder()
            .label("0")
            .css_classes(["caption", "ribbon-caption"])
            .hexpand(true)
            .xalign(0.0)
            .build(),
    );
    row.append(
        &gtk::Label::builder()
            .label("1")
            .css_classes(["caption", "ribbon-caption"])
            .xalign(1.0)
            .build(),
    );
    b.append(&row);
    b.set_tooltip_text(Some(&text));
    b.upcast()
}

/// Builds the Soft group and keeps it in step with the document.
pub(super) fn soft_group(
    viewport: &Viewport,
    tt: &Rc<dyn Fn(&str) -> String>,
    comma: bool,
    show_error: Rc<dyn Fn(String)>,
) -> gtk::Box {
    let t = |id: &str| tt(id);
    let syncing = Rc::new(Cell::new(false));
    let show = ribbon_toggle(
        "◉",
        &t("Soft"),
        &t(
            "Turn the soft selection on or off: moves fade with the distance from the centre; the heat map shows the weights and the radius rings can be dragged",
        ),
    );
    let inner = gtk::Entry::builder()
        .width_chars(8)
        .css_classes(["ribbon-field"])
        .tooltip_text(t(
            "Inner radius: full strength inside, e.g. 10 mm or 5 % (Enter)",
        ))
        .build();
    let outer = gtk::Entry::builder()
        .width_chars(8)
        .css_classes(["ribbon-field"])
        .tooltip_text(t(
            "Outer radius: no effect beyond, e.g. 3 cm or 25 % (Enter)",
        ))
        .build();
    crate::a11y::name(&inner, &t("Inner radius"));
    crate::a11y::name(&outer, &t("Outer radius"));
    let profile = gtk::DropDown::builder()
        .model(&strings(
            &PROFILES.iter().map(|(_, n)| t(n)).collect::<Vec<_>>(),
        ))
        .tooltip_text(t("How the strength fades between the radii"))
        .valign(gtk::Align::Center)
        .build();
    crate::a11y::name(&profile, &t("Falloff profile"));
    let centre = ribbon_button(
        "⊕",
        &t("Centre"),
        &t("Centre the soft selection on the selection"),
    );

    {
        let (vp, syncing, tt, show_error) = (
            viewport.clone(),
            syncing.clone(),
            tt.clone(),
            show_error.clone(),
        );
        show.connect_toggled(move |b| {
            if syncing.get() {
                return;
            }
            // On: the falloff with its current values, centred on the selection the first
            // time; off: moves are rigid again. Each is one step of undo.
            let r = if b.is_active() {
                vp.state.borrow_mut().edit_soft(|_| {}, false)
            } else {
                vp.state
                    .borrow_mut()
                    .edit(sketch_doc::Operation::ClearSoftSelection)
                    .map(|_| ())
            };
            if let Err(e) = r {
                show_error(tt(e.message_id()));
            }
            vp.refresh();
            vp.notify_document();
        });
    }
    for (entry, is_inner) in [(inner.clone(), true), (outer.clone(), false)] {
        let (vp, tt, show_error) = (viewport.clone(), tt.clone(), show_error.clone());
        entry.connect_activate(move |e| {
            let (unit, scale) = {
                let st = vp.state.borrow();
                (st.unit, st.plane_scale)
            };
            let Ok(mm) = parse_length_or_percent(&e.text(), unit, scale) else {
                e.add_css_class("error");
                show_error(tt("Not a length"));
                return;
            };
            let r = vp.state.borrow_mut().edit_soft(
                |s| {
                    if is_inner {
                        s.r_in = mm;
                    } else {
                        s.r_out = mm;
                    }
                },
                false,
            );
            match r {
                Ok(()) => {
                    e.remove_css_class("error");
                    vp.refresh();
                    vp.notify_document();
                }
                Err(_) => {
                    e.add_css_class("error");
                    show_error(tt(
                        "Soft selection needs 0 ≤ inner radius ≤ outer radius and positive axis factors",
                    ));
                }
            }
        });
    }
    {
        let (vp, syncing) = (viewport.clone(), syncing.clone());
        profile.connect_selected_notify(move |d| {
            if syncing.get() {
                return;
            }
            let Some((f, _)) = PROFILES.get(d.selected() as usize) else {
                return;
            };
            let _ = vp.state.borrow_mut().edit_soft(|s| s.profile = *f, false);
            vp.refresh();
            vp.notify_document();
        });
    }
    {
        let (vp, tt, show_error) = (viewport.clone(), tt.clone(), show_error.clone());
        centre.connect_clicked(move |_| {
            let c = vp.state.borrow().selection_centre();
            match c {
                Some(c) => {
                    let _ = vp.state.borrow_mut().edit_soft(|s| s.centre = c, false);
                    vp.refresh();
                    vp.notify_document();
                }
                None => show_error(tt("Select something to centre the soft selection on")),
            }
        });
    }
    // Fields follow the document (undo, open, ring drags).
    let refresh = {
        let (vp, show, inner, outer, profile, syncing) = (
            viewport.clone(),
            show.clone(),
            inner.clone(),
            outer.clone(),
            profile.clone(),
            syncing.clone(),
        );
        move || {
            let st = vp.state.borrow();
            let soft = st.doc.state().soft.clone().unwrap_or_default();
            for (e, v) in [(&inner, soft.r_in), (&outer, soft.r_out)] {
                if !e.has_focus() {
                    e.set_text(&format_length(v, st.unit, 2, comma));
                    e.remove_css_class("error");
                }
            }
            let i = PROFILES
                .iter()
                .position(|(f, _)| *f == soft.profile)
                .unwrap_or(0) as u32;
            syncing.set(true);
            show.set_active(st.doc.state().soft.is_some());
            if profile.selected() != i {
                profile.set_selected(i);
            }
            syncing.set(false);
        }
    };
    refresh();
    viewport.connect_document(refresh);

    let inner_w = labelled_entry(&t("Inner"), &inner);
    let outer_w = labelled_entry(&t("Outer"), &outer);
    group(
        &t("Soft selection"),
        &[
            show.upcast_ref(),
            &inner_w,
            &outer_w,
            profile.upcast_ref(),
            centre.upcast_ref(),
            &legend(tt),
        ],
    )
}
