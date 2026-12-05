// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The 3D viewport: renders the object with Vulkan (CPU-copy path), orbits with the quaternion
//! trackball, pans, zooms and animates standard views with slerp (ROADMAP §3.14–3.15).

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use adw::prelude::*;
use glam::{DQuat, DVec3};
use gtk::{gdk, glib};
use sketch_core::camera::{DragStart, slerp};
use sketch_core::{Camera, Frame, OrbitMode, Pov, Slab, SlabMode, StandardView, TriMesh, Unit};
use sketch_render::{OffscreenRenderer, RgbaImage, Scene, SectionMode};

/// Duration of animated view changes (instant with reduced motion).
const TRANSITION: Duration = Duration::from_millis(250);

/// An active pointer drag.
#[derive(Clone, Copy)]
struct DragState {
    start: DragStart,
    x0: f64,
    y0: f64,
    pan: bool,
    last: (f64, f64),
}

/// Everything the viewport draws and how it is looked at.
pub struct ViewState {
    pub mesh: TriMesh,
    pub camera: Camera,
    pub mode: SectionMode,
    pub slab_height: f64,
    pub slab_depth: f64,
    /// Active sketch plane vector (zero = floor plan).
    pub plane_pov: Pov,
    /// Display and input unit.
    pub unit: Unit,
    renderer: Option<OffscreenRenderer>,
    pointer: (f64, f64),
    frame: Option<RgbaImage>,
    drag: Option<DragState>,
    size: (i32, i32),
    pub device: String,
    pub last_frame_ms: f64,
}

impl ViewState {
    fn slab(&self) -> Option<Slab> {
        Slab::new(
            DVec3::new(0.0, 0.0, self.slab_height),
            Pov::FLOOR_PLAN,
            self.slab_depth,
            SlabMode::Centred,
        )
        .ok()
    }

    /// Frames the whole object.
    pub fn zoom_extents(&mut self) {
        let (c, r) = self.mesh.bounding_sphere();
        self.camera.zoom_extents(c, r);
    }

    /// Replaces the object and frames it.
    pub fn set_mesh(&mut self, mesh: TriMesh) {
        let (lo, hi) = mesh.bounds();
        self.slab_height = (lo.z + hi.z) / 2.0;
        self.mesh = mesh;
        self.zoom_extents();
    }

    fn render(&mut self) {
        let (w, h) = (self.size.0.max(1) as u32, self.size.1.max(1) as u32);
        let slab = self.slab();
        let plane = Frame::new(glam::DVec3::ZERO, self.plane_pov).ok();
        let grid_spacing = self.unit.grid_spacing_mm();
        let Some(renderer) = self.renderer.as_mut() else {
            return;
        };
        let started = Instant::now();
        let scene = Scene {
            mesh: &self.mesh,
            camera: &self.camera,
            slab,
            mode: self.mode,
            grid: true,
            grid_spacing,
            plane,
        };
        match renderer.render(&scene, w, h) {
            Ok(img) => self.frame = Some(img),
            Err(e) => eprintln!("render failed: {e}"),
        }
        self.last_frame_ms = started.elapsed().as_secs_f64() * 1000.0;
    }
}

/// Callback run after each redraw.
type Callback = Box<dyn Fn()>;

/// The viewport widget and its shared state.
#[derive(Clone)]
pub struct Viewport {
    pub area: gtk::DrawingArea,
    pub state: Rc<RefCell<ViewState>>,
    on_change: Rc<RefCell<Vec<Callback>>>,
}

impl Viewport {
    /// Creates the viewport with the sample vase.
    pub fn new() -> Self {
        let renderer = OffscreenRenderer::new()
            .map_err(|e| eprintln!("Vulkan unavailable: {e}"))
            .ok();
        let device = renderer
            .as_ref()
            .map(|r| r.device_name.clone())
            .unwrap_or_default();
        let mut state = ViewState {
            mesh: TriMesh::default(),
            camera: Camera::default(),
            mode: SectionMode::Off,
            slab_height: 0.0,
            slab_depth: 16.0,
            plane_pov: Pov::FLOOR_PLAN,
            unit: Unit::Millimetre,
            renderer,
            pointer: (0.0, 0.0),
            frame: None,
            drag: None,
            size: (1, 1),
            device,
            last_frame_ms: 0.0,
        };
        state.set_mesh(TriMesh::sample_vase());
        let area = gtk::DrawingArea::builder()
            .hexpand(true)
            .vexpand(true)
            .focusable(true)
            .build();
        area.update_property(&[gtk::accessible::Property::Label("3D view")]);
        let vp = Self {
            area,
            state: Rc::new(RefCell::new(state)),
            on_change: Rc::default(),
        };
        vp.connect();
        vp
    }

    /// Registers a callback run after every redraw (status texts).
    pub fn connect_changed(&self, f: impl Fn() + 'static) {
        self.on_change.borrow_mut().push(Box::new(f));
    }

    /// Re-renders and repaints.
    pub fn refresh(&self) {
        self.state.borrow_mut().render();
        self.area.queue_draw();
        for f in self.on_change.borrow().iter() {
            f();
        }
    }

    /// Animates (or jumps, with reduced motion) to a standard view.
    pub fn go_to(&self, view: StandardView) {
        let target = view.orientation();
        let animate = gtk::Settings::default().is_some_and(|s| s.is_gtk_enable_animations());
        if !animate {
            self.state.borrow_mut().camera.orientation = target;
            self.refresh();
            return;
        }
        let from: DQuat = self.state.borrow().camera.orientation;
        let start = Instant::now();
        let this = self.clone();
        self.area.add_tick_callback(move |_, _| {
            let t = (start.elapsed().as_secs_f64() / TRANSITION.as_secs_f64()).min(1.0);
            let eased = t * t * (3.0 - 2.0 * t);
            this.state.borrow_mut().camera.orientation = slerp(from, target, eased);
            this.refresh();
            if t < 1.0 {
                glib::ControlFlow::Continue
            } else {
                glib::ControlFlow::Break
            }
        });
    }

    fn connect(&self) {
        let state = self.state.clone();
        self.area.set_draw_func(move |_, cr, w, h| {
            let st = state.borrow();
            let Some(img) = st.frame.as_ref() else {
                cr.set_source_rgb(0.965, 0.961, 0.957);
                let _ = cr.paint();
                return;
            };
            if let Some(surface) = to_cairo(img) {
                let _ = cr.set_source_surface(
                    &surface,
                    f64::from((w - img.width as i32) / 2),
                    f64::from((h - img.height as i32) / 2),
                );
                let _ = cr.paint();
            }
        });

        let this = self.clone();
        self.area.connect_resize(move |_, w, h| {
            this.state.borrow_mut().size = (w, h);
            this.refresh();
        });

        let drag = gtk::GestureDrag::builder().button(0).build();
        let this = self.clone();
        drag.connect_drag_begin(move |g, x, y| {
            this.area.grab_focus();
            let pan = g
                .current_event_state()
                .contains(gdk::ModifierType::SHIFT_MASK)
                || g.current_button() == 3;
            let mut st = this.state.borrow_mut();
            let (w, h) = (f64::from(st.size.0), f64::from(st.size.1));
            let start = st.camera.begin_drag(x, y, w, h);
            st.drag = Some(DragState {
                start,
                x0: x,
                y0: y,
                pan,
                last: (0.0, 0.0),
            });
        });
        let this = self.clone();
        drag.connect_drag_update(move |_, dx, dy| {
            {
                let mut st = this.state.borrow_mut();
                let (w, h) = (f64::from(st.size.0), f64::from(st.size.1));
                let Some(mut d) = st.drag else { return };
                if d.pan {
                    st.camera.pan(dx - d.last.0, dy - d.last.1, h);
                    d.last = (dx, dy);
                    st.drag = Some(d);
                } else {
                    st.camera.update_drag(&d.start, d.x0 + dx, d.y0 + dy, w, h);
                }
            }
            this.refresh();
        });
        let this = self.clone();
        drag.connect_drag_end(move |_, _, _| {
            this.state.borrow_mut().drag = None;
        });
        self.area.add_controller(drag);

        let motion = gtk::EventControllerMotion::new();
        let this = self.clone();
        motion.connect_motion(move |_, x, y| this.state.borrow_mut().pointer = (x, y));
        self.area.add_controller(motion);

        // Wheel: zoom towards the point under the cursor ([MATH-14.5]).
        let scroll = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
        let this = self.clone();
        scroll.connect_scroll(move |_, _, dy| {
            let (px, py) = this.state.borrow().pointer;
            this.zoom_at(1.15f64.powf(-dy), Some((px, py)));
            glib::Propagation::Stop
        });
        self.area.add_controller(scroll);

        let keys = gtk::EventControllerKey::new();
        let this = self.clone();
        keys.connect_key_pressed(move |_, key, _, _| {
            let step = |horizontal: bool, deg: f64| {
                this.state.borrow_mut().camera.orbit_step(horizontal, deg);
                this.refresh();
                glib::Propagation::Stop
            };
            match key {
                gdk::Key::Left => step(true, -15.0),
                gdk::Key::Right => step(true, 15.0),
                gdk::Key::Up => step(false, -15.0),
                gdk::Key::Down => step(false, 15.0),
                gdk::Key::plus | gdk::Key::KP_Add | gdk::Key::equal => {
                    this.zoom_at(1.25, None);
                    glib::Propagation::Stop
                }
                gdk::Key::minus | gdk::Key::KP_Subtract => {
                    this.zoom_at(0.8, None);
                    glib::Propagation::Stop
                }
                gdk::Key::Home => {
                    this.state.borrow_mut().zoom_extents();
                    this.refresh();
                    glib::Propagation::Stop
                }
                gdk::Key::_1 | gdk::Key::KP_1 => {
                    this.go_to(StandardView::Front);
                    glib::Propagation::Stop
                }
                gdk::Key::_3 | gdk::Key::KP_3 => {
                    this.go_to(StandardView::Right);
                    glib::Propagation::Stop
                }
                gdk::Key::_7 | gdk::Key::KP_7 => {
                    this.go_to(StandardView::Top);
                    glib::Propagation::Stop
                }
                gdk::Key::_0 | gdk::Key::KP_0 => {
                    this.go_to(StandardView::Iso);
                    glib::Propagation::Stop
                }
                _ => glib::Propagation::Proceed,
            }
        });
        self.area.add_controller(keys);
    }

    /// Zooms by `factor` towards `at` (pixels) or the view centre.
    pub fn zoom_at(&self, factor: f64, at: Option<(f64, f64)>) {
        {
            let mut st = self.state.borrow_mut();
            let (w, h) = (f64::from(st.size.0), f64::from(st.size.1));
            let (px, py) = at.unwrap_or((w / 2.0, h / 2.0));
            st.camera.zoom_at(factor, px, py, w, h);
        }
        self.refresh();
    }

    /// Switches between trackball and turntable orbiting.
    pub fn set_orbit_mode(&self, mode: OrbitMode) {
        let mut st = self.state.borrow_mut();
        st.camera.mode = mode;
        if mode == OrbitMode::Turntable {
            st.camera.level_horizon();
        }
    }
}

/// RGBA8 → Cairo ARGB32 (premultiplied, native-endian BGRA).
fn to_cairo(img: &RgbaImage) -> Option<gtk::cairo::ImageSurface> {
    let stride = gtk::cairo::Format::ARgb32
        .stride_for_width(img.width)
        .ok()?;
    let mut data = vec![0u8; stride as usize * img.height as usize];
    for y in 0..img.height as usize {
        for x in 0..img.width as usize {
            let s = (y * img.width as usize + x) * 4;
            let d = y * stride as usize + x * 4;
            let a = u32::from(img.pixels[s + 3]);
            let pm = |c: u8| ((u32::from(c) * a + 127) / 255) as u8;
            data[d] = pm(img.pixels[s + 2]);
            data[d + 1] = pm(img.pixels[s + 1]);
            data[d + 2] = pm(img.pixels[s]);
            data[d + 3] = a as u8;
        }
    }
    gtk::cairo::ImageSurface::create_for_data(
        data,
        gtk::cairo::Format::ARgb32,
        img.width as i32,
        img.height as i32,
        stride,
    )
    .ok()
}
