// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Off-screen Vulkan renderer: draws the 3D object with section display modes, silhouettes,
//! curves, planes, selection and the horizon, box-filters the supersampled image on the GPU and
//! hands it to GTK either as a dma-buf (zero copy) or as RGBA8 pixels (CPU-copy fallback).
//! A second render pass writes an ID buffer for picking (ROADMAP §3.15, §4).

use std::ffi::CStr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use ash::vk;
use glam::{DVec3, Mat4};
use sketch_core::{Slab, TriMesh};

use crate::RenderError;

mod section;
use crate::geometry::{
    Adjacency, dashed, diamond, grid_extent, horizon_line, marker, outline_of_faces, slab_outline,
};
use crate::scene::{Element, ElementKind, Pick, Scene, SectionMode};
use section::{ACCUM_FORMAT, REVEAL_FORMAT, SectionPasses};

/// Supersampling factor (rendered at `SS×` and box-filtered down on the GPU).
pub const SS: u32 = 2;
const VERT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/scene.vert.spv"));
const FRAG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/scene.frag.spv"));
const PICK_VERT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/pick.vert.spv"));
const PICK_FRAG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/pick.frag.spv"));

const COLOR_FORMAT: vk::Format = vk::Format::R8G8B8A8_UNORM;
const DEPTH_FORMAT: vk::Format = vk::Format::D32_SFLOAT;
/// Depth and stencil formats for the scene pass, in order of preference (the stencil counts
/// the surfaces in front of a section cap).
const DEPTH_STENCIL_FORMATS: [vk::Format; 2] = [
    vk::Format::D32_SFLOAT_S8_UINT,
    vk::Format::D24_UNORM_S8_UINT,
];
const ID_FORMAT: vk::Format = vk::Format::R32_UINT;
/// `DRM_FORMAT_ABGR8888` ('AB24'): bytes R, G, B, A in memory, like `R8G8B8A8_UNORM`.
pub const DRM_FORMAT_ABGR8888: u32 = u32::from_le_bytes(*b"AB24");
/// `DRM_FORMAT_MOD_LINEAR`.
pub const DRM_FORMAT_MOD_LINEAR: u64 = 0;
/// Row alignment of exported images (bytes), accepted by every importer we know.
const DMABUF_ROW_ALIGN: u32 = 256;
const MAX_DMABUF_SLOTS: usize = 6;

const KIND_FACE: u32 = 1 << 30;
const KIND_EDGE: u32 = 2 << 30;
const KIND_CURVE: u32 = 3 << 30;
const INDEX_MASK: u32 = (1 << 30) - 1;

/// Selection and hover colours (Adwaita blue).
const SELECTED: [f32; 4] = [0.21, 0.52, 0.89, 1.0];
/// Fill of the section slab's band around the active plane: translucent orange, apart from
/// the blue of the plane and the selection colours.
const SECTION_BAND_FILL: [f32; 4] = [0.96, 0.55, 0.10, 0.07];
/// Edges of the section slab's band.
const SECTION_BAND_EDGE: [f32; 4] = [0.93, 0.45, 0.05, 0.9];
/// The gizmo handle under the pointer: amber, apart from the red, green and blue axes.
const GIZMO_HOVER: [f32; 4] = [1.0, 0.76, 0.03, 1.0];
const HOVERED: [f32; 4] = [0.38, 0.63, 0.96, 0.85];

/// An RGBA8 image, rows top to bottom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbaImage {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// `width × height × 4` bytes.
    pub pixels: Vec<u8>,
}

impl RgbaImage {
    /// Writes the image as a PNG file.
    pub fn write_png(&self, path: &std::path::Path) -> Result<(), RenderError> {
        let file = std::io::BufWriter::new(
            std::fs::File::create(path).map_err(|e| RenderError::Io(e.to_string()))?,
        );
        let mut encoder = png::Encoder::new(file, self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|e| RenderError::Io(e.to_string()))?;
        writer
            .write_image_data(&self.pixels)
            .map_err(|e| RenderError::Io(e.to_string()))
    }

    /// Fraction of pixels whose colour differs from `rgb` by more than `tolerance` per channel.
    pub fn coverage_not(&self, rgb: [u8; 3], tolerance: u8) -> f64 {
        let n = self
            .pixels
            .chunks_exact(4)
            .filter(|p| (0..3).any(|c| p[c].abs_diff(rgb[c]) > tolerance))
            .count();
        n as f64 / f64::from(self.width * self.height)
    }

    /// RGBA of a pixel.
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * self.width + x) * 4) as usize;
        [
            self.pixels[i],
            self.pixels[i + 1],
            self.pixels[i + 2],
            self.pixels[i + 3],
        ]
    }
}

/// A rendered frame shared as a dma-buf (single plane, linear layout).
#[derive(Debug)]
pub struct DmabufFrame {
    /// File descriptor of the buffer; valid until [`DmabufFrame::release`] is called.
    pub fd: i32,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Bytes per row.
    pub stride: u32,
    /// DRM fourcc ([`DRM_FORMAT_ABGR8888`]).
    pub fourcc: u32,
    /// DRM modifier ([`DRM_FORMAT_MOD_LINEAR`]).
    pub modifier: u64,
    busy: Arc<AtomicBool>,
}

impl DmabufFrame {
    /// A closure that returns the buffer to the renderer once the consumer is done with it.
    pub fn release(&self) -> impl FnOnce() + Send + 'static {
        let busy = self.busy.clone();
        move || busy.store(false, Ordering::Release)
    }
}

/// A rendered frame: zero-copy dma-buf or pixels.
#[derive(Debug)]
pub enum FrameOutput {
    /// Shared with the compositor/toolkit without copying.
    Dmabuf(DmabufFrame),
    /// Copied to the CPU.
    Pixels(RgbaImage),
}

/// How frames reach the toolkit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transfer {
    /// dma-buf sharing (`VK_EXT_external_memory_dma_buf`).
    Dmabuf,
    /// Read back into memory and uploaded by the toolkit.
    CpuCopy,
}

impl Transfer {
    /// English name (message id).
    pub fn name(self) -> &'static str {
        match self {
            Transfer::Dmabuf => "dma-buf (zero copy)",
            Transfer::CpuCopy => "CPU copy",
        }
    }
}

/// Information for the diagnostics page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostics {
    /// Device name.
    pub device: String,
    /// Device type, e.g. `INTEGRATED_GPU`, `CPU`.
    pub kind: String,
    /// Vulkan API version of the device.
    pub api_version: String,
    /// Driver name and info (`VK_KHR_driver_properties`), if known.
    pub driver: String,
    /// Whether the device can export dma-bufs.
    pub dmabuf_supported: bool,
    /// Wide lines available.
    pub wide_lines: bool,
    /// Supersampling factor.
    pub supersampling: u32,
    /// Why dma-buf export was given up, if it failed.
    pub dmabuf_error: Option<String>,
}

/// Opacity of the background colour laid over what lies outside an open group or component.
const DIMMED_ALPHA: f32 = 0.6;

#[repr(C)]
#[derive(Clone, Copy)]
struct Vertex {
    pos: [f32; 3],
    normal: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct PickVertex {
    pos: [f32; 3],
    id: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Push {
    mvp: [f32; 16],
    plane: [f32; 4],
    slab: [f32; 4],
    light: [f32; 4],
    color: [f32; 4],
}

struct Image {
    image: vk::Image,
    memory: vk::DeviceMemory,
    view: vk::ImageView,
}

struct Buffer {
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    size: u64,
}

struct Target {
    width: u32,
    height: u32,
    color: Image,
    depth: Image,
    framebuffer: vk::Framebuffer,
    /// X-ray transparency: accumulated colour and revealage, and their framebuffer.
    accum: Image,
    reveal: Image,
    oit_framebuffer: vk::Framebuffer,
    /// 1× image the supersampled one is box-filtered into.
    resolved: Image,
    readback: Buffer,
}

struct PickTarget {
    width: u32,
    height: u32,
    ids: Image,
    depth: Image,
    framebuffer: vk::Framebuffer,
}

/// File descriptor of an exported buffer. dma-buf exists on Linux only; elsewhere no slot is
/// ever made (the extension is not enabled), so the type is a plain number there.
#[cfg(unix)]
type SlotFd = std::os::fd::OwnedFd;
#[cfg(not(unix))]
type SlotFd = i32;

#[cfg(unix)]
fn raw_fd(fd: &SlotFd) -> i32 {
    std::os::fd::AsRawFd::as_raw_fd(fd)
}

#[cfg(not(unix))]
fn raw_fd(fd: &SlotFd) -> i32 {
    *fd
}

/// Takes ownership of a descriptor returned by `vkGetMemoryFdKHR`.
///
/// # Safety
/// `raw` must be an open descriptor that nothing else owns.
#[cfg(unix)]
unsafe fn own_fd(raw: i32) -> SlotFd {
    // SAFETY: see above.
    unsafe { std::os::fd::FromRawFd::from_raw_fd(raw) }
}

#[cfg(not(unix))]
unsafe fn own_fd(raw: i32) -> SlotFd {
    raw
}

struct DmabufSlot {
    width: u32,
    height: u32,
    stride: u32,
    buffer: Buffer,
    fd: SlotFd,
    busy: Arc<AtomicBool>,
}

struct MeshBuffers {
    revision: u64,
    vertices: Buffer,
    triangles: Buffer,
    edges: Buffer,
    tri_count: u32,
    edge_count: u32,
    adjacency: Adjacency,
    /// Every edge has exactly two faces: the section can be capped.
    watertight: bool,
}

struct PickBuffers {
    revision: u64,
    vertices: Buffer,
    tri_vertices: u32,
    line_vertices: u32,
}

#[derive(Clone, Copy)]
struct Pipelines {
    opaque: vk::Pipeline,
    translucent: vk::Pipeline,
    lines: vk::Pipeline,
    overlay: vk::Pipeline,
    background: vk::Pipeline,
    pick_tris: vk::Pipeline,
    pick_lines: vk::Pipeline,
    /// Counts the surfaces clipped by one cap plane in the stencil (no colour, no depth).
    stencil: vk::Pipeline,
    /// Draws a section cap where the stencil count is odd, and clears the count.
    cap: vk::Pipeline,
}

/// A draw call of the scene pass.
enum Draw {
    /// `count` vertices of the dynamic buffer from `first`.
    Lines {
        pipeline: vk::Pipeline,
        first: u32,
        count: u32,
        pass: f32,
        color: [f32; 4],
    },
    /// Indexed triangles or edges of the mesh buffers.
    Mesh {
        pipeline: vk::Pipeline,
        triangles: bool,
        pass: f32,
        /// Flat colour, or for the stencil pass: side (±1) and the cap's bound.
        color: [f32; 4],
    },
    /// The section outline computed on the GPU, drawn indirectly.
    Outline { color: [f32; 4] },
    /// The see-through surfaces of the X-ray mode (weighted blended transparency).
    XRay,
    /// Triangles of the mesh by index list in the dynamic index buffer.
    Faces {
        first: u32,
        count: u32,
        color: [f32; 4],
    },
}

/// Off-screen renderer owning a Vulkan device.
pub struct OffscreenRenderer {
    _entry: ash::Entry,
    instance: ash::Instance,
    device: ash::Device,
    queue: vk::Queue,
    pool: vk::CommandPool,
    render_pass: vk::RenderPass,
    pick_pass: vk::RenderPass,
    layout: vk::PipelineLayout,
    pipelines: Pipelines,
    depth_format: vk::Format,
    section: SectionPasses,
    memory: vk::PhysicalDeviceMemoryProperties,
    target: Option<Target>,
    pick_target: Option<PickTarget>,
    mesh: Option<MeshBuffers>,
    pick_geometry: Option<PickBuffers>,
    external_fd: Option<ash::khr::external_memory_fd::Device>,
    slots: Vec<DmabufSlot>,
    dmabuf_enabled: bool,
    diagnostics: Diagnostics,
    /// Name of the Vulkan device in use.
    pub device_name: String,
}

impl OffscreenRenderer {
    /// Creates the renderer on the first device with a graphics queue.
    pub fn new() -> Result<Self, RenderError> {
        // SAFETY: every Vulkan object created here is owned by `Self` and destroyed in `Drop`.
        unsafe {
            let entry = ash::Entry::load().map_err(|e| RenderError::Loader(e.to_string()))?;
            let app = vk::ApplicationInfo::default()
                .application_name(c"SketchLinux")
                .api_version(vk::make_api_version(0, 1, 1, 0));
            let instance = entry.create_instance(
                &vk::InstanceCreateInfo::default().application_info(&app),
                None,
            )?;
            let (physical, family) = instance
                .enumerate_physical_devices()?
                .into_iter()
                .find_map(|pd| {
                    instance
                        .get_physical_device_queue_family_properties(pd)
                        .iter()
                        .position(|q| q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
                        .map(|i| (pd, i as u32))
                })
                .ok_or(RenderError::NoDevice)?;
            let props = instance.get_physical_device_properties(physical);
            let device_name = CStr::from_ptr(props.device_name.as_ptr())
                .to_string_lossy()
                .into_owned();
            let available: Vec<String> = instance
                .enumerate_device_extension_properties(physical)?
                .iter()
                .map(|e| {
                    CStr::from_ptr(e.extension_name.as_ptr())
                        .to_string_lossy()
                        .into_owned()
                })
                .collect();
            let has = |name: &CStr| available.iter().any(|a| a.as_bytes() == name.to_bytes());
            let dmabuf_supported = cfg!(target_os = "linux")
                && has(ash::khr::external_memory_fd::NAME)
                && has(ash::ext::external_memory_dma_buf::NAME);
            let mut extensions = Vec::new();
            if dmabuf_supported {
                extensions.push(ash::khr::external_memory_fd::NAME.as_ptr());
                extensions.push(ash::ext::external_memory_dma_buf::NAME.as_ptr());
            }
            let driver = if has(ash::khr::driver_properties::NAME) {
                let mut driver = vk::PhysicalDeviceDriverProperties::default();
                let mut props2 = vk::PhysicalDeviceProperties2::default().push_next(&mut driver);
                instance.get_physical_device_properties2(physical, &mut props2);
                format!(
                    "{} {}",
                    CStr::from_ptr(driver.driver_name.as_ptr()).to_string_lossy(),
                    CStr::from_ptr(driver.driver_info.as_ptr()).to_string_lossy()
                )
                .trim()
                .to_owned()
            } else {
                format!("driver version {}", props.driver_version)
            };
            let supported = instance.get_physical_device_features(physical);
            let features =
                vk::PhysicalDeviceFeatures::default().wide_lines(supported.wide_lines == vk::TRUE);
            let priorities = [1.0];
            let queue_info = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&priorities)];
            let device = instance.create_device(
                physical,
                &vk::DeviceCreateInfo::default()
                    .queue_create_infos(&queue_info)
                    .enabled_extension_names(&extensions)
                    .enabled_features(&features),
                None,
            )?;
            let queue = device.get_device_queue(family, 0);
            let pool = device.create_command_pool(
                &vk::CommandPoolCreateInfo::default()
                    .queue_family_index(family)
                    .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER),
                None,
            )?;
            let depth_format = DEPTH_STENCIL_FORMATS
                .into_iter()
                .find(|f| {
                    instance
                        .get_physical_device_format_properties(physical, *f)
                        .optimal_tiling_features
                        .contains(vk::FormatFeatureFlags::DEPTH_STENCIL_ATTACHMENT)
                })
                .ok_or(RenderError::NoDevice)?;
            let render_pass = create_render_pass(&device, COLOR_FORMAT, depth_format, false)?;
            let pick_pass = create_render_pass(&device, ID_FORMAT, DEPTH_FORMAT, true)?;
            let range = [vk::PushConstantRange::default()
                .stage_flags(vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT)
                .size(std::mem::size_of::<Push>() as u32)];
            let layout = device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default().push_constant_ranges(&range),
                None,
            )?;
            let wide = supported.wide_lines == vk::TRUE;
            let line_width = if wide { 2.5 * SS as f32 / 2.0 } else { 1.0 };
            let pipelines = create_pipelines(&device, render_pass, pick_pass, layout, line_width)?;
            let section =
                SectionPasses::new(&device, COLOR_FORMAT, depth_format, render_pass, layout)?;
            let memory = instance.get_physical_device_memory_properties(physical);
            let external_fd = dmabuf_supported
                .then(|| ash::khr::external_memory_fd::Device::new(&instance, &device));
            let v = props.api_version;
            let diagnostics = Diagnostics {
                device: device_name.clone(),
                kind: format!("{:?}", props.device_type),
                api_version: format!(
                    "{}.{}.{}",
                    vk::api_version_major(v),
                    vk::api_version_minor(v),
                    vk::api_version_patch(v)
                ),
                driver,
                dmabuf_supported,
                wide_lines: wide,
                supersampling: SS,
                dmabuf_error: None,
            };
            let dmabuf_enabled =
                dmabuf_supported && std::env::var_os("SKETCHLINUX_NO_DMABUF").is_none();
            Ok(Self {
                _entry: entry,
                instance,
                device,
                queue,
                pool,
                render_pass,
                pick_pass,
                layout,
                pipelines,
                depth_format,
                section,
                memory,
                target: None,
                pick_target: None,
                mesh: None,
                pick_geometry: None,
                external_fd,
                slots: Vec::new(),
                dmabuf_enabled,
                diagnostics,
                device_name,
            })
        }
    }

    /// The section outline of `mesh` at the two planes of `slab`, computed by the compute shader
    /// the renderer draws it with ([MATH-15.1]): segments as pairs of world points. The CPU
    /// reference is `sketch_core::section::plane_section`.
    pub fn section_outline(
        &mut self,
        mesh: &TriMesh,
        revision: u64,
        slab: &Slab,
    ) -> Result<Vec<[DVec3; 2]>, RenderError> {
        self.ensure_mesh(mesh, revision)?;
        if mesh.triangles.is_empty() {
            return Ok(Vec::new());
        }
        let n = slab.frame.n;
        let offset = n.dot(slab.frame.origin);
        let (lo, hi) = slab.range();
        let planes = [
            (n.as_vec3(), (offset + hi) as f32),
            (n.as_vec3(), (offset + lo) as f32),
        ];
        // SAFETY: one command buffer, submitted and waited for before reading back.
        unsafe {
            let cmd = self.begin()?;
            self.record_outline(cmd, &planes)?;
            self.submit_and_wait(cmd)?;
        }
        Ok(self
            .read_segments()?
            .into_iter()
            .map(|[a, b]| [a.as_dvec3(), b.as_dvec3()])
            .collect())
    }

    /// Device and driver information.
    pub fn diagnostics(&self) -> &Diagnostics {
        &self.diagnostics
    }

    /// How [`Self::render_frame`] delivers frames now.
    pub fn transfer(&self) -> Transfer {
        if self.dmabuf_enabled && self.external_fd.is_some() {
            Transfer::Dmabuf
        } else {
            Transfer::CpuCopy
        }
    }

    /// Turns dma-buf sharing off (e.g. when the toolkit cannot import it) or on again.
    pub fn set_dmabuf(&mut self, enabled: bool) {
        self.dmabuf_enabled = enabled && self.external_fd.is_some();
    }

    /// Renders a scene at `width × height` and returns the pixels.
    pub fn render(
        &mut self,
        scene: &Scene<'_>,
        width: u32,
        height: u32,
    ) -> Result<RgbaImage, RenderError> {
        match self.render_inner(scene, width, height, false)? {
            FrameOutput::Pixels(img) => Ok(img),
            FrameOutput::Dmabuf(_) => unreachable!("pixels requested"),
        }
    }

    /// Renders a frame for display: a dma-buf when possible, pixels otherwise.
    pub fn render_frame(
        &mut self,
        scene: &Scene<'_>,
        width: u32,
        height: u32,
    ) -> Result<FrameOutput, RenderError> {
        let dmabuf = self.transfer() == Transfer::Dmabuf;
        self.render_inner(scene, width, height, dmabuf)
    }

    fn ensure_mesh(&mut self, mesh: &TriMesh, revision: u64) -> Result<(), RenderError> {
        if revision != 0 && self.mesh.as_ref().is_some_and(|m| m.revision == revision) {
            return Ok(());
        }
        let normals = mesh.vertex_normals();
        let vertices: Vec<Vertex> = mesh
            .positions
            .iter()
            .zip(&normals)
            .map(|(p, n)| Vertex {
                pos: p.as_vec3().to_array(),
                normal: n.as_vec3().to_array(),
            })
            .collect();
        let tris: Vec<u32> = mesh.triangles.iter().flatten().copied().collect();
        let edges: Vec<u32> = mesh.edges.iter().flatten().copied().collect();
        // SAFETY: the previous buffers are idle (every submission waits for its fence).
        unsafe {
            if let Some(old) = self.mesh.take() {
                for b in [old.vertices, old.triangles, old.edges] {
                    self.free_buffer(b);
                }
            }
            self.mesh = Some(MeshBuffers {
                revision,
                vertices: self.upload(
                    &vertices,
                    vk::BufferUsageFlags::VERTEX_BUFFER | vk::BufferUsageFlags::STORAGE_BUFFER,
                )?,
                triangles: self.upload(
                    &tris,
                    vk::BufferUsageFlags::INDEX_BUFFER | vk::BufferUsageFlags::STORAGE_BUFFER,
                )?,
                edges: self.upload(&edges, vk::BufferUsageFlags::INDEX_BUFFER)?,
                tri_count: tris.len() as u32,
                edge_count: edges.len() as u32,
                adjacency: Adjacency::new(mesh),
                watertight: mesh.is_watertight(),
            });
        }
        Ok(())
    }

    fn render_inner(
        &mut self,
        scene: &Scene<'_>,
        width: u32,
        height: u32,
        dmabuf: bool,
    ) -> Result<FrameOutput, RenderError> {
        let (ow, oh) = (width.max(1), height.max(1));
        let (w, h) = (ow * SS, oh * SS);
        self.ensure_target(w, h)?;
        self.ensure_mesh(scene.mesh, scene.revision)?;
        let theme = scene.theme;
        let bg = theme.background();
        let mesh = scene.mesh;
        let camera = scene.camera;

        // ---------------------------------------------------------- dynamic line geometry
        let mut vertices: Vec<Vertex> = Vec::new();
        let mut draws: Vec<Draw> = Vec::new();
        let mut face_indices: Vec<u32> = Vec::new();
        let p = self.pipelines;
        let add = |verts: &mut Vec<Vertex>,
                   draws: &mut Vec<Draw>,
                   pts: &[DVec3],
                   pipeline: vk::Pipeline,
                   pass: f32,
                   color: [f32; 4]| {
            if pts.is_empty() {
                return;
            }
            let first = verts.len() as u32;
            verts.extend(pts.iter().map(|p| Vertex {
                pos: p.as_vec3().to_array(),
                normal: [0.0, 0.0, 1.0],
            }));
            draws.push(Draw::Lines {
                pipeline,
                first,
                count: pts.len() as u32,
                pass,
                color,
            });
        };

        let aspect = f64::from(w) / f64::from(h);
        let horizon = horizon_line(camera, aspect);
        if scene.horizon {
            let quad = [
                DVec3::new(-1.0, -1.0, 0.0),
                DVec3::new(3.0, -1.0, 0.0),
                DVec3::new(-1.0, 3.0, 0.0),
            ];
            add(
                &mut vertices,
                &mut draws,
                &quad,
                p.background,
                6.0,
                [0.0; 4],
            );
        }
        let (_, radius) = if mesh.positions.is_empty() {
            (DVec3::ZERO, 50.0)
        } else {
            mesh.bounding_sphere()
        };
        let spacing = if scene.grid_spacing > 0.0 {
            scene.grid_spacing
        } else {
            10.0
        };
        if scene.grid {
            let extent = grid_extent(radius, spacing);
            let mut grid = Vec::new();
            let mut v = -extent;
            while v <= extent + 1e-9 {
                if v.abs() > 1e-9 {
                    grid.extend([DVec3::new(v, -extent, 0.0), DVec3::new(v, extent, 0.0)]);
                    grid.extend([DVec3::new(-extent, v, 0.0), DVec3::new(extent, v, 0.0)]);
                }
                v += spacing;
            }
            add(&mut vertices, &mut draws, &grid, p.lines, 4.0, theme.grid());
            for (pts, colour) in [
                (
                    [DVec3::new(-extent, 0.0, 0.0), DVec3::new(extent, 0.0, 0.0)],
                    [0.88, 0.11, 0.14, 1.0],
                ),
                (
                    [DVec3::new(0.0, -extent, 0.0), DVec3::new(0.0, extent, 0.0)],
                    [0.15, 0.64, 0.41, 1.0],
                ),
                (
                    [DVec3::new(0.0, 0.0, 0.0), DVec3::new(0.0, 0.0, extent)],
                    [0.21, 0.52, 0.89, 1.0],
                ),
            ] {
                add(&mut vertices, &mut draws, &pts, p.lines, 4.0, colour);
            }
        }
        // The floor plan at height 0 lies on the floor grid; any other plane gets its own grid,
        // centred at its origin.
        let plane_frame = scene.plane.filter(|f| {
            scene.plane_grid
                && (scene.plane_size.is_some()
                    || f.n.dot(DVec3::Z) < 1.0 - 1e-12
                    || f.origin.z.abs() > 1e-9)
        });

        // Opaque surfaces and woven edges come right after the grid.
        let mesh_draws_at = draws.len();
        draws.push(Draw::Mesh {
            pipeline: p.opaque,
            triangles: true,
            pass: 0.0,
            color: [0.0; 4],
        });
        draws.push(Draw::Mesh {
            pipeline: p.lines,
            triangles: false,
            pass: 2.0,
            color: [0.0; 4],
        });
        let _ = mesh_draws_at;

        // Section caps (Cut, Slab) on watertight meshes: for each cap plane, the stencil counts
        // the surface layers left by clipping at that plane alone; where the count is odd the
        // view looks into the solid, and the cap is drawn there with the hatched section fill.
        let watertight = self.mesh.as_ref().is_some_and(|m| m.watertight);
        if let Some(slab) = scene.slab
            && watertight
            && matches!(scene.mode, SectionMode::Cut | SectionMode::Slab)
        {
            let (lo, hi) = slab.range();
            let mut caps = vec![(1.0f32, hi)];
            if scene.mode == SectionMode::Slab {
                caps.push((-1.0, lo));
            }
            let (centre, r) = mesh.bounding_sphere();
            let n = slab.frame.n;
            let base = n.dot(slab.frame.origin);
            for (side, bound) in caps {
                draws.push(Draw::Mesh {
                    pipeline: p.stencil,
                    triangles: true,
                    pass: 7.0,
                    color: [side, bound as f32, 0.0, 0.0],
                });
                let o = base + bound;
                let c = centre - n * (n.dot(centre) - o);
                let e = r * 1.05 + 1.0;
                let corner = |a: f64, b: f64| c + slab.frame.u * (a * e) + slab.frame.w * (b * e);
                let quad = [
                    corner(-1.0, -1.0),
                    corner(1.0, -1.0),
                    corner(1.0, 1.0),
                    corner(-1.0, -1.0),
                    corner(1.0, 1.0),
                    corner(-1.0, 1.0),
                ];
                add(
                    &mut vertices,
                    &mut draws,
                    &quad,
                    p.cap,
                    8.0,
                    theme.section_fill(),
                );
            }
        }

        if scene.silhouettes && !mesh.triangles.is_empty() {
            let adjacency = &self.mesh.as_ref().expect("uploaded").adjacency;
            let sil = adjacency.silhouettes(mesh, camera);
            add(
                &mut vertices,
                &mut draws,
                &sil,
                p.lines,
                5.0,
                theme.silhouette(),
            );
        }
        for (i, curve) in scene.curves.iter().enumerate() {
            let seg: Vec<DVec3> = curve.windows(2).flat_map(|w| [w[0], w[1]]).collect();
            let selected = scene.selected.contains(&Element {
                kind: ElementKind::Curve,
                index: i as u32,
            });
            let colour = if selected { SELECTED } else { theme.curve() };
            add(&mut vertices, &mut draws, &seg, p.lines, 5.0, colour);
        }
        if let Some(frame) = plane_frame {
            // Active sketch plane: translucent fill, its own grid in the plane frame and a border,
            // at the size the user gave it or sized to the model.
            let auto = ((radius * 1.2 / spacing).ceil() * spacing).max(5.0 * spacing);
            let (half_u, half_w) = scene
                .plane_size
                .map_or((auto, auto), |s| (s.x / 2.0, s.y / 2.0));
            let corner = |a: f64, b: f64| frame.to_world(DVec3::new(a * half_u, b * half_w, 0.0));
            let fill = [
                corner(-1.0, -1.0),
                corner(1.0, -1.0),
                corner(1.0, 1.0),
                corner(-1.0, -1.0),
                corner(1.0, 1.0),
                corner(-1.0, 1.0),
            ];
            add(
                &mut vertices,
                &mut draws,
                &fill,
                p.translucent,
                5.0,
                [0.21, 0.52, 0.89, 0.07],
            );
            // Grid lines through the origin and every `step` from it, at most 200 to a side.
            let step = spacing.max(half_u.max(half_w) / 100.0);
            let mut lines = Vec::new();
            for (half, across, along) in [(half_u, half_w, true), (half_w, half_u, false)] {
                let k = (half / step + 1e-9).floor() as i64;
                for i in -k..=k {
                    let v = i as f64 * step;
                    let (a, b) = if along {
                        (DVec3::new(v, -across, 0.0), DVec3::new(v, across, 0.0))
                    } else {
                        (DVec3::new(-across, v, 0.0), DVec3::new(across, v, 0.0))
                    };
                    lines.extend([frame.to_world(a), frame.to_world(b)]);
                }
            }
            add(
                &mut vertices,
                &mut draws,
                &lines,
                p.lines,
                4.0,
                [0.21, 0.52, 0.89, 0.35],
            );
            let c = [
                corner(-1.0, -1.0),
                corner(1.0, -1.0),
                corner(1.0, 1.0),
                corner(-1.0, 1.0),
                corner(-1.0, -1.0),
            ];
            let border: Vec<DVec3> = c.windows(2).flat_map(|w| [w[0], w[1]]).collect();
            add(
                &mut vertices,
                &mut draws,
                &border,
                p.lines,
                4.0,
                [0.11, 0.44, 0.85, 0.9],
            );
        }

        // The section slab around the active plane (ROADMAP §3.15): a translucent orange band
        // as large as the plane, bounded by its two faces. A section plane's cut has no depth
        // and no band.
        if let Some(slab) = scene.slab
            && scene.mode != SectionMode::Off
            && slab.depth > 0.0
        {
            let auto = ((radius * 1.2 / spacing).ceil() * spacing).max(5.0 * spacing);
            let (half_u, half_w) = scene
                .plane_size
                .map_or((auto, auto), |s| (s.x / 2.0, s.y / 2.0));
            let (lo, hi) = slab.range();
            let f = slab.frame;
            let at = |a: f64, b: f64, d: f64| f.to_world(DVec3::new(a * half_u, b * half_w, d));
            let mut fill = Vec::new();
            for d in [lo, hi] {
                fill.extend([
                    at(-1.0, -1.0, d),
                    at(1.0, -1.0, d),
                    at(1.0, 1.0, d),
                    at(-1.0, -1.0, d),
                    at(1.0, 1.0, d),
                    at(-1.0, 1.0, d),
                ]);
            }
            add(
                &mut vertices,
                &mut draws,
                &fill,
                p.translucent,
                5.0,
                SECTION_BAND_FILL,
            );
            let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
            let mut edges = Vec::new();
            for (i, &(a, b)) in corners.iter().enumerate() {
                let (c, d) = corners[(i + 1) % 4];
                edges.extend([at(a, b, lo), at(c, d, lo), at(a, b, hi), at(c, d, hi)]);
                edges.extend([at(a, b, lo), at(a, b, hi)]);
            }
            add(
                &mut vertices,
                &mut draws,
                &edges,
                p.lines,
                4.0,
                SECTION_BAND_EDGE,
            );
        }

        if scene.gizmo
            && let Some(frame) = scene.gizmo_frame.or(scene.plane)
        {
            use sketch_core::construction::{
                GizmoHandle, gizmo_shapes, gizmo_size, transform_gizmo_shapes,
            };
            let size = gizmo_size(camera.distance);
            let shapes = if scene.gizmo_turn {
                transform_gizmo_shapes(&frame, size)
            } else {
                gizmo_shapes(&frame, size)
            };
            for (handle, line) in shapes {
                let hovered = scene.gizmo_hover == Some(handle);
                let colour = if hovered {
                    GIZMO_HOVER
                } else {
                    match handle {
                        GizmoHandle::U | GizmoHandle::TiltU => [0.88, 0.11, 0.14, 1.0],
                        GizmoHandle::W | GizmoHandle::TiltW => [0.15, 0.64, 0.41, 1.0],
                        GizmoHandle::N | GizmoHandle::TurnN => [0.21, 0.52, 0.89, 1.0],
                    }
                };
                let seg: Vec<DVec3> = line.windows(2).flat_map(|w| [w[0], w[1]]).collect();
                // The slab's gizmo usually sits inside the model: draw it on top.
                let pipeline = if scene.gizmo_frame.is_some() {
                    p.overlay
                } else {
                    p.lines
                };
                add(&mut vertices, &mut draws, &seg, pipeline, 4.0, colour);
            }
        }

        // X-ray: translucent outside
        if scene.mode == SectionMode::XRay {
            draws.push(Draw::XRay);
        }

        // Outside an open group or component (ROADMAP §7 M3.12): faded towards the background,
        // so that what is being edited stands out.
        let dimmed: Vec<u32> = scene
            .dimmed
            .iter()
            .copied()
            .filter(|i| (*i as usize) < mesh.triangles.len())
            .collect();
        if !dimmed.is_empty() {
            let first = face_indices.len() as u32;
            for f in &dimmed {
                face_indices.extend(mesh.triangles[*f as usize]);
            }
            let [r, g, b] = scene.theme.background();
            draws.push(Draw::Faces {
                first,
                count: (dimmed.len() * 3) as u32,
                color: [r, g, b, DIMMED_ALPHA],
            });
        }

        // Selection and hover: tint, outline (depth-tested and faintly see-through), markers.
        let marks: Vec<(Element, [f32; 4], f32)> = scene
            .hovered
            .filter(|h| !scene.selected.contains(h))
            .map(|h| (h, HOVERED, 0.18))
            .into_iter()
            .chain(scene.selected.iter().map(|s| (*s, SELECTED, 0.32)))
            .collect();
        for colour in [HOVERED, SELECTED] {
            let group: Vec<(Element, f32)> = marks
                .iter()
                .filter(|m| m.1 == colour)
                .map(|m| (m.0, m.2))
                .collect();
            if group.is_empty() {
                continue;
            }
            let alpha = group[0].1;
            let faces: Vec<u32> = group
                .iter()
                .filter(|(e, _)| e.kind == ElementKind::Face)
                .map(|(e, _)| e.index)
                .filter(|i| (*i as usize) < mesh.triangles.len())
                .collect();
            if !faces.is_empty() {
                let first = face_indices.len() as u32;
                for f in &faces {
                    face_indices.extend(mesh.triangles[*f as usize]);
                }
                draws.push(Draw::Faces {
                    first,
                    count: (faces.len() * 3) as u32,
                    color: [colour[0], colour[1], colour[2], alpha],
                });
            }
            let mut outline = outline_of_faces(mesh, &faces);
            for (e, _) in &group {
                match e.kind {
                    ElementKind::Edge => {
                        if let Some([a, b]) = mesh.edges.get(e.index as usize) {
                            outline.push(mesh.positions[*a as usize]);
                            outline.push(mesh.positions[*b as usize]);
                        }
                    }
                    ElementKind::Vertex => {
                        if let Some(v) = mesh.positions.get(e.index as usize) {
                            outline.extend(marker(camera, *v, f64::from(oh), 9.0));
                        }
                    }
                    ElementKind::Curve if colour == HOVERED => {
                        if let Some(c) = scene.curves.get(e.index as usize) {
                            outline.extend(c.windows(2).flat_map(|w| [w[0], w[1]]));
                        }
                    }
                    _ => {}
                }
            }
            add(&mut vertices, &mut draws, &outline, p.lines, 5.0, colour);
            add(
                &mut vertices,
                &mut draws,
                &outline,
                p.overlay,
                5.0,
                [colour[0], colour[1], colour[2], 0.30],
            );
        }

        // Soft selection: heat-map markers by weight band (depth-tested, and faintly seen
        // through the model), the inner radius ring solid and the outer one dashed.
        if let Some(soft) = scene.soft {
            // While a move is previewed the markers sit where the points go.
            let moved: Vec<(DVec3, f64)> = if scene.see_through.moves.is_empty() {
                soft.points.to_vec()
            } else {
                scene
                    .see_through
                    .moves
                    .iter()
                    .map(|(_, to, w)| (*to, *w))
                    .collect()
            };
            let mut bands: Vec<Vec<DVec3>> = vec![Vec::new(); crate::HEAT_BANDS + 1];
            for (pos, w) in &moved {
                if let Some(b) = crate::heat_band(*w) {
                    bands[b].extend(marker(camera, *pos, f64::from(oh), 7.0));
                }
            }
            for (b, pts) in bands.iter().enumerate().filter(|(_, p)| !p.is_empty()) {
                let [r, g, bl] = crate::heat_colour(b as f64 / crate::HEAT_BANDS as f64);
                add(
                    &mut vertices,
                    &mut draws,
                    pts,
                    p.lines,
                    4.0,
                    [r, g, bl, 1.0],
                );
                // Hidden parts: dashed and at reduced intensity.
                add(
                    &mut vertices,
                    &mut draws,
                    &dashed(pts, 1),
                    p.overlay,
                    4.0,
                    [r, g, bl, 0.45],
                );
            }
            let ring = |r: f64| match soft.section {
                Some(p) => sketch_core::soft_ring_in_plane(&soft.frame, soft.axes, r, p, 96)
                    .unwrap_or_default(),
                None => sketch_core::soft_ring(&soft.frame, soft.axes, r, 96),
            };
            let solid: Vec<DVec3> = ring(soft.radii[0])
                .windows(2)
                .flat_map(|w| [w[0], w[1]])
                .collect();
            let dashed: Vec<DVec3> = ring(soft.radii[1])
                .windows(2)
                .step_by(2)
                .flat_map(|w| [w[0], w[1]])
                .collect();
            let colour = [0.80, 0.33, 0.0, 1.0];
            add(&mut vertices, &mut draws, &solid, p.overlay, 4.0, colour);
            add(&mut vertices, &mut draws, &dashed, p.overlay, 4.0, colour);
        }

        // See-through items: "selected elsewhere" diamonds, the previewed move and ghosts of
        // earlier slab positions (ROADMAP §3.15 *Rules*). Outlines and shapes, not colour
        // alone; hidden parts dashed at reduced intensity.
        {
            let st = scene.see_through;
            let diamonds: Vec<DVec3> = st
                .elsewhere
                .iter()
                .flat_map(|p| diamond(camera, *p, f64::from(oh), 11.0))
                .collect();
            if !diamonds.is_empty() {
                add(&mut vertices, &mut draws, &diamonds, p.lines, 4.0, SELECTED);
                let faint = [SELECTED[0], SELECTED[1], SELECTED[2], 0.35];
                add(
                    &mut vertices,
                    &mut draws,
                    &dashed(&diamonds, 1),
                    p.overlay,
                    4.0,
                    faint,
                );
            }
            if !st.moves.is_empty() {
                let paths: Vec<DVec3> = st.moves.iter().flat_map(|(a, b, _)| [*a, *b]).collect();
                let colour = [0.80, 0.33, 0.0, 1.0];
                add(&mut vertices, &mut draws, &paths, p.lines, 4.0, colour);
                add(
                    &mut vertices,
                    &mut draws,
                    &dashed(&paths, 2),
                    p.overlay,
                    4.0,
                    [0.80, 0.33, 0.0, 0.40],
                );
                if scene.soft.is_none() {
                    let ends: Vec<DVec3> = st
                        .moves
                        .iter()
                        .flat_map(|(_, b, _)| marker(camera, *b, f64::from(oh), 7.0))
                        .collect();
                    add(&mut vertices, &mut draws, &ends, p.overlay, 4.0, colour);
                }
            }
            if !st.ghosts.is_empty() && !mesh.positions.is_empty() {
                let (c, r) = mesh.bounding_sphere();
                let outline: Vec<DVec3> = st
                    .ghosts
                    .iter()
                    .flat_map(|g| slab_outline(g, c, r * 1.1))
                    .collect();
                add(
                    &mut vertices,
                    &mut draws,
                    &dashed(&outline, 6),
                    p.overlay,
                    4.0,
                    [0.45, 0.45, 0.50, 0.55],
                );
            }
        }

        // See-through highlight of the inside and section outlines.
        let (plane, slab_bounds, has_slab) = slab_push(scene.slab, scene.mode);
        let mut outline_planes: Vec<(glam::Vec3, f32)> = Vec::new();
        if matches!(
            scene.mode,
            SectionMode::Highlight | SectionMode::XRay | SectionMode::Cut | SectionMode::Slab
        ) {
            if matches!(scene.mode, SectionMode::Highlight | SectionMode::XRay) {
                draws.push(Draw::Mesh {
                    pipeline: p.overlay,
                    triangles: false,
                    pass: 3.0,
                    color: [0.0; 4],
                });
            }
            if let Some(slab) = scene.slab
                && !mesh.triangles.is_empty()
            {
                // Computed on the GPU ([MATH-15.1]); `plane_section` is the CPU reference.
                let n = slab.frame.n;
                let offset = n.dot(slab.frame.origin);
                outline_planes = slab_bounds
                    .iter()
                    .map(|b| (n.as_vec3(), (offset + f64::from(*b)) as f32))
                    .collect();
                draws.push(Draw::Outline {
                    color: [0.60, 0.22, 0.0, 1.0],
                });
            }
        }

        let mvp: Mat4 = (camera.projection_matrix(aspect) * camera.view_matrix()).as_mat4();
        let (_, _, back) = camera.axes();
        let light = (back + DVec3::new(0.2, 0.1, 0.5)).normalize().as_vec3();
        let dark = if theme == crate::Theme::Dark {
            1.0
        } else {
            0.0
        };
        let push = |pass: f32, colour: [f32; 4]| {
            let themed = [bg[0], bg[1], bg[2], dark];
            Push {
                mvp: mvp.to_cols_array(),
                plane: if pass == 6.0 { horizon } else { plane },
                slab: [slab_bounds[0], slab_bounds[1], scene.mode.index(), pass],
                light: [light.x, light.y, light.z, has_slab],
                color: if pass == 4.0 || pass == 5.0 || pass == 7.0 || pass == 8.0 {
                    colour
                } else {
                    themed
                },
            }
        };

        // Output: a free dma-buf slot or the CPU readback buffer.
        let slot = if dmabuf {
            match self.dmabuf_slot(ow, oh) {
                Ok(slot) => slot,
                Err(e) => {
                    // Not every driver can export (lavapipe needs /dev/udmabuf): fall back to
                    // the CPU copy for good and say why on the diagnostics page.
                    self.dmabuf_enabled = false;
                    self.diagnostics.dmabuf_error = Some(e.to_string());
                    None
                }
            }
        } else {
            None
        };

        // SAFETY: buffers are created, used and destroyed within this call; the device waits
        // for the fence before reading back or freeing anything.
        unsafe {
            let vbuf = self.upload(&vertices, vk::BufferUsageFlags::VERTEX_BUFFER)?;
            let fbuf = self.upload(&face_indices, vk::BufferUsageFlags::INDEX_BUFFER)?;
            let cmd = self.begin()?;
            if !outline_planes.is_empty() {
                self.record_outline(cmd, &outline_planes)?;
            }
            let target = self.target.as_ref().expect("target created");
            let mb = self.mesh.as_ref().expect("mesh uploaded");
            let d = &self.device;
            let clear = [
                vk::ClearValue {
                    color: vk::ClearColorValue {
                        float32: [bg[0], bg[1], bg[2], 1.0],
                    },
                },
                vk::ClearValue {
                    depth_stencil: vk::ClearDepthStencilValue {
                        depth: 1.0,
                        stencil: 0,
                    },
                },
            ];
            let area = rect(0, 0, w, h);
            let stages = vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT;
            let record = |draw: &Draw| {
                match draw {
                    Draw::Lines {
                        pipeline,
                        first,
                        count,
                        pass,
                        color,
                    } => {
                        d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, *pipeline);
                        d.cmd_bind_vertex_buffers(cmd, 0, &[vbuf.buffer], &[0]);
                        d.cmd_push_constants(
                            cmd,
                            self.layout,
                            stages,
                            0,
                            bytes(&push(*pass, *color)),
                        );
                        d.cmd_draw(cmd, *count, 1, *first, 0);
                    }
                    Draw::Mesh {
                        pipeline,
                        triangles,
                        pass,
                        color,
                    } => {
                        let (buf, n) = if *triangles {
                            (&mb.triangles, mb.tri_count)
                        } else {
                            (&mb.edges, mb.edge_count)
                        };
                        if n == 0 {
                            return;
                        }
                        d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, *pipeline);
                        d.cmd_bind_vertex_buffers(cmd, 0, &[mb.vertices.buffer], &[0]);
                        d.cmd_bind_index_buffer(cmd, buf.buffer, 0, vk::IndexType::UINT32);
                        d.cmd_push_constants(
                            cmd,
                            self.layout,
                            stages,
                            0,
                            bytes(&push(*pass, *color)),
                        );
                        d.cmd_draw_indexed(cmd, n, 1, 0, 0, 0);
                    }
                    Draw::Faces {
                        first,
                        count,
                        color,
                    } => {
                        d.cmd_bind_pipeline(
                            cmd,
                            vk::PipelineBindPoint::GRAPHICS,
                            self.pipelines.translucent,
                        );
                        d.cmd_bind_vertex_buffers(cmd, 0, &[mb.vertices.buffer], &[0]);
                        d.cmd_bind_index_buffer(cmd, fbuf.buffer, 0, vk::IndexType::UINT32);
                        d.cmd_push_constants(
                            cmd,
                            self.layout,
                            stages,
                            0,
                            bytes(&push(5.0, *color)),
                        );
                        d.cmd_draw_indexed(cmd, *count, 1, *first, 0, 0);
                    }
                    Draw::Outline { color } => {
                        let Some((segments, indirect)) = self.section.segments.as_ref() else {
                            return;
                        };
                        d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, p.overlay);
                        d.cmd_bind_vertex_buffers(cmd, 0, &[segments.buffer], &[0]);
                        d.cmd_push_constants(
                            cmd,
                            self.layout,
                            stages,
                            0,
                            bytes(&push(4.0, *color)),
                        );
                        d.cmd_draw_indirect(cmd, indirect.buffer, 0, 1, 16);
                    }
                    // Recorded in its own pass below.
                    Draw::XRay => {}
                }
            };
            let begin =
                |pass: vk::RenderPass, framebuffer: vk::Framebuffer, clear: &[vk::ClearValue]| {
                    d.cmd_begin_render_pass(
                        cmd,
                        &vk::RenderPassBeginInfo::default()
                            .render_pass(pass)
                            .framebuffer(framebuffer)
                            .render_area(area)
                            .clear_values(clear),
                        vk::SubpassContents::INLINE,
                    );
                    d.cmd_set_viewport(cmd, 0, &[viewport(w, h)]);
                    d.cmd_set_scissor(cmd, 0, &[area]);
                };
            match draws.iter().position(|d| matches!(d, Draw::XRay)) {
                None => {
                    begin(self.render_pass, target.framebuffer, &clear);
                    draws.iter().for_each(record);
                    d.cmd_end_render_pass(cmd);
                }
                Some(at) => {
                    // X-ray: opaque part, see-through surfaces accumulated without sorting,
                    // then their composite and the overlays.
                    let s = &self.section;
                    begin(s.keep_pass, target.framebuffer, &clear);
                    draws[..at].iter().for_each(record);
                    d.cmd_end_render_pass(cmd);
                    let oit_clear = [
                        vk::ClearValue {
                            color: vk::ClearColorValue { float32: [0.0; 4] },
                        },
                        vk::ClearValue {
                            color: vk::ClearColorValue { float32: [1.0; 4] },
                        },
                    ];
                    begin(s.oit_pass, target.oit_framebuffer, &oit_clear);
                    if mb.tri_count > 0 {
                        d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, s.oit);
                        d.cmd_bind_vertex_buffers(cmd, 0, &[mb.vertices.buffer], &[0]);
                        d.cmd_bind_index_buffer(cmd, mb.triangles.buffer, 0, vk::IndexType::UINT32);
                        d.cmd_push_constants(
                            cmd,
                            self.layout,
                            stages,
                            0,
                            bytes(&push(1.0, [0.0; 4])),
                        );
                        d.cmd_draw_indexed(cmd, mb.tri_count, 1, 0, 0, 0);
                    }
                    d.cmd_end_render_pass(cmd);
                    begin(s.after_pass, target.framebuffer, &[]);
                    d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, s.composite);
                    d.cmd_bind_descriptor_sets(
                        cmd,
                        vk::PipelineBindPoint::GRAPHICS,
                        s.composite_layout(),
                        0,
                        &[s.composite_set],
                        &[],
                    );
                    d.cmd_draw(cmd, 3, 1, 0, 0);
                    draws[at + 1..].iter().for_each(record);
                    d.cmd_end_render_pass(cmd);
                }
            }

            // Box filter SS× → 1× on the GPU (linear blit of an exact 2× image).
            barrier(
                d,
                cmd,
                target.resolved.image,
                vk::ImageLayout::UNDEFINED,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                vk::AccessFlags::empty(),
                vk::AccessFlags::TRANSFER_WRITE,
            );
            let layers = vk::ImageSubresourceLayers::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .layer_count(1);
            d.cmd_blit_image(
                cmd,
                target.color.image,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                target.resolved.image,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                &[vk::ImageBlit {
                    src_subresource: layers,
                    src_offsets: [
                        vk::Offset3D::default(),
                        vk::Offset3D {
                            x: w as i32,
                            y: h as i32,
                            z: 1,
                        },
                    ],
                    dst_subresource: layers,
                    dst_offsets: [
                        vk::Offset3D::default(),
                        vk::Offset3D {
                            x: ow as i32,
                            y: oh as i32,
                            z: 1,
                        },
                    ],
                }],
                vk::Filter::LINEAR,
            );
            barrier(
                d,
                cmd,
                target.resolved.image,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                vk::AccessFlags::TRANSFER_WRITE,
                vk::AccessFlags::TRANSFER_READ,
            );
            let (dst, row_texels) = match slot {
                Some(i) => (self.slots[i].buffer.buffer, self.slots[i].stride / 4),
                None => (target.readback.buffer, ow),
            };
            d.cmd_copy_image_to_buffer(
                cmd,
                target.resolved.image,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                dst,
                &[vk::BufferImageCopy::default()
                    .buffer_row_length(row_texels)
                    .image_subresource(layers)
                    .image_extent(vk::Extent3D {
                        width: ow,
                        height: oh,
                        depth: 1,
                    })],
            );
            self.submit_and_wait(cmd)?;
            self.free_buffer(vbuf);
            self.free_buffer(fbuf);
            if scene.revision == 0 {
                if let Some(old) = self.mesh.take() {
                    for b in [old.vertices, old.triangles, old.edges] {
                        self.free_buffer(b);
                    }
                }
            }
            if let Some(i) = slot {
                let s = &self.slots[i];
                s.busy.store(true, Ordering::Release);
                return Ok(FrameOutput::Dmabuf(DmabufFrame {
                    fd: raw_fd(&s.fd),
                    width: s.width,
                    height: s.height,
                    stride: s.stride,
                    fourcc: DRM_FORMAT_ABGR8888,
                    modifier: DRM_FORMAT_MOD_LINEAR,
                    busy: s.busy.clone(),
                }));
            }
            let target = self.target.as_ref().expect("target");
            let size = (ow * oh * 4) as usize;
            let ptr = self.device.map_memory(
                target.readback.memory,
                0,
                size as u64,
                vk::MemoryMapFlags::empty(),
            )?;
            let pixels = std::slice::from_raw_parts(ptr.cast::<u8>(), size).to_vec();
            self.device.unmap_memory(target.readback.memory);
            Ok(FrameOutput::Pixels(RgbaImage {
                width: ow,
                height: oh,
                pixels,
            }))
        }
    }

    /// Finds (or creates) an idle dma-buf slot of the given size.
    fn dmabuf_slot(&mut self, w: u32, h: u32) -> Result<Option<usize>, RenderError> {
        let (keep, stale): (Vec<DmabufSlot>, Vec<DmabufSlot>) = std::mem::take(&mut self.slots)
            .into_iter()
            .partition(|s| s.width == w && s.height == h || s.busy.load(Ordering::Acquire));
        self.slots = keep;
        for s in stale {
            // SAFETY: the slot is idle and of the wrong size; nobody uses it any more.
            unsafe { self.free_buffer(s.buffer) };
        }
        if let Some(i) = self
            .slots
            .iter()
            .position(|s| s.width == w && s.height == h && !s.busy.load(Ordering::Acquire))
        {
            return Ok(Some(i));
        }
        if self.slots.len() >= MAX_DMABUF_SLOTS {
            return Ok(None);
        }
        let Some(ext) = self.external_fd.as_ref() else {
            return Ok(None);
        };
        let stride = (w * 4).div_ceil(DMABUF_ROW_ALIGN) * DMABUF_ROW_ALIGN;
        let size = u64::from(stride) * u64::from(h);
        // SAFETY: buffer and memory are created for export and owned by the slot.
        unsafe {
            let mut external = vk::ExternalMemoryBufferCreateInfo::default()
                .handle_types(vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT);
            let buffer = self.device.create_buffer(
                &vk::BufferCreateInfo::default()
                    .size(size)
                    .usage(vk::BufferUsageFlags::TRANSFER_DST)
                    .push_next(&mut external),
                None,
            )?;
            let req = self.device.get_buffer_memory_requirements(buffer);
            let index = self
                .memory_type(req.memory_type_bits, vk::MemoryPropertyFlags::DEVICE_LOCAL)
                .or_else(|| {
                    self.memory_type(req.memory_type_bits, vk::MemoryPropertyFlags::empty())
                })
                .ok_or(RenderError::NoMemoryType)?;
            let mut export = vk::ExportMemoryAllocateInfo::default()
                .handle_types(vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT);
            let mut dedicated = vk::MemoryDedicatedAllocateInfo::default().buffer(buffer);
            let memory = match self.device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(req.size)
                    .memory_type_index(index)
                    .push_next(&mut export)
                    .push_next(&mut dedicated),
                None,
            ) {
                Ok(m) => m,
                Err(e) => {
                    self.device.destroy_buffer(buffer, None);
                    return Err(e.into());
                }
            };
            self.device.bind_buffer_memory(buffer, memory, 0)?;
            let raw = ext.get_memory_fd(
                &vk::MemoryGetFdInfoKHR::default()
                    .memory(memory)
                    .handle_type(vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT),
            )?;
            self.slots.push(DmabufSlot {
                width: w,
                height: h,
                stride,
                buffer: Buffer {
                    buffer,
                    memory,
                    size,
                },
                fd: own_fd(raw),
                busy: Arc::new(AtomicBool::new(false)),
            });
        }
        Ok(Some(self.slots.len() - 1))
    }

    /// Picks the element at pixel `(x, y)` of a `width × height` view: a vertex within
    /// `radius` pixels, else an edge or curve within `radius`, else the face under the cursor.
    pub fn pick(
        &mut self,
        scene: &Scene<'_>,
        width: u32,
        height: u32,
        x: f64,
        y: f64,
        radius: u32,
    ) -> Result<Option<Pick>, RenderError> {
        let (w, h) = (width.max(1), height.max(1));
        if x < 0.0 || y < 0.0 || x >= f64::from(w) || y >= f64::from(h) {
            return Ok(None);
        }
        self.ensure_pick_target(w, h)?;
        self.ensure_pick_geometry(scene)?;
        let (cx, cy) = (x as i64, y as i64);
        let r = i64::from(radius);
        let x0 = (cx - r).max(0) as u32;
        let y0 = (cy - r).max(0) as u32;
        let x1 = ((cx + r) as u32).min(w - 1);
        let y1 = ((cy + r) as u32).min(h - 1);
        let (rw, rh) = (x1 - x0 + 1, y1 - y0 + 1);
        let camera = scene.camera;
        let aspect = f64::from(w) / f64::from(h);
        let mvp: Mat4 = (camera.projection_matrix(aspect) * camera.view_matrix()).as_mat4();
        let (plane, slab_bounds, has_slab) = slab_push(scene.slab, scene.mode);
        let push = Push {
            mvp: mvp.to_cols_array(),
            plane,
            slab: [slab_bounds[0], slab_bounds[1], scene.mode.index(), 0.0],
            light: [0.0, 0.0, 0.0, has_slab],
            color: [0.0; 4],
        };
        let n = u64::from(rw * rh);
        // SAFETY: as in `render`; the readback buffer is freed after the fence.
        unsafe {
            let readback = self.create_buffer(
                n * 8,
                vk::BufferUsageFlags::TRANSFER_DST,
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            )?;
            let t = self.pick_target.as_ref().expect("pick target");
            let g = self.pick_geometry.as_ref().expect("pick geometry");
            let d = &self.device;
            let cmd = self.begin()?;
            let clear = [
                vk::ClearValue {
                    color: vk::ClearColorValue { uint32: [0; 4] },
                },
                vk::ClearValue {
                    depth_stencil: vk::ClearDepthStencilValue {
                        depth: 1.0,
                        stencil: 0,
                    },
                },
            ];
            d.cmd_begin_render_pass(
                cmd,
                &vk::RenderPassBeginInfo::default()
                    .render_pass(self.pick_pass)
                    .framebuffer(t.framebuffer)
                    .render_area(rect(0, 0, w, h))
                    .clear_values(&clear),
                vk::SubpassContents::INLINE,
            );
            d.cmd_set_viewport(cmd, 0, &[viewport(w, h)]);
            d.cmd_set_scissor(cmd, 0, &[rect(x0, y0, rw, rh)]);
            d.cmd_bind_vertex_buffers(cmd, 0, &[g.vertices.buffer], &[0]);
            let stages = vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT;
            d.cmd_push_constants(cmd, self.layout, stages, 0, bytes(&push));
            if g.tri_vertices > 0 {
                d.cmd_bind_pipeline(
                    cmd,
                    vk::PipelineBindPoint::GRAPHICS,
                    self.pipelines.pick_tris,
                );
                d.cmd_draw(cmd, g.tri_vertices, 1, 0, 0);
            }
            if g.line_vertices > 0 {
                d.cmd_bind_pipeline(
                    cmd,
                    vk::PipelineBindPoint::GRAPHICS,
                    self.pipelines.pick_lines,
                );
                d.cmd_draw(cmd, g.line_vertices, 1, g.tri_vertices, 0);
            }
            d.cmd_end_render_pass(cmd);
            let offset = vk::Offset3D {
                x: x0 as i32,
                y: y0 as i32,
                z: 0,
            };
            let extent = vk::Extent3D {
                width: rw,
                height: rh,
                depth: 1,
            };
            d.cmd_copy_image_to_buffer(
                cmd,
                t.ids.image,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                readback.buffer,
                &[vk::BufferImageCopy::default()
                    .image_subresource(
                        vk::ImageSubresourceLayers::default()
                            .aspect_mask(vk::ImageAspectFlags::COLOR)
                            .layer_count(1),
                    )
                    .image_offset(offset)
                    .image_extent(extent)],
            );
            d.cmd_copy_image_to_buffer(
                cmd,
                t.depth.image,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                readback.buffer,
                &[vk::BufferImageCopy::default()
                    .buffer_offset(n * 4)
                    .image_subresource(
                        vk::ImageSubresourceLayers::default()
                            .aspect_mask(vk::ImageAspectFlags::DEPTH)
                            .layer_count(1),
                    )
                    .image_offset(offset)
                    .image_extent(extent)],
            );
            self.submit_and_wait(cmd)?;
            let ptr =
                self.device
                    .map_memory(readback.memory, 0, n * 8, vk::MemoryMapFlags::empty())?;
            let raw = std::slice::from_raw_parts(ptr.cast::<u32>(), (n * 2) as usize);
            let ids = raw[..n as usize].to_vec();
            let depths: Vec<f32> = raw[n as usize..]
                .iter()
                .map(|b| f32::from_bits(*b))
                .collect();
            self.device.unmap_memory(readback.memory);
            self.free_buffer(readback);
            if scene.revision == 0 {
                if let Some(old) = self.pick_geometry.take() {
                    self.free_buffer(old.vertices);
                }
            }
            Ok(resolve_pick(
                scene,
                (w, h),
                (x, y),
                radius,
                (x0, y0, rw),
                &ids,
                &depths,
            ))
        }
    }

    fn ensure_pick_geometry(&mut self, scene: &Scene<'_>) -> Result<(), RenderError> {
        if scene.revision != 0
            && self
                .pick_geometry
                .as_ref()
                .is_some_and(|g| g.revision == scene.revision)
        {
            return Ok(());
        }
        let mesh = scene.mesh;
        let mut v: Vec<PickVertex> = Vec::with_capacity(mesh.triangles.len() * 3);
        let pos = |p: DVec3| p.as_vec3().to_array();
        for (i, t) in mesh.triangles.iter().enumerate() {
            for k in t {
                v.push(PickVertex {
                    pos: pos(mesh.positions[*k as usize]),
                    id: KIND_FACE | (i as u32 & INDEX_MASK),
                });
            }
        }
        let tri_vertices = v.len() as u32;
        for (i, [a, b]) in mesh.edges.iter().enumerate() {
            for k in [a, b] {
                v.push(PickVertex {
                    pos: pos(mesh.positions[*k as usize]),
                    id: KIND_EDGE | (i as u32 & INDEX_MASK),
                });
            }
        }
        for (i, c) in scene.curves.iter().enumerate() {
            for w in c.windows(2) {
                for p in w {
                    v.push(PickVertex {
                        pos: pos(*p),
                        id: KIND_CURVE | (i as u32 & INDEX_MASK),
                    });
                }
            }
        }
        let line_vertices = v.len() as u32 - tri_vertices;
        // SAFETY: the old buffer is idle.
        unsafe {
            if let Some(old) = self.pick_geometry.take() {
                self.free_buffer(old.vertices);
            }
            self.pick_geometry = Some(PickBuffers {
                revision: scene.revision,
                vertices: self.upload(&v, vk::BufferUsageFlags::VERTEX_BUFFER)?,
                tri_vertices,
                line_vertices,
            });
        }
        Ok(())
    }

    unsafe fn begin(&self) -> Result<vk::CommandBuffer, RenderError> {
        // SAFETY: valid pool; one-time submit buffer freed in `submit_and_wait`.
        unsafe {
            let cmd = self.device.allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(self.pool)
                    .command_buffer_count(1),
            )?[0];
            self.device.begin_command_buffer(
                cmd,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )?;
            Ok(cmd)
        }
    }

    unsafe fn submit_and_wait(&self, cmd: vk::CommandBuffer) -> Result<(), RenderError> {
        // SAFETY: `cmd` was recorded by `begin`; waiting on the fence makes everything idle.
        unsafe {
            let d = &self.device;
            d.end_command_buffer(cmd)?;
            let fence = d.create_fence(&vk::FenceCreateInfo::default(), None)?;
            let cmds = [cmd];
            let result = d
                .queue_submit(
                    self.queue,
                    &[vk::SubmitInfo::default().command_buffers(&cmds)],
                    fence,
                )
                .and_then(|()| d.wait_for_fences(&[fence], true, u64::MAX));
            d.destroy_fence(fence, None);
            d.free_command_buffers(self.pool, &cmds);
            Ok(result?)
        }
    }

    unsafe fn upload<T: Copy>(
        &self,
        data: &[T],
        usage: vk::BufferUsageFlags,
    ) -> Result<Buffer, RenderError> {
        let size = (std::mem::size_of_val(data) as u64).max(16);
        // SAFETY: caller guarantees the device is valid; memory is host-visible and coherent.
        unsafe {
            let buffer = self.create_buffer(
                size,
                usage,
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            )?;
            let ptr =
                self.device
                    .map_memory(buffer.memory, 0, size, vk::MemoryMapFlags::empty())?;
            std::ptr::copy_nonoverlapping(
                data.as_ptr().cast::<u8>(),
                ptr.cast::<u8>(),
                std::mem::size_of_val(data),
            );
            self.device.unmap_memory(buffer.memory);
            Ok(buffer)
        }
    }

    unsafe fn create_buffer(
        &self,
        size: u64,
        usage: vk::BufferUsageFlags,
        props: vk::MemoryPropertyFlags,
    ) -> Result<Buffer, RenderError> {
        // SAFETY: plain buffer creation on a valid device.
        unsafe {
            let buffer = self.device.create_buffer(
                &vk::BufferCreateInfo::default().size(size).usage(usage),
                None,
            )?;
            let req = self.device.get_buffer_memory_requirements(buffer);
            let memory = self.allocate(req, props)?;
            self.device.bind_buffer_memory(buffer, memory, 0)?;
            Ok(Buffer {
                buffer,
                memory,
                size,
            })
        }
    }

    unsafe fn free_buffer(&self, b: Buffer) {
        let _ = b.size;
        // SAFETY: the buffer is no longer used by the GPU (fence waited).
        unsafe {
            self.device.destroy_buffer(b.buffer, None);
            self.device.free_memory(b.memory, None);
        }
    }

    fn memory_type(&self, bits: u32, props: vk::MemoryPropertyFlags) -> Option<u32> {
        (0..self.memory.memory_type_count).find(|i| {
            bits & (1 << i) != 0
                && self.memory.memory_types[*i as usize]
                    .property_flags
                    .contains(props)
        })
    }

    unsafe fn allocate(
        &self,
        req: vk::MemoryRequirements,
        props: vk::MemoryPropertyFlags,
    ) -> Result<vk::DeviceMemory, RenderError> {
        let index = self
            .memory_type(req.memory_type_bits, props)
            .ok_or(RenderError::NoMemoryType)?;
        // SAFETY: valid allocation info for this device.
        Ok(unsafe {
            self.device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(req.size)
                    .memory_type_index(index),
                None,
            )?
        })
    }

    unsafe fn create_image(
        &self,
        w: u32,
        h: u32,
        format: vk::Format,
        usage: vk::ImageUsageFlags,
        aspect: vk::ImageAspectFlags,
    ) -> Result<Image, RenderError> {
        // SAFETY: image, memory and view are created on a valid device and owned by `Image`.
        unsafe {
            let image = self.device.create_image(
                &vk::ImageCreateInfo::default()
                    .image_type(vk::ImageType::TYPE_2D)
                    .format(format)
                    .extent(vk::Extent3D {
                        width: w,
                        height: h,
                        depth: 1,
                    })
                    .mip_levels(1)
                    .array_layers(1)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .usage(usage),
                None,
            )?;
            let req = self.device.get_image_memory_requirements(image);
            let memory = self.allocate(req, vk::MemoryPropertyFlags::DEVICE_LOCAL)?;
            self.device.bind_image_memory(image, memory, 0)?;
            let view = self.device.create_image_view(
                &vk::ImageViewCreateInfo::default()
                    .image(image)
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(format)
                    .subresource_range(
                        vk::ImageSubresourceRange::default()
                            .aspect_mask(aspect)
                            .level_count(1)
                            .layer_count(1),
                    ),
                None,
            )?;
            Ok(Image {
                image,
                memory,
                view,
            })
        }
    }

    unsafe fn destroy_image(&self, img: Image) {
        // SAFETY: the image is idle.
        unsafe {
            self.device.destroy_image_view(img.view, None);
            self.device.destroy_image(img.image, None);
            self.device.free_memory(img.memory, None);
        }
    }

    fn ensure_target(&mut self, w: u32, h: u32) -> Result<(), RenderError> {
        if self
            .target
            .as_ref()
            .is_some_and(|t| t.width == w && t.height == h)
        {
            return Ok(());
        }
        // SAFETY: the old target is idle (every render waits for its fence) before destruction.
        unsafe {
            if let Some(old) = self.target.take() {
                self.destroy_target(old);
            }
            let color = self.create_image(
                w,
                h,
                COLOR_FORMAT,
                vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC,
                vk::ImageAspectFlags::COLOR,
            )?;
            let depth = self.create_image(
                w,
                h,
                self.depth_format,
                vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
                vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL,
            )?;
            let views = [color.view, depth.view];
            let framebuffer = self.device.create_framebuffer(
                &vk::FramebufferCreateInfo::default()
                    .render_pass(self.render_pass)
                    .attachments(&views)
                    .width(w)
                    .height(h)
                    .layers(1),
                None,
            )?;
            let target_image = |format| {
                self.create_image(
                    w,
                    h,
                    format,
                    vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::SAMPLED,
                    vk::ImageAspectFlags::COLOR,
                )
            };
            let accum = target_image(ACCUM_FORMAT)?;
            let reveal = target_image(REVEAL_FORMAT)?;
            let oit_views = [accum.view, reveal.view, depth.view];
            let oit_framebuffer = self.device.create_framebuffer(
                &vk::FramebufferCreateInfo::default()
                    .render_pass(self.section.oit_pass)
                    .attachments(&oit_views)
                    .width(w)
                    .height(h)
                    .layers(1),
                None,
            )?;
            self.bind_oit_images(accum.view, reveal.view);
            let (ow, oh) = (w / SS, h / SS);
            let resolved = self.create_image(
                ow,
                oh,
                COLOR_FORMAT,
                vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::TRANSFER_SRC,
                vk::ImageAspectFlags::COLOR,
            )?;
            let readback = self.create_buffer(
                u64::from(ow) * u64::from(oh) * 4,
                vk::BufferUsageFlags::TRANSFER_DST,
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            )?;
            self.target = Some(Target {
                width: w,
                height: h,
                color,
                depth,
                framebuffer,
                accum,
                reveal,
                oit_framebuffer,
                resolved,
                readback,
            });
        }
        Ok(())
    }

    fn ensure_pick_target(&mut self, w: u32, h: u32) -> Result<(), RenderError> {
        if self
            .pick_target
            .as_ref()
            .is_some_and(|t| t.width == w && t.height == h)
        {
            return Ok(());
        }
        // SAFETY: as in `ensure_target`.
        unsafe {
            if let Some(old) = self.pick_target.take() {
                self.device.destroy_framebuffer(old.framebuffer, None);
                self.destroy_image(old.ids);
                self.destroy_image(old.depth);
            }
            let ids = self.create_image(
                w,
                h,
                ID_FORMAT,
                vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC,
                vk::ImageAspectFlags::COLOR,
            )?;
            let depth = self.create_image(
                w,
                h,
                DEPTH_FORMAT,
                vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC,
                vk::ImageAspectFlags::DEPTH,
            )?;
            let views = [ids.view, depth.view];
            let framebuffer = self.device.create_framebuffer(
                &vk::FramebufferCreateInfo::default()
                    .render_pass(self.pick_pass)
                    .attachments(&views)
                    .width(w)
                    .height(h)
                    .layers(1),
                None,
            )?;
            self.pick_target = Some(PickTarget {
                width: w,
                height: h,
                ids,
                depth,
                framebuffer,
            });
        }
        Ok(())
    }

    unsafe fn destroy_target(&self, t: Target) {
        // SAFETY: the target is idle.
        unsafe {
            self.device.destroy_framebuffer(t.framebuffer, None);
            self.device.destroy_framebuffer(t.oit_framebuffer, None);
            for img in [t.color, t.depth, t.resolved, t.accum, t.reveal] {
                self.destroy_image(img);
            }
            self.free_buffer(t.readback);
        }
    }
}

impl Drop for OffscreenRenderer {
    fn drop(&mut self) {
        // SAFETY: wait for the GPU, then destroy everything in reverse creation order.
        unsafe {
            let _ = self.device.device_wait_idle();
            if let Some(t) = self.target.take() {
                self.destroy_target(t);
            }
            if let Some(t) = self.pick_target.take() {
                self.device.destroy_framebuffer(t.framebuffer, None);
                self.destroy_image(t.ids);
                self.destroy_image(t.depth);
            }
            if let Some(m) = self.mesh.take() {
                for b in [m.vertices, m.triangles, m.edges] {
                    self.free_buffer(b);
                }
            }
            if let Some(g) = self.pick_geometry.take() {
                self.free_buffer(g.vertices);
            }
            for s in std::mem::take(&mut self.slots) {
                self.free_buffer(s.buffer);
            }
            if let Some((a, b)) = self.section.segments.take() {
                self.free_buffer(a);
                self.free_buffer(b);
            }
            self.section.destroy(&self.device);
            let p = self.pipelines;
            for pipeline in [
                p.opaque,
                p.translucent,
                p.lines,
                p.overlay,
                p.background,
                p.pick_tris,
                p.pick_lines,
                p.stencil,
                p.cap,
            ] {
                self.device.destroy_pipeline(pipeline, None);
            }
            self.device.destroy_pipeline_layout(self.layout, None);
            self.device.destroy_render_pass(self.render_pass, None);
            self.device.destroy_render_pass(self.pick_pass, None);
            self.device.destroy_command_pool(self.pool, None);
            self.device.destroy_device(None);
            self.instance.destroy_instance(None);
        }
    }
}

/// Slab plane, bounds and flag for the push constants.
fn slab_push(slab: Option<Slab>, mode: SectionMode) -> ([f32; 4], [f32; 2], f32) {
    match slab {
        Some(slab) if mode != SectionMode::Off => {
            let n = slab.frame.n;
            let offset = n.dot(slab.frame.origin);
            let (lo, hi) = slab.range();
            (
                [n.x as f32, n.y as f32, n.z as f32, offset as f32],
                [lo as f32, hi as f32],
                1.0,
            )
        }
        _ => ([0.0, 0.0, 1.0, 0.0], [0.0, 0.0], 0.0),
    }
}

/// Chooses the picked element from the ID and depth window around the cursor.
fn resolve_pick(
    scene: &Scene<'_>,
    (w, h): (u32, u32),
    (x, y): (f64, f64),
    radius: u32,
    (x0, y0, rw): (u32, u32, u32),
    ids: &[u32],
    depths: &[f32],
) -> Option<Pick> {
    let camera = scene.camera;
    let mesh = scene.mesh;
    let (wf, hf) = (f64::from(w), f64::from(h));
    let pixel = |i: usize| {
        (
            f64::from(x0 + i as u32 % rw) + 0.5,
            f64::from(y0 + i as u32 / rw) + 0.5,
        )
    };
    // Distances on screen are measured from the centre of the pixel under the cursor, so a
    // cursor on a pixel corner (integer coordinates, as most pointers report) does not tie
    // with the neighbouring pixels and the pixel under it is always the nearest one.
    let (cx, cy) = (x.floor() + 0.5, y.floor() + 0.5);
    let dist2 = |(px, py): (f64, f64)| (px - cx).powi(2) + (py - cy).powi(2);
    let under_cursor = |i: usize| {
        let (px, py) = pixel(i);
        (px - 0.5) as i64 == x.floor() as i64 && (py - 0.5) as i64 == y.floor() as i64
    };
    let unproject = |i: usize| {
        let (px, py) = pixel(i);
        camera.unproject(px, py, f64::from(depths[i]), wf, hf)
    };
    let centre = ids
        .iter()
        .enumerate()
        .filter(|(_, id)| **id != 0)
        .map(|(i, _)| i)
        .min_by(|a, b| dist2(pixel(*a)).total_cmp(&dist2(pixel(*b))));
    let r2 = f64::from(radius).powi(2);

    // Vertices of every face and edge in the window, nearest to the cursor on screen.
    let vertex_r2 = f64::from(radius.min(6)).powi(2);
    let mut candidates: Vec<u32> = Vec::new();
    for id in ids.iter().filter(|id| **id != 0) {
        let index = (id & INDEX_MASK) as usize;
        match id & !INDEX_MASK {
            KIND_FACE => candidates.extend(mesh.triangles.get(index).into_iter().flatten()),
            KIND_EDGE => candidates.extend(mesh.edges.get(index).into_iter().flatten()),
            _ => {}
        }
    }
    candidates.sort_unstable();
    candidates.dedup();
    let vertex = candidates
        .iter()
        .map(|v| {
            (*v, {
                let (px, py) = camera.project(mesh.positions[*v as usize], wf, hf);
                (px - x).powi(2) + (py - y).powi(2)
            })
        })
        .filter(|(_, d)| *d <= vertex_r2)
        .min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
    if let Some((v, _)) = vertex {
        return Some(Pick {
            element: Element {
                kind: ElementKind::Vertex,
                index: v,
            },
            point: mesh.positions[v as usize],
        });
    }
    // Edges and curves within the radius.
    let line = ids
        .iter()
        .enumerate()
        .filter(|(_, id)| matches!(**id & !INDEX_MASK, KIND_EDGE | KIND_CURVE))
        .map(|(i, id)| (i, *id, dist2(pixel(i))))
        .filter(|(i, _, d)| *d <= r2 || under_cursor(*i))
        .min_by(|a, b| a.2.total_cmp(&b.2).then(a.1.cmp(&b.1)));
    if let Some((i, id, _)) = line {
        let kind = if id & !INDEX_MASK == KIND_EDGE {
            ElementKind::Edge
        } else {
            ElementKind::Curve
        };
        return Some(Pick {
            element: Element {
                kind,
                index: id & INDEX_MASK,
            },
            point: unproject(i),
        });
    }
    // The face exactly under the cursor.
    let c = centre?;
    let id = ids[c];
    (under_cursor(c) && id & !INDEX_MASK == KIND_FACE).then(|| Pick {
        element: Element {
            kind: ElementKind::Face,
            index: id & INDEX_MASK,
        },
        point: camera.unproject(x, y, f64::from(depths[c]), wf, hf),
    })
}

fn bytes(p: &Push) -> &[u8] {
    // SAFETY: `Push` is `repr(C)` plain old data.
    unsafe {
        std::slice::from_raw_parts((p as *const Push).cast::<u8>(), std::mem::size_of::<Push>())
    }
}

fn rect(x: u32, y: u32, w: u32, h: u32) -> vk::Rect2D {
    vk::Rect2D {
        offset: vk::Offset2D {
            x: x as i32,
            y: y as i32,
        },
        extent: vk::Extent2D {
            width: w,
            height: h,
        },
    }
}

fn viewport(w: u32, h: u32) -> vk::Viewport {
    vk::Viewport {
        x: 0.0,
        y: 0.0,
        width: w as f32,
        height: h as f32,
        min_depth: 0.0,
        max_depth: 1.0,
    }
}

unsafe fn barrier(
    d: &ash::Device,
    cmd: vk::CommandBuffer,
    image: vk::Image,
    old: vk::ImageLayout,
    new: vk::ImageLayout,
    src: vk::AccessFlags,
    dst: vk::AccessFlags,
) {
    let b = vk::ImageMemoryBarrier::default()
        .image(image)
        .old_layout(old)
        .new_layout(new)
        .src_access_mask(src)
        .dst_access_mask(dst)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .subresource_range(
            vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1),
        );
    // SAFETY: recording into a command buffer in the recording state.
    unsafe {
        d.cmd_pipeline_barrier(
            cmd,
            vk::PipelineStageFlags::TRANSFER,
            vk::PipelineStageFlags::TRANSFER,
            vk::DependencyFlags::empty(),
            &[],
            &[],
            &[b],
        );
    }
}

unsafe fn create_render_pass(
    device: &ash::Device,
    color_format: vk::Format,
    depth_format: vk::Format,
    keep_depth: bool,
) -> Result<vk::RenderPass, RenderError> {
    let attachments = [
        vk::AttachmentDescription::default()
            .format(color_format)
            .samples(vk::SampleCountFlags::TYPE_1)
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .store_op(vk::AttachmentStoreOp::STORE)
            .initial_layout(vk::ImageLayout::UNDEFINED)
            .final_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL),
        vk::AttachmentDescription::default()
            .format(depth_format)
            .samples(vk::SampleCountFlags::TYPE_1)
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .stencil_load_op(vk::AttachmentLoadOp::CLEAR)
            .stencil_store_op(vk::AttachmentStoreOp::DONT_CARE)
            .store_op(if keep_depth {
                vk::AttachmentStoreOp::STORE
            } else {
                vk::AttachmentStoreOp::DONT_CARE
            })
            .initial_layout(vk::ImageLayout::UNDEFINED)
            .final_layout(if keep_depth {
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL
            } else {
                vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL
            }),
    ];
    let color_ref = [vk::AttachmentReference {
        attachment: 0,
        layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
    }];
    let depth_ref = vk::AttachmentReference {
        attachment: 1,
        layout: vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
    };
    let subpass = [vk::SubpassDescription::default()
        .pipeline_bind_point(vk::PipelineBindPoint::GRAPHICS)
        .color_attachments(&color_ref)
        .depth_stencil_attachment(&depth_ref)];
    let deps = [vk::SubpassDependency::default()
        .src_subpass(0)
        .dst_subpass(vk::SUBPASS_EXTERNAL)
        .src_stage_mask(
            vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT
                | vk::PipelineStageFlags::LATE_FRAGMENT_TESTS,
        )
        .dst_stage_mask(vk::PipelineStageFlags::TRANSFER)
        .src_access_mask(
            vk::AccessFlags::COLOR_ATTACHMENT_WRITE
                | vk::AccessFlags::DEPTH_STENCIL_ATTACHMENT_WRITE,
        )
        .dst_access_mask(vk::AccessFlags::TRANSFER_READ)];
    // SAFETY: valid create info.
    Ok(unsafe {
        device.create_render_pass(
            &vk::RenderPassCreateInfo::default()
                .attachments(&attachments)
                .subpasses(&subpass)
                .dependencies(&deps),
            None,
        )?
    })
}

fn spirv(bytes: &[u8]) -> Vec<u32> {
    bytes
        .chunks_exact(4)
        .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect()
}

/// (topology, depth test, depth write, depth bias, blending)
/// Topology, depth test, depth write, depth bias, blending, stencil use.
type Config = (vk::PrimitiveTopology, bool, bool, bool, bool, Stencil);

/// How a pipeline uses the stencil buffer.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stencil {
    /// Not at all.
    Off,
    /// Inverts the lowest bit for every surface layer; writes no colour and no depth.
    Count,
    /// Draws where the count is odd and resets it.
    Cap,
}

#[allow(clippy::too_many_arguments)]
unsafe fn build_pipelines(
    device: &ash::Device,
    render_pass: vk::RenderPass,
    layout: vk::PipelineLayout,
    line_width: f32,
    vert: &[u8],
    frag: &[u8],
    vertex_input: &vk::PipelineVertexInputStateCreateInfo<'_>,
    configs: &[Config],
) -> Result<Vec<vk::Pipeline>, RenderError> {
    let (vcode, fcode) = (spirv(vert), spirv(frag));
    // SAFETY: SPIR-V produced and validated by naga at build time.
    let (vs, fs) = unsafe {
        (
            device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&vcode), None)?,
            device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&fcode), None)?,
        )
    };
    let stages = [
        vk::PipelineShaderStageCreateInfo::default()
            .stage(vk::ShaderStageFlags::VERTEX)
            .module(vs)
            .name(c"vs_main"),
        vk::PipelineShaderStageCreateInfo::default()
            .stage(vk::ShaderStageFlags::FRAGMENT)
            .module(fs)
            .name(c"fs_main"),
    ];
    let viewport = vk::PipelineViewportStateCreateInfo::default()
        .viewport_count(1)
        .scissor_count(1);
    let dynamic = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
    let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dynamic);
    let multisample = vk::PipelineMultisampleStateCreateInfo::default()
        .rasterization_samples(vk::SampleCountFlags::TYPE_1);
    let mut out = Vec::new();
    for &(topology, test, write, bias, blend, stencil) in configs {
        let attachment = [if stencil == Stencil::Count {
            vk::PipelineColorBlendAttachmentState::default()
                .color_write_mask(vk::ColorComponentFlags::empty())
        } else if blend {
            vk::PipelineColorBlendAttachmentState::default()
                .blend_enable(true)
                .src_color_blend_factor(vk::BlendFactor::SRC_ALPHA)
                .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
                .color_blend_op(vk::BlendOp::ADD)
                .src_alpha_blend_factor(vk::BlendFactor::ONE)
                .dst_alpha_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
                .alpha_blend_op(vk::BlendOp::ADD)
                .color_write_mask(vk::ColorComponentFlags::RGBA)
        } else {
            vk::PipelineColorBlendAttachmentState::default()
                .color_write_mask(vk::ColorComponentFlags::RGBA)
        }];
        let blend_state = vk::PipelineColorBlendStateCreateInfo::default().attachments(&attachment);
        let assembly = vk::PipelineInputAssemblyStateCreateInfo::default().topology(topology);
        let raster = vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(vk::PolygonMode::FILL)
            .cull_mode(vk::CullModeFlags::NONE)
            .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
            .line_width(line_width)
            .depth_bias_enable(bias)
            .depth_bias_constant_factor(1.0)
            .depth_bias_slope_factor(1.0);
        let op = |compare, pass, reference| {
            vk::StencilOpState::default()
                .fail_op(vk::StencilOp::KEEP)
                .pass_op(pass)
                .depth_fail_op(pass)
                .compare_op(compare)
                .compare_mask(1)
                .write_mask(1)
                .reference(reference)
        };
        let face = match stencil {
            Stencil::Off => op(vk::CompareOp::ALWAYS, vk::StencilOp::KEEP, 0),
            Stencil::Count => op(vk::CompareOp::ALWAYS, vk::StencilOp::INVERT, 0),
            Stencil::Cap => op(vk::CompareOp::EQUAL, vk::StencilOp::ZERO, 1),
        };
        let depth = vk::PipelineDepthStencilStateCreateInfo::default()
            .depth_test_enable(test)
            .depth_write_enable(write)
            .depth_compare_op(vk::CompareOp::LESS_OR_EQUAL)
            .stencil_test_enable(stencil != Stencil::Off)
            .front(face)
            .back(face);
        let info = vk::GraphicsPipelineCreateInfo::default()
            .stages(&stages)
            .vertex_input_state(vertex_input)
            .input_assembly_state(&assembly)
            .viewport_state(&viewport)
            .rasterization_state(&raster)
            .multisample_state(&multisample)
            .depth_stencil_state(&depth)
            .color_blend_state(&blend_state)
            .dynamic_state(&dynamic)
            .layout(layout)
            .render_pass(render_pass);
        // SAFETY: all referenced state lives until the call returns.
        let pipeline =
            unsafe { device.create_graphics_pipelines(vk::PipelineCache::null(), &[info], None) }
                .map_err(|(_, e)| e)?[0];
        out.push(pipeline);
    }
    // SAFETY: modules are no longer needed after pipeline creation.
    unsafe {
        device.destroy_shader_module(vs, None);
        device.destroy_shader_module(fs, None);
    }
    Ok(out)
}

unsafe fn create_pipelines(
    device: &ash::Device,
    render_pass: vk::RenderPass,
    pick_pass: vk::RenderPass,
    layout: vk::PipelineLayout,
    line_width: f32,
) -> Result<Pipelines, RenderError> {
    let attr = |location, format, offset| vk::VertexInputAttributeDescription {
        location,
        binding: 0,
        format,
        offset,
    };
    let scene_bindings = [vk::VertexInputBindingDescription {
        binding: 0,
        stride: 24,
        input_rate: vk::VertexInputRate::VERTEX,
    }];
    let scene_attrs = [
        attr(0, vk::Format::R32G32B32_SFLOAT, 0),
        attr(1, vk::Format::R32G32B32_SFLOAT, 12),
    ];
    let scene_input = vk::PipelineVertexInputStateCreateInfo::default()
        .vertex_binding_descriptions(&scene_bindings)
        .vertex_attribute_descriptions(&scene_attrs);
    let pick_bindings = [vk::VertexInputBindingDescription {
        binding: 0,
        stride: 16,
        input_rate: vk::VertexInputRate::VERTEX,
    }];
    let pick_attrs = [
        attr(0, vk::Format::R32G32B32_SFLOAT, 0),
        attr(1, vk::Format::R32_UINT, 12),
    ];
    let pick_input = vk::PipelineVertexInputStateCreateInfo::default()
        .vertex_binding_descriptions(&pick_bindings)
        .vertex_attribute_descriptions(&pick_attrs);
    let tri = vk::PrimitiveTopology::TRIANGLE_LIST;
    let line = vk::PrimitiveTopology::LINE_LIST;
    // SAFETY: valid device, passes and layout.
    let scene = unsafe {
        build_pipelines(
            device,
            render_pass,
            layout,
            line_width,
            VERT,
            FRAG,
            &scene_input,
            &[
                (tri, true, true, true, true, Stencil::Off),     // opaque
                (tri, true, false, true, true, Stencil::Off),    // translucent
                (line, true, false, false, true, Stencil::Off),  // lines
                (line, false, false, false, true, Stencil::Off), // overlay
                (tri, false, false, false, false, Stencil::Off), // background
                (tri, false, false, false, false, Stencil::Count), // stencil count
                (tri, true, true, false, false, Stencil::Cap),   // section cap
            ],
        )?
    };
    // SAFETY: as above.
    let pick = unsafe {
        build_pipelines(
            device,
            pick_pass,
            layout,
            1.0,
            PICK_VERT,
            PICK_FRAG,
            &pick_input,
            &[
                (tri, true, true, true, false, Stencil::Off),
                (line, true, true, false, false, Stencil::Off),
            ],
        )?
    };
    Ok(Pipelines {
        opaque: scene[0],
        translucent: scene[1],
        lines: scene[2],
        overlay: scene[3],
        background: scene[4],
        pick_tris: pick[0],
        pick_lines: pick[1],
        stencil: scene[5],
        cap: scene[6],
    })
}
