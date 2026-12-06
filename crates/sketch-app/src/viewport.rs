// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The 3D viewport: renders the object with Vulkan and shows it as a dma-buf texture (CPU copy
//! as the fallback), orbits with the quaternion trackball about the point under the cursor,
//! pans, zooms, animates views with slerp, pre-highlights what a click would pick and selects
//! it (ROADMAP §3.14–3.15, §5.3).

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use adw::prelude::*;
use glam::{DQuat, DVec3};
use gtk::{gdk, glib};
use sketch_core::camera::{DragStart, slerp, view_transition_ms};
use sketch_core::{Camera, CubeView, Frame, OrbitMode, Pov, Slab, SlabMode, TriMesh, Unit};
use sketch_render::{
    Element, FrameOutput, OffscreenRenderer, Scene, SectionMode, Theme, Transfer, grid_extent,
};

/// Pointer movement (pixels) before a press becomes a drag rather than a click.
const DRAG_THRESHOLD: f64 = 3.0;
/// Pick radius for hover and clicks (pixels).
const PICK_RADIUS: u32 = 6;

/// An active pointer drag.
#[derive(Clone, Copy)]
struct DragState {
    start: DragStart,
    x0: f64,
    y0: f64,
    pan: bool,
    moving: bool,
    last: (f64, f64),
    modifiers: gdk::ModifierType,
}

/// Everything the viewport draws and how it is looked at.
pub struct ViewState {
    pub mesh: TriMesh,
    /// Name of the open sample ("" when empty).
    pub sample: String,
    pub revision: u64,
    pub camera: Camera,
    pub mode: SectionMode,
    pub slab_height: f64,
    pub slab_depth: f64,
    /// Active sketch plane vector (zero = floor plan).
    pub plane_pov: Pov,
    /// Display and input unit.
    pub unit: Unit,
    pub theme: Theme,
    pub horizon: bool,
    pub silhouettes: bool,
    pub grid: bool,
    pub orbit_about_cursor: bool,
    pub selected: Vec<Element>,
    pub hovered: Option<Element>,
    renderer: Option<OffscreenRenderer>,
    pointer: (f64, f64),
    drag: Option<DragState>,
    /// Logical size of the widget.
    size: (i32, i32),
    scale: f64,
    pub device: String,
    pub renderer_error: Option<String>,
    pub last_frame_ms: f64,
    pub transfer: Option<Transfer>,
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

    /// Frames the whole object (or the grid of an empty document).
    pub fn zoom_extents(&mut self) {
        let (c, r) = self.bounds();
        self.camera.zoom_extents(c, r);
    }

    /// Bounding sphere of the object, or of a default work area when empty.
    pub fn bounds(&self) -> (DVec3, f64) {
        if self.mesh.positions.is_empty() {
            (DVec3::ZERO, 50.0)
        } else {
            self.mesh.bounding_sphere()
        }
    }

    /// Replaces the object and frames it.
    pub fn set_mesh(&mut self, mesh: TriMesh, name: &str) {
        if !mesh.positions.is_empty() {
            let (lo, hi) = mesh.bounds();
            self.slab_height = (lo.z + hi.z) / 2.0;
        }
        self.mesh = mesh;
        self.sample = name.to_owned();
        self.revision += 1;
        self.selected.clear();
        self.hovered = None;
        self.zoom_extents();
    }

    /// Diagnostics of the renderer, if Vulkan is available.
    pub fn diagnostics(&self) -> Option<sketch_render::Diagnostics> {
        self.renderer.as_ref().map(|r| r.diagnostics().clone())
    }

    /// Physical (device) pixel size.
    fn physical(&self) -> (u32, u32) {
        (
            (f64::from(self.size.0.max(1)) * self.scale).round() as u32,
            (f64::from(self.size.1.max(1)) * self.scale).round() as u32,
        )
    }

    fn scene(&self) -> Scene<'_> {
        let mut scene = Scene::new(&self.mesh, &self.camera);
        scene.slab = self.slab();
        scene.mode = self.mode;
        scene.grid = self.grid;
        scene.grid_spacing = self.unit.grid_spacing_mm();
        scene.plane = Frame::new(DVec3::ZERO, self.plane_pov).ok();
        scene.selected = &self.selected;
        scene.hovered = self.hovered;
        scene.theme = self.theme;
        scene.horizon = self.horizon;
        scene.silhouettes = self.silhouettes;
        scene.revision = self.revision;
        scene
    }

    /// Picks at a logical pointer position.
    fn pick(&mut self, x: f64, y: f64) -> Option<sketch_render::Pick> {
        let (w, h) = self.physical();
        let scale = self.scale;
        let mut renderer = self.renderer.take()?;
        let result = renderer.pick(
            &self.scene(),
            w,
            h,
            x * scale,
            y * scale,
            (f64::from(PICK_RADIUS) * scale).round() as u32,
        );
        self.renderer = Some(renderer);
        result.map_err(|e| eprintln!("picking failed: {e}")).ok()?
    }
}

/// Callback run after each redraw.
type Callback = Box<dyn Fn()>;

/// The viewport widget and its shared state.
#[derive(Clone)]
pub struct Viewport {
    /// Root widget (picture with the overlays on top).
    pub widget: gtk::Overlay,
    picture: gtk::Picture,
    overlay: gtk::DrawingArea,
    pub state: Rc<RefCell<ViewState>>,
    on_change: Rc<RefCell<Vec<Callback>>>,
    hover_pending: Rc<Cell<bool>>,
    animation: Rc<Cell<Option<gtk::TickCallbackId>>>,
}

impl Viewport {
    /// Creates an empty viewport.
    pub fn new() -> Self {
        let renderer = OffscreenRenderer::new();
        let (renderer, renderer_error) = match renderer {
            Ok(r) => (Some(r), None),
            Err(e) => {
                eprintln!("Vulkan unavailable: {e}");
                (None, Some(e.to_string()))
            }
        };
        let device = renderer
            .as_ref()
            .map(|r| r.device_name.clone())
            .unwrap_or_default();
        let mut state = ViewState {
            mesh: TriMesh::default(),
            sample: String::new(),
            revision: 0,
            camera: Camera::default(),
            mode: SectionMode::Off,
            slab_height: 0.0,
            slab_depth: 16.0,
            plane_pov: Pov::FLOOR_PLAN,
            unit: Unit::Millimetre,
            theme: Theme::Light,
            horizon: true,
            silhouettes: true,
            grid: true,
            orbit_about_cursor: true,
            selected: Vec::new(),
            hovered: None,
            renderer,
            pointer: (0.0, 0.0),
            drag: None,
            size: (1, 1),
            scale: 1.0,
            device,
            renderer_error,
            last_frame_ms: 0.0,
            transfer: None,
        };
        state.set_mesh(TriMesh::default(), "");
        let picture = gtk::Picture::builder()
            .hexpand(true)
            .vexpand(true)
            .can_shrink(true)
            .content_fit(gtk::ContentFit::Fill)
            .build();
        let overlay = gtk::DrawingArea::builder()
            .hexpand(true)
            .vexpand(true)
            .can_target(false)
            .build();
        let widget = gtk::Overlay::builder()
            .child(&picture)
            .focusable(true)
            .hexpand(true)
            .vexpand(true)
            .build();
        widget.add_overlay(&overlay);
        widget.add_css_class("viewport");
        let vp = Self {
            widget,
            picture,
            overlay,
            state: Rc::new(RefCell::new(state)),
            on_change: Rc::default(),
            hover_pending: Rc::default(),
            animation: Rc::default(),
        };
        vp.connect();
        vp
    }

    /// Registers a callback run after every redraw (status texts, inspector, cube).
    pub fn connect_changed(&self, f: impl Fn() + 'static) {
        self.on_change.borrow_mut().push(Box::new(f));
    }

    /// Re-renders and repaints.
    pub fn refresh(&self) {
        self.render();
        self.overlay.queue_draw();
        for f in self.on_change.borrow().iter() {
            f();
        }
    }

    fn render(&self) {
        let mut st = self.state.borrow_mut();
        let (w, h) = st.physical();
        let Some(mut renderer) = st.renderer.take() else {
            return;
        };
        let started = Instant::now();
        let result = renderer.render_frame(&st.scene(), w, h);
        let texture = match result {
            Ok(FrameOutput::Dmabuf(frame)) => {
                match dmabuf_texture(&self.picture, &frame) {
                    Ok(t) => Some(t),
                    Err(e) => {
                        // The toolkit cannot import it: use the CPU copy from now on.
                        eprintln!("dma-buf import failed, using the CPU copy: {e}");
                        frame.release()();
                        renderer.set_dmabuf(false);
                        renderer
                            .render_frame(&st.scene(), w, h)
                            .ok()
                            .and_then(|f| match f {
                                FrameOutput::Pixels(img) => Some(memory_texture(&img)),
                                FrameOutput::Dmabuf(_) => None,
                            })
                    }
                }
            }
            Ok(FrameOutput::Pixels(img)) => Some(memory_texture(&img)),
            Err(e) => {
                eprintln!("render failed: {e}");
                None
            }
        };
        st.transfer = Some(renderer.transfer());
        st.renderer = Some(renderer);
        st.last_frame_ms = started.elapsed().as_secs_f64() * 1000.0;
        drop(st);
        if let Some(t) = texture {
            self.picture.set_paintable(Some(&t));
        }
    }

    /// Animates (or jumps, with reduced motion) to a view of the navigation cube.
    pub fn go_to(&self, view: impl Into<CubeView>) {
        let view: CubeView = view.into();
        let target = view.orientation();
        if let Some(id) = self.animation.take() {
            id.remove();
        }
        let animate = gtk::Settings::default().is_some_and(|s| s.is_gtk_enable_animations());
        let transition = Duration::from_millis(view_transition_ms(!animate).into());
        if transition.is_zero() {
            self.state.borrow_mut().camera.orientation = target;
            self.refresh();
            return;
        }
        let from: DQuat = self.state.borrow().camera.orientation;
        let start = Instant::now();
        let this = self.clone();
        let id = self.widget.add_tick_callback(move |_, _| {
            let t = (start.elapsed().as_secs_f64() / transition.as_secs_f64()).min(1.0);
            let eased = t * t * (3.0 - 2.0 * t);
            this.state.borrow_mut().camera.orientation = slerp(from, target, eased);
            this.refresh();
            if t < 1.0 {
                glib::ControlFlow::Continue
            } else {
                this.animation.set(None);
                glib::ControlFlow::Break
            }
        });
        self.animation.set(Some(id));
    }

    /// Clears the selection.
    pub fn clear_selection(&self) {
        self.state.borrow_mut().selected.clear();
        self.refresh();
    }

    fn schedule_hover(&self) {
        if self.hover_pending.replace(true) {
            return;
        }
        let this = self.clone();
        glib::idle_add_local_once(move || {
            this.hover_pending.set(false);
            let changed = {
                let mut st = this.state.borrow_mut();
                if st.drag.is_some_and(|d| d.moving) {
                    return;
                }
                let (x, y) = st.pointer;
                let hovered = st.pick(x, y).map(|p| p.element);
                let changed = hovered != st.hovered;
                st.hovered = hovered;
                changed
            };
            if changed {
                this.refresh();
            }
        });
    }

    fn click(&self, x: f64, y: f64, modifiers: gdk::ModifierType) {
        {
            let mut st = self.state.borrow_mut();
            let picked = st.pick(x, y).map(|p| p.element);
            let ctrl = modifiers.contains(gdk::ModifierType::CONTROL_MASK);
            let shift = modifiers.contains(gdk::ModifierType::SHIFT_MASK);
            match picked {
                None if !ctrl && !shift => st.selected.clear(),
                None => {}
                Some(e) if ctrl && shift => st.selected.retain(|s| *s != e),
                Some(e) if ctrl => {
                    if let Some(i) = st.selected.iter().position(|s| *s == e) {
                        st.selected.remove(i);
                    } else {
                        st.selected.push(e);
                    }
                }
                Some(e) if shift => {
                    if !st.selected.contains(&e) {
                        st.selected.push(e);
                    }
                }
                Some(e) => st.selected = vec![e],
            }
        }
        self.refresh();
    }

    fn connect(&self) {
        self.widget
            .update_property(&[gtk::accessible::Property::Label("3D view")]);
        let state = self.state.clone();
        self.overlay.set_draw_func(move |_, cr, w, h| {
            draw_axis_letters(&state.borrow(), cr, f64::from(w), f64::from(h));
        });

        let this = self.clone();
        self.picture
            .connect_notify_local(Some("scale-factor"), move |_, _| {
                this.state.borrow_mut().scale = f64::from(this.widget.scale_factor());
                this.refresh();
            });
        let this = self.clone();
        self.overlay.connect_resize(move |area, w, h| {
            {
                let mut st = this.state.borrow_mut();
                st.size = (w, h);
                st.scale = area
                    .native()
                    .and_then(|n| n.surface())
                    .map(|s| s.scale())
                    .unwrap_or_else(|| f64::from(area.scale_factor()));
            }
            this.refresh();
        });

        let drag = gtk::GestureDrag::builder().button(0).build();
        let this = self.clone();
        drag.connect_drag_begin(move |g, x, y| {
            this.widget.grab_focus();
            let modifiers = g.current_event_state();
            let pan = modifiers.contains(gdk::ModifierType::SHIFT_MASK) && g.current_button() != 1
                || g.current_button() == 3
                || g.current_button() == 2 && modifiers.contains(gdk::ModifierType::SHIFT_MASK);
            let mut st = this.state.borrow_mut();
            let (w, h) = (f64::from(st.size.0), f64::from(st.size.1));
            let start = st.camera.begin_drag(x, y, w, h);
            st.drag = Some(DragState {
                start,
                x0: x,
                y0: y,
                pan,
                moving: false,
                last: (0.0, 0.0),
                modifiers,
            });
        });
        let this = self.clone();
        drag.connect_drag_update(move |g, dx, dy| {
            {
                let mut st = this.state.borrow_mut();
                let (w, h) = (f64::from(st.size.0), f64::from(st.size.1));
                let Some(mut d) = st.drag else { return };
                if !d.moving {
                    if dx.hypot(dy) < DRAG_THRESHOLD {
                        return;
                    }
                    d.moving = true;
                    // Shift+left drag pans too, once it is clearly a drag and not a Shift+click.
                    if g.current_button() == 1
                        && d.modifiers.contains(gdk::ModifierType::SHIFT_MASK)
                    {
                        d.pan = true;
                    }
                    if !d.pan && st.orbit_about_cursor {
                        // Orbit about the surface point under the press position ([MATH-14.7]).
                        if let Some(hit) = st.pick(d.x0, d.y0) {
                            d.start = st.camera.begin_drag_about(d.x0, d.y0, w, h, hit.point);
                        }
                    }
                    st.hovered = None;
                }
                if d.pan {
                    st.camera.pan(dx - d.last.0, dy - d.last.1, h);
                    d.last = (dx, dy);
                } else {
                    st.camera.update_drag(&d.start, d.x0 + dx, d.y0 + dy, w, h);
                }
                st.drag = Some(d);
            }
            this.refresh();
        });
        let this = self.clone();
        drag.connect_drag_end(move |g, _, _| {
            let ended = this.state.borrow_mut().drag.take();
            if let Some(d) = ended {
                if !d.moving && g.current_button() == 1 {
                    this.click(d.x0, d.y0, d.modifiers);
                }
            }
        });
        self.widget.add_controller(drag);

        let motion = gtk::EventControllerMotion::new();
        let this = self.clone();
        motion.connect_motion(move |_, x, y| {
            this.state.borrow_mut().pointer = (x, y);
            this.schedule_hover();
        });
        let this = self.clone();
        motion.connect_leave(move |_| {
            let had = this.state.borrow_mut().hovered.take().is_some();
            if had {
                this.refresh();
            }
        });
        self.widget.add_controller(motion);

        // Wheel: zoom towards the point under the cursor ([MATH-14.5]).
        let scroll = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
        let this = self.clone();
        scroll.connect_scroll(move |_, _, dy| {
            let (px, py) = this.state.borrow().pointer;
            this.zoom_at(1.15f64.powf(-dy), Some((px, py)));
            glib::Propagation::Stop
        });
        self.widget.add_controller(scroll);

        // Two-finger touch: pinch zooms, rotate orbits about the view axis.
        let zoom = gtk::GestureZoom::new();
        let last = Rc::new(Cell::new(1.0f64));
        let l = last.clone();
        zoom.connect_begin(move |_, _| l.set(1.0));
        let this = self.clone();
        zoom.connect_scale_changed(move |_, scale| {
            let f = scale / last.get();
            last.set(scale);
            this.zoom_at(f, None);
        });
        self.widget.add_controller(zoom);

        let keys = gtk::EventControllerKey::new();
        let this = self.clone();
        keys.connect_key_pressed(move |_, key, _, modifiers| {
            if modifiers.intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK) {
                return glib::Propagation::Proceed;
            }
            let step = |horizontal: bool, deg: f64| {
                this.state.borrow_mut().camera.orbit_step(horizontal, deg);
                this.refresh();
                glib::Propagation::Stop
            };
            let view = |v: CubeView| {
                this.go_to(v);
                glib::Propagation::Stop
            };
            let cube = |x, y, z| CubeView::new(x, y, z).expect("valid");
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
                gdk::Key::Escape => {
                    this.clear_selection();
                    glib::Propagation::Stop
                }
                gdk::Key::_1 | gdk::Key::KP_1 => view(cube(0, -1, 0)),
                gdk::Key::_3 | gdk::Key::KP_3 => view(cube(1, 0, 0)),
                gdk::Key::_7 | gdk::Key::KP_7 => view(cube(0, 0, 1)),
                gdk::Key::_0 | gdk::Key::KP_0 => view(cube(1, -1, 1)),
                _ => glib::Propagation::Proceed,
            }
        });
        self.widget.add_controller(keys);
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

    /// Starts an orbit driven by another widget (the navigation cube) about the pivot, as if
    /// the drag started at the view centre.
    pub fn begin_orbit(&self) -> DragStart {
        let st = self.state.borrow();
        let (w, h) = (f64::from(st.size.0), f64::from(st.size.1));
        st.camera.begin_drag(w / 2.0, h / 2.0, w, h)
    }

    /// Continues an orbit begun with [`Self::begin_orbit`] by a pointer offset in pixels.
    pub fn update_orbit(&self, start: &DragStart, dx: f64, dy: f64) {
        {
            let mut st = self.state.borrow_mut();
            let (w, h) = (f64::from(st.size.0), f64::from(st.size.1));
            st.camera
                .update_drag(start, w / 2.0 + dx * 2.0, h / 2.0 + dy * 2.0, w, h);
        }
        self.refresh();
    }
}

fn memory_texture(img: &sketch_render::RgbaImage) -> gdk::Texture {
    let bytes = glib::Bytes::from_owned(img.pixels.clone());
    gdk::MemoryTexture::new(
        img.width as i32,
        img.height as i32,
        gdk::MemoryFormat::R8g8b8a8,
        &bytes,
        img.width as usize * 4,
    )
    .upcast()
}

fn dmabuf_texture(
    widget: &impl IsA<gtk::Widget>,
    frame: &sketch_render::DmabufFrame,
) -> Result<gdk::Texture, glib::Error> {
    let builder = gdk::DmabufTextureBuilder::new();
    builder.set_display(&widget.display());
    builder.set_width(frame.width);
    builder.set_height(frame.height);
    builder.set_fourcc(frame.fourcc);
    builder.set_modifier(frame.modifier);
    builder.set_premultiplied(true);
    builder.set_n_planes(1);
    builder.set_fd(0, frame.fd);
    builder.set_stride(0, frame.stride);
    builder.set_offset(0, 0);
    // SAFETY: the fd and the buffer stay valid until the release function runs; the renderer
    // does not reuse the buffer before that (its slot stays busy).
    #[allow(unsafe_code)] // the only unsafe call of the app, see SAFETY above
    unsafe {
        builder.build_with_release_func(frame.release())
    }
}

/// Letters at the positive ends of the axes (colour is never the only cue, ROADMAP §5.5).
fn draw_axis_letters(st: &ViewState, cr: &gtk::cairo::Context, w: f64, h: f64) {
    if !st.grid {
        return;
    }
    let (_, radius) = st.bounds();
    let extent = grid_extent(radius, st.unit.grid_spacing_mm());
    let dark = st.theme == Theme::Dark;
    cr.select_font_face(
        "Sans",
        gtk::cairo::FontSlant::Normal,
        gtk::cairo::FontWeight::Bold,
    );
    cr.set_font_size(13.0);
    for (letter, end, rgb) in [
        ("X", DVec3::new(extent, 0.0, 0.0), (0.88, 0.11, 0.14)),
        ("Y", DVec3::new(0.0, extent, 0.0), (0.15, 0.64, 0.41)),
        ("Z", DVec3::new(0.0, 0.0, extent), (0.21, 0.52, 0.89)),
    ] {
        let (_, _, back) = st.camera.axes();
        if !st.camera.orthographic && (st.camera.eye() - end).dot(back) <= 0.0 {
            continue; // behind the camera
        }
        let (x, y) = st.camera.project(end, w, h);
        if !(0.0..=w).contains(&x) || !(0.0..=h).contains(&y) {
            continue;
        }
        let (x, y) = (x + 6.0, y - 6.0);
        cr.move_to(x, y);
        cr.text_path(letter);
        if dark {
            cr.set_source_rgba(0.0, 0.0, 0.0, 0.8);
        } else {
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.9);
        }
        cr.set_line_width(3.0);
        let _ = cr.stroke_preserve();
        cr.set_source_rgb(rgb.0, rgb.1, rgb.2);
        let _ = cr.fill();
    }
}
