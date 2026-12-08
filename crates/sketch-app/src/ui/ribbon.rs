// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Ribbon pages wider than the window (ROADMAP §5.4): arrows at the left and right edge appear
//! when there is more to see that way. Pointing at an arrow scrolls the page smoothly, a click
//! moves it by most of its width, and the mouse wheel scrolls it sideways. On narrow windows
//! the tabs become a menu (see `tab_menu`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};

/// Scroll speed while the pointer rests on an arrow, in pixels per second.
const HOVER_SPEED: f64 = 520.0;
/// Pixels per wheel step.
const WHEEL_STEP: f64 = 48.0;
/// Part of the visible width a click on an arrow moves.
const CLICK_PAGE: f64 = 0.8;

/// Which way an arrow scrolls.
#[derive(Clone, Copy)]
enum Side {
    Left,
    Right,
}

impl Side {
    fn sign(self) -> f64 {
        match self {
            Side::Left => -1.0,
            Side::Right => 1.0,
        }
    }
}

/// The value `delta` away from `value`, kept between `lower` and `upper - page`.
fn scrolled(value: f64, delta: f64, lower: f64, upper: f64, page: f64) -> f64 {
    (value + delta).clamp(lower, (upper - page).max(lower))
}

/// Whether there is more to see before and after the visible part.
fn more(value: f64, lower: f64, upper: f64, page: f64) -> (bool, bool) {
    (value > lower + 0.5, value < upper - page - 0.5)
}

/// Moves the adjustment by `delta`, kept within its range; returns whether it moved.
fn scroll_by(adj: &gtk::Adjustment, delta: f64) -> bool {
    let value = scrolled(
        adj.value(),
        delta,
        adj.lower(),
        adj.upper(),
        adj.page_size(),
    );
    let moved = (value - adj.value()).abs() > f64::EPSILON;
    adj.set_value(value);
    moved
}

/// Whether there is more to see to the left and to the right.
fn overflow(adj: &gtk::Adjustment) -> (bool, bool) {
    more(adj.value(), adj.lower(), adj.upper(), adj.page_size())
}

fn arrow(side: Side, tr: &dyn Fn(&str) -> String) -> gtk::Button {
    let (icon, name) = match side {
        Side::Left => ("go-previous-symbolic", "Scroll the ribbon left"),
        Side::Right => ("go-next-symbolic", "Scroll the ribbon right"),
    };
    let b = gtk::Button::builder()
        .icon_name(icon)
        .css_classes(["flat", "ribbon-arrow"])
        .halign(match side {
            Side::Left => gtk::Align::Start,
            Side::Right => gtk::Align::End,
        })
        .valign(gtk::Align::Fill)
        .visible(false)
        .tooltip_text(format!(
            "{} ({})",
            tr(name),
            tr("point at the arrow to scroll, click to jump")
        ))
        .build();
    b.update_property(&[gtk::accessible::Property::Label(&tr(name))]);
    b
}

/// Wraps a ribbon page so that it scrolls sideways with arrows when it is wider than the window.
pub fn scrolling(content: &gtk::Box, tr: &dyn Fn(&str) -> String) -> gtk::Overlay {
    let scroller = gtk::ScrolledWindow::builder()
        .child(content)
        // No scrollbar: the arrows and the wheel scroll the page.
        .hscrollbar_policy(gtk::PolicyType::External)
        .vscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true)
        .build();
    let overlay = gtk::Overlay::builder().child(&scroller).build();
    let adj = scroller.hadjustment();
    let left = arrow(Side::Left, tr);
    let right = arrow(Side::Right, tr);
    overlay.add_overlay(&left);
    overlay.add_overlay(&right);

    // The arrows show only where there is more to see.
    let update: Rc<dyn Fn()> = {
        let (adj, left, right) = (adj.clone(), left.clone(), right.clone());
        Rc::new(move || {
            let (l, r) = overflow(&adj);
            left.set_visible(l);
            right.set_visible(r);
        })
    };
    for prop in ["value", "upper", "page-size"] {
        let update = update.clone();
        adj.connect_notify_local(Some(prop), move |_, _| update());
    }

    for (button, side) in [(&left, Side::Left), (&right, Side::Right)] {
        // Pointing at an arrow scrolls smoothly until the pointer leaves or the end is reached.
        let tick: Rc<RefCell<Option<gtk::TickCallbackId>>> = Rc::default();
        let last: Rc<Cell<Option<i64>>> = Rc::default();
        let motion = gtk::EventControllerMotion::new();
        {
            let (adj, tick, last) = (adj.clone(), tick.clone(), last.clone());
            let widget = scroller.clone();
            motion.connect_enter(move |_, _, _| {
                if tick.borrow().is_some() {
                    return;
                }
                last.set(None);
                let (adj, last, tick_inner) = (adj.clone(), last.clone(), tick.clone());
                let id = widget.add_tick_callback(move |_, clock| {
                    let now = clock.frame_time();
                    let dt = last.get().map_or(0.0, |t| (now - t) as f64 / 1e6);
                    last.set(Some(now));
                    if scroll_by(&adj, side.sign() * HOVER_SPEED * dt.min(0.1)) || dt == 0.0 {
                        glib::ControlFlow::Continue
                    } else {
                        tick_inner.borrow_mut().take();
                        glib::ControlFlow::Break
                    }
                });
                *tick.borrow_mut() = Some(id);
            });
        }
        {
            let tick = tick.clone();
            motion.connect_leave(move |_| {
                if let Some(id) = tick.borrow_mut().take() {
                    id.remove();
                }
            });
        }
        button.add_controller(motion);
        // A click (or Enter and Space with the keyboard) moves by most of the visible width.
        let adj = adj.clone();
        button.connect_clicked(move |_| {
            scroll_by(&adj, side.sign() * adj.page_size() * CLICK_PAGE);
        });
    }

    // The mouse wheel scrolls the page sideways.
    let wheel = gtk::EventControllerScroll::new(
        gtk::EventControllerScrollFlags::BOTH_AXES | gtk::EventControllerScrollFlags::DISCRETE,
    );
    wheel.set_propagation_phase(gtk::PropagationPhase::Capture);
    {
        let adj = adj.clone();
        wheel.connect_scroll(move |_, dx, dy| {
            let (l, r) = overflow(&adj);
            if !(l || r) {
                return glib::Propagation::Proceed;
            }
            scroll_by(&adj, (dx + dy) * WHEEL_STEP);
            glib::Propagation::Stop
        });
    }
    overlay.add_controller(wheel);
    overlay
}

/// The tabs as a menu, for windows too narrow to show them side by side: a button naming the
/// current tab opens a menu of all of them (`ribbon.tab`; like every popover menu it scrolls on
/// low screens).
pub fn tab_menu(
    stack: &gtk::Stack,
    tabs: &[(&str, String)],
    tr: &dyn Fn(&str) -> String,
) -> gtk::MenuButton {
    let menu = gio::Menu::new();
    for (name, title) in tabs {
        menu.append(Some(title), Some(&format!("ribbon.tab::{name}")));
    }
    let current = stack.visible_child_name().unwrap_or_default();
    let action = gio::SimpleAction::new_stateful(
        "tab",
        Some(glib::VariantTy::STRING),
        &current.to_variant(),
    );
    {
        let stack = stack.clone();
        action.connect_activate(move |a, target| {
            if let Some(name) = target.and_then(|v| v.get::<String>()) {
                stack.set_visible_child_name(&name);
                a.set_state(&name.to_variant());
            }
        });
    }
    let group = gio::SimpleActionGroup::new();
    group.add_action(&action);

    let label = gtk::Label::new(None);
    let content = gtk::Box::builder().spacing(6).build();
    content.append(&gtk::Image::from_icon_name("open-menu-symbolic"));
    content.append(&label);
    let button = gtk::MenuButton::builder()
        .child(&content)
        .menu_model(&menu)
        .always_show_arrow(true)
        .halign(gtk::Align::Start)
        .hexpand(true)
        .margin_start(8)
        .margin_top(4)
        .visible(false)
        .tooltip_text(tr("Choose a ribbon tab"))
        .build();
    button.insert_action_group("ribbon", Some(&group));
    let titles: Vec<(String, String)> = tabs
        .iter()
        .map(|(n, t)| ((*n).to_owned(), t.replace('_', "")))
        .collect();
    let show = {
        let (button, label, action, stack, tr_tabs) = (
            button.clone(),
            label.clone(),
            action.clone(),
            stack.clone(),
            tr("Ribbon tabs"),
        );
        move || {
            let name = stack.visible_child_name().unwrap_or_default();
            let title = titles
                .iter()
                .find(|(n, _)| *n == name.as_str())
                .map(|(_, t)| t.clone())
                .unwrap_or_default();
            label.set_label(&title);
            button.update_property(&[gtk::accessible::Property::Label(&format!(
                "{tr_tabs}: {title}"
            ))]);
            action.set_state(&name.to_variant());
        }
    };
    show();
    stack.connect_visible_child_notify(move |_| show());
    button
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrolling_stays_within_the_page() {
        // A page 1000 px wide seen through 400 px.
        let (lower, upper, page) = (0.0, 1000.0, 400.0);
        assert_eq!(more(0.0, lower, upper, page), (false, true));
        assert_eq!(scrolled(0.0, 250.0, lower, upper, page), 250.0);
        assert_eq!(more(250.0, lower, upper, page), (true, true));
        assert_eq!(scrolled(250.0, 10_000.0, lower, upper, page), 600.0);
        assert_eq!(more(600.0, lower, upper, page), (true, false));
        assert_eq!(scrolled(600.0, -10_000.0, lower, upper, page), 0.0);
        // Half a pixel from either end counts as the end.
        assert_eq!(more(0.4, lower, upper, page), (false, true));
        assert_eq!(more(599.6, lower, upper, page), (true, false));
    }

    #[test]
    fn a_page_that_fits_does_not_scroll() {
        assert_eq!(scrolled(0.0, 50.0, 0.0, 300.0, 400.0), 0.0);
        assert_eq!(more(0.0, 0.0, 300.0, 400.0), (false, false));
        assert_eq!(more(0.0, 0.0, 400.0, 400.0), (false, false));
    }
}
