// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Physics tags for the export to MuJoCo (MJCF) in the inspector: mass, density, friction,
//! contacts and one joint of the selected object, and the simulation settings of the
//! document. Every change is one undoable edit; a field that is cleared is left out of the
//! tags, so MuJoCo's default applies. Joints after the first, sites and actuators are kept as
//! they are (scripts set them).

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use glam::DVec3;
use sketch_doc::mjcf::{Joint, JointKind, Mjcf, MjcfModel};
use sketch_doc::{ElementRef, Id, ObjectKind, Operation};

use crate::viewport::Viewport;

type Tr = Rc<dyn Fn(&str) -> String>;

/// Contact dimensions offered, after "Default".
const CONDIMS: [u8; 4] = [1, 3, 4, 6];

/// Joint kinds offered, after "No joint" (labels translated).
const JOINT_LABELS: [&str; 4] = ["Hinge", "Slide", "Ball", "Free"];

/// The two inspector groups: the selected object's tags and the simulation settings.
#[derive(Clone)]
pub struct Physics {
    pub object: adw::PreferencesGroup,
    pub simulation: adw::PreferencesGroup,
    rows: Rc<Rows>,
    vp: Viewport,
    tr: Tr,
    comma: bool,
    changed: Rc<dyn Fn()>,
    /// Set while the rows are filled from the document, so that no edit is made.
    syncing: Rc<Cell<bool>>,
}

struct Rows {
    mass: adw::EntryRow,
    density: adw::EntryRow,
    friction: adw::EntryRow,
    condim: adw::ComboRow,
    collides: adw::SwitchRow,
    joint: adw::ComboRow,
    joint_name: adw::EntryRow,
    axis: adw::EntryRow,
    range: adw::EntryRow,
    gravity: adw::EntryRow,
    timestep: adw::EntryRow,
}

/// Why a typed value was not taken.
enum Refused {
    /// Not numbers, or the wrong count of them.
    Format,
    /// The document refused the edit (translated by message id).
    Doc(&'static str),
}

fn entry(title: &str) -> adw::EntryRow {
    adw::EntryRow::builder()
        .title(title)
        .show_apply_button(true)
        .build()
}

/// Parses numbers separated by spaces or semicolons; with a decimal comma, commas are
/// decimal separators.
fn numbers(text: &str, comma: bool) -> Option<Vec<f64>> {
    text.split(|c: char| c.is_whitespace() || c == ';' || (!comma && c == ','))
        .filter(|s| !s.is_empty())
        .map(|s| {
            let s = if comma {
                s.replace(',', ".")
            } else {
                s.to_owned()
            };
            s.parse::<f64>().ok().filter(|v| v.is_finite())
        })
        .collect()
}

/// `n` numbers, or nothing for an empty field.
fn optional<const N: usize>(text: &str, comma: bool) -> Result<Option<[f64; N]>, Refused> {
    if text.trim().is_empty() {
        return Ok(None);
    }
    let v = numbers(text, comma).ok_or(Refused::Format)?;
    v.try_into().map(Some).map_err(|_| Refused::Format)
}

fn show(v: f64, comma: bool) -> String {
    let s = format!("{v}");
    if comma { s.replace('.', ",") } else { s }
}

fn show_all(v: &[f64], comma: bool) -> String {
    let sep = if comma { "; " } else { " " };
    v.iter()
        .map(|x| show(*x, comma))
        .collect::<Vec<_>>()
        .join(sep)
}

fn set_text(row: &adw::EntryRow, text: &str) {
    // Leave a field being typed in alone.
    if row.text() != text && !row.has_focus() && row.focus_child().is_none() {
        row.set_text(text);
    }
}

impl Physics {
    pub fn new(vp: &Viewport, tr: Tr, comma: bool, changed: Rc<dyn Fn()>) -> Self {
        let t = |s: &str| tr(s);
        let object = adw::PreferencesGroup::builder()
            .title(t("Physics (MJCF)"))
            .description(t(
                "Tags for the export to MuJoCo; an empty field keeps MuJoCo's default",
            ))
            .build();
        let simulation = adw::PreferencesGroup::builder()
            .title(t("Simulation (MuJoCo)"))
            .build();
        let combo = |title: &str, items: Vec<String>| {
            let refs: Vec<&str> = items.iter().map(String::as_str).collect();
            adw::ComboRow::builder()
                .title(title)
                .model(&gtk::StringList::new(&refs))
                .build()
        };
        let rows = Rows {
            mass: entry(&t("Mass (kg)")),
            density: entry(&t("Density (kg/m³)")),
            friction: entry(&t("Friction: sliding, torsional, rolling")),
            condim: combo(
                &t("Contact dimension"),
                std::iter::once(t("Default"))
                    .chain(CONDIMS.iter().map(u8::to_string))
                    .collect(),
            ),
            collides: adw::SwitchRow::builder()
                .title(t("Collides with other bodies"))
                .build(),
            joint: combo(
                &t("Joint"),
                std::iter::once(t("No joint"))
                    .chain(JOINT_LABELS.iter().map(|l| t(l)))
                    .collect(),
            ),
            joint_name: entry(&t("Joint name")),
            axis: entry(&t("Joint axis")),
            range: entry(&t("Joint range (degrees or mm)")),
            gravity: entry(&t("Gravity (m/s²)")),
            timestep: entry(&t("Time step (s)")),
        };
        for r in [&rows.mass, &rows.density, &rows.friction] {
            object.add(r);
        }
        object.add(&rows.condim);
        object.add(&rows.collides);
        object.add(&rows.joint);
        for r in [&rows.joint_name, &rows.axis, &rows.range] {
            object.add(r);
        }
        simulation.add(&rows.gravity);
        simulation.add(&rows.timestep);
        let this = Self {
            object,
            simulation,
            rows: Rc::new(rows),
            vp: vp.clone(),
            tr,
            comma,
            changed,
            syncing: Rc::default(),
        };
        this.connect();
        this
    }

    /// The single selected object, if exactly one object is selected.
    fn selected(&self) -> Option<Id> {
        let st = self.vp.state.borrow();
        let items = st.doc.selection.items();
        match (items.len(), items.first()) {
            (1, Some(ElementRef::Object(id))) => Some(*id),
            _ => None,
        }
    }

    /// Applies a change of the selected object's tags.
    fn edit_tags(
        &self,
        row: &impl IsA<gtk::Widget>,
        change: impl FnOnce(&mut Mjcf) -> Result<(), Refused>,
    ) {
        if self.syncing.get() {
            return;
        }
        let Some(object) = self.selected() else {
            return;
        };
        let mut tags = {
            let st = self.vp.state.borrow();
            st.doc
                .state()
                .objects
                .get(&object)
                .and_then(|o| o.mjcf.as_deref().cloned())
                .unwrap_or_default()
        };
        let result = change(&mut tags).and_then(|()| {
            let op = Operation::SetMjcf {
                object,
                mjcf: Some(tags),
            };
            self.vp
                .state
                .borrow_mut()
                .edit(op)
                .map(|_| ())
                .map_err(|e| Refused::Doc(e.message_id()))
        });
        self.report(row, result);
    }

    /// Applies a change of the simulation settings.
    fn edit_model(
        &self,
        row: &impl IsA<gtk::Widget>,
        change: impl FnOnce(&mut MjcfModel) -> Result<(), Refused>,
    ) {
        if self.syncing.get() {
            return;
        }
        let mut model = self
            .vp
            .state
            .borrow()
            .doc
            .state()
            .mjcf
            .clone()
            .unwrap_or_default();
        let result = change(&mut model).and_then(|()| {
            let op = Operation::SetMjcfModel { model: Some(model) };
            self.vp
                .state
                .borrow_mut()
                .edit(op)
                .map(|_| ())
                .map_err(|e| Refused::Doc(e.message_id()))
        });
        self.report(row, result);
    }

    /// Marks a refused value on its row (red, with the reason as tooltip and description).
    fn report(&self, row: &impl IsA<gtk::Widget>, result: Result<(), Refused>) {
        let row = row.as_ref();
        match result {
            Ok(()) => {
                row.remove_css_class("error");
                row.set_tooltip_text(None);
                row.update_state(&[gtk::accessible::State::Invalid(
                    gtk::AccessibleInvalidState::False,
                )]);
                (self.changed)();
            }
            Err(e) => {
                let message = (self.tr)(match e {
                    Refused::Format => "Type numbers separated by spaces",
                    Refused::Doc(id) => id,
                });
                row.add_css_class("error");
                row.set_tooltip_text(Some(&message));
                row.update_state(&[gtk::accessible::State::Invalid(
                    gtk::AccessibleInvalidState::True,
                )]);
                row.update_property(&[gtk::accessible::Property::Description(&message)]);
            }
        }
    }

    fn connect(&self) {
        let r = &self.rows;
        let comma = self.comma;
        let scalar = |row: &adw::EntryRow, set: fn(&mut Mjcf, Option<f64>)| {
            let this = self.clone();
            row.connect_apply(move |row| {
                let text = row.text();
                this.edit_tags(row, |m| {
                    set(m, optional::<1>(&text, comma)?.map(|[v]| v));
                    Ok(())
                });
            });
        };
        scalar(&r.mass, |m, v| m.mass = v);
        scalar(&r.density, |m, v| m.density = v);
        let this = self.clone();
        r.friction.connect_apply(move |row| {
            let text = row.text();
            this.edit_tags(row, |m| {
                m.friction = optional::<3>(&text, comma)?;
                Ok(())
            });
        });
        let this = self.clone();
        r.condim.connect_selected_notify(move |row| {
            let i = row.selected() as usize;
            this.edit_tags(row, |m| {
                m.condim = i.checked_sub(1).and_then(|i| CONDIMS.get(i).copied());
                Ok(())
            });
        });
        let this = self.clone();
        r.collides.connect_active_notify(move |row| {
            let off = (!row.is_active()).then_some(0);
            this.edit_tags(row, |m| {
                m.contype = off;
                m.conaffinity = off;
                Ok(())
            });
        });
        let this = self.clone();
        r.joint.connect_selected_notify(move |row| {
            let kind = (row.selected() as usize)
                .checked_sub(1)
                .and_then(|i| JointKind::ALL.get(i).copied());
            let name = (this.tr)("joint");
            this.edit_tags(row, |m| {
                match (kind, m.joints.first_mut()) {
                    (None, Some(_)) => {
                        m.joints.remove(0);
                    }
                    (Some(kind), Some(j)) => j.kind = kind,
                    (Some(kind), None) => m.joints.push(Joint::new(&name, kind)),
                    (None, None) => {}
                }
                Ok(())
            });
        });
        let joint_field =
            |row: &adw::EntryRow, set: fn(&mut Joint, &str, bool) -> Result<(), Refused>| {
                let this = self.clone();
                row.connect_apply(move |row| {
                    let text = row.text();
                    this.edit_tags(row, |m| match m.joints.first_mut() {
                        Some(j) => set(j, &text, comma),
                        None => Ok(()),
                    });
                });
            };
        joint_field(&r.joint_name, |j, text, _| {
            j.name = text.trim().to_owned();
            Ok(())
        });
        joint_field(&r.axis, |j, text, comma| {
            let [x, y, z] = optional::<3>(text, comma)?.ok_or(Refused::Format)?;
            j.axis = DVec3::new(x, y, z);
            Ok(())
        });
        joint_field(&r.range, |j, text, comma| {
            j.range = optional::<2>(text, comma)?;
            Ok(())
        });
        let this = self.clone();
        r.gravity.connect_apply(move |row| {
            let text = row.text();
            this.edit_model(row, |m| {
                let [x, y, z] = optional::<3>(&text, comma)?.ok_or(Refused::Format)?;
                m.gravity = DVec3::new(x, y, z);
                Ok(())
            });
        });
        let this = self.clone();
        r.timestep.connect_apply(move |row| {
            let text = row.text();
            this.edit_model(row, |m| {
                let [v] = optional::<1>(&text, comma)?.ok_or(Refused::Format)?;
                m.timestep = v;
                Ok(())
            });
        });
    }

    /// Shows the selected object's tags and the simulation settings.
    pub fn update(&self) {
        let object = self.selected();
        let st = self.vp.state.borrow();
        let doc = st.doc.state();
        let selected = object.and_then(|id| doc.objects.get(&id));
        self.object.set_visible(selected.is_some());
        self.syncing.set(true);
        let r = &self.rows;
        let comma = self.comma;
        if let Some(o) = selected {
            let tags = o.mjcf.as_deref().cloned().unwrap_or_default();
            let body = matches!(o.kind, ObjectKind::Body(_));
            for row in [&r.mass, &r.density, &r.friction] {
                row.set_visible(body);
            }
            r.condim.set_visible(body);
            r.collides.set_visible(body);
            let opt = |v: Option<f64>| v.map(|v| show(v, comma)).unwrap_or_default();
            set_text(&r.mass, &opt(tags.mass));
            set_text(&r.density, &opt(tags.density));
            set_text(
                &r.friction,
                &tags
                    .friction
                    .map(|f| show_all(&f, comma))
                    .unwrap_or_default(),
            );
            let condim = tags
                .condim
                .and_then(|c| CONDIMS.iter().position(|&x| x == c))
                .map_or(0, |i| i + 1);
            r.condim.set_selected(condim as u32);
            r.collides
                .set_active(!(tags.contype == Some(0) && tags.conaffinity == Some(0)));
            let joint = tags.joints.first();
            let kind = joint
                .and_then(|j| JointKind::ALL.iter().position(|&k| k == j.kind))
                .map_or(0, |i| i + 1);
            r.joint.set_selected(kind as u32);
            for row in [&r.joint_name, &r.axis, &r.range] {
                row.set_visible(joint.is_some());
            }
            if let Some(j) = joint {
                set_text(&r.joint_name, &j.name);
                set_text(&r.axis, &show_all(&j.axis.to_array(), comma));
                set_text(
                    &r.range,
                    &j.range.map(|v| show_all(&v, comma)).unwrap_or_default(),
                );
            }
        }
        let model = doc.mjcf.clone().unwrap_or_default();
        set_text(&r.gravity, &show_all(&model.gravity.to_array(), comma));
        set_text(&r.timestep, &show(model.timestep, comma));
        self.syncing.set(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_follow_the_decimal_separator() {
        assert_eq!(
            numbers("1 0.005 0.0001", false),
            Some(vec![1.0, 0.005, 0.0001])
        );
        assert_eq!(numbers("0, 0, -9.81", false), Some(vec![0.0, 0.0, -9.81]));
        assert_eq!(numbers("0; 0; -9,81", true), Some(vec![0.0, 0.0, -9.81]));
        assert_eq!(numbers("1 x", false), None);
        assert_eq!(numbers("inf", false), None);
    }

    #[test]
    fn fields_take_the_right_count_of_numbers() {
        assert!(matches!(optional::<1>("  ", false), Ok(None)));
        assert!(matches!(
            optional::<2>("-45 90", false),
            Ok(Some([-45.0, 90.0]))
        ));
        assert!(matches!(optional::<3>("1 2", false), Err(Refused::Format)));
        assert_eq!(show_all(&[0.0, -9.81], true), "0; -9,81");
        assert_eq!(show_all(&[1.0, 0.5], false), "1 0.5");
    }
}
