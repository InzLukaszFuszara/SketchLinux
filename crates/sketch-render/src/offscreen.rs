// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Off-screen Vulkan renderer: draws the 3D object with section display modes into an image
//! and reads it back as RGBA8 (shown in GTK through a memory texture — the CPU-copy path of
//! ROADMAP §4; dma-buf sharing comes later in M1).

use std::ffi::CStr;

use ash::vk;
use glam::{DVec3, Mat4};
use sketch_core::section::plane_section;
use sketch_core::{Camera, Slab, SlabMode, TriMesh};

use crate::RenderError;

/// Supersampling factor (rendered at `SS×` and box-filtered down).
const SS: u32 = 2;
const VERT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/scene.vert.spv"));
const FRAG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/scene.frag.spv"));

/// Section display mode (ROADMAP §3.15).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SectionMode {
    /// Normal rendering.
    #[default]
    Off,
    /// Inside highlighted, outside dimmed.
    Highlight,
    /// Outside translucent, inside highlighted.
    XRay,
    /// Everything above the slab hidden.
    Cut,
    /// Only the slab content visible.
    Slab,
}

impl SectionMode {
    /// All modes in UI order.
    pub const ALL: [SectionMode; 5] = [
        SectionMode::Off,
        SectionMode::Highlight,
        SectionMode::XRay,
        SectionMode::Cut,
        SectionMode::Slab,
    ];

    /// English name (message id) and API name.
    pub fn name(self) -> &'static str {
        match self {
            SectionMode::Off => "Off",
            SectionMode::Highlight => "Highlight",
            SectionMode::XRay => "X-ray",
            SectionMode::Cut => "Cut",
            SectionMode::Slab => "Slab",
        }
    }

    /// Parses an API name (case-insensitive).
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|m| m.name().eq_ignore_ascii_case(name))
    }

    fn index(self) -> f32 {
        self as u8 as f32
    }
}

/// Where an element lies relative to the slab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Region {
    /// `δ` above the upper bound.
    Above,
    /// Inside the slab.
    Inside,
    /// `δ` below the lower bound.
    Below,
}

/// How an element is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// Ordinary shading.
    Normal,
    /// Faded towards the background.
    Dimmed,
    /// See-through.
    Translucent,
    /// Accent colour, see-through highlight of its edges where applicable.
    Highlighted,
    /// Not drawn and not pickable.
    Hidden,
}

impl Style {
    /// API name.
    pub fn name(self) -> &'static str {
        match self {
            Style::Normal => "normal",
            Style::Dimmed => "dimmed",
            Style::Translucent => "translucent",
            Style::Highlighted => "highlighted",
            Style::Hidden => "hidden",
        }
    }
}

impl SectionMode {
    /// The table of ROADMAP §3.15; `shaders/scene.wgsl` implements the same table.
    pub fn style(self, region: Region) -> Style {
        use Region::*;
        match (self, region) {
            (SectionMode::Off, _) => Style::Normal,
            (_, Inside) => Style::Highlighted,
            (SectionMode::Highlight, _) => Style::Dimmed,
            (SectionMode::XRay, _) => Style::Translucent,
            (SectionMode::Cut, Above) => Style::Hidden,
            (SectionMode::Cut, Below) => Style::Normal,
            (SectionMode::Slab, _) => Style::Hidden,
        }
    }
}

/// What to draw.
pub struct Scene<'a> {
    /// The object.
    pub mesh: &'a TriMesh,
    /// The camera.
    pub camera: &'a Camera,
    /// Active section slab, if any.
    pub slab: Option<Slab>,
    /// Section display mode.
    pub mode: SectionMode,
    /// Floor grid and axes.
    pub grid: bool,
    /// Grid spacing in millimetres (10 mm metric, 25.4 mm US).
    pub grid_spacing: f64,
    /// Active sketch plane, drawn as its own grid unless it is the floor plan.
    pub plane: Option<sketch_core::Frame>,
}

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
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Vertex {
    pos: [f32; 3],
    normal: [f32; 3],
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
}

struct Target {
    width: u32,
    height: u32,
    color: Image,
    depth: Image,
    framebuffer: vk::Framebuffer,
    readback: Buffer,
}

#[derive(Clone, Copy)]
struct Pipelines {
    opaque: vk::Pipeline,
    translucent: vk::Pipeline,
    lines: vk::Pipeline,
    overlay: vk::Pipeline,
}

/// Off-screen renderer owning a Vulkan device.
pub struct OffscreenRenderer {
    _entry: ash::Entry,
    instance: ash::Instance,
    device: ash::Device,
    queue: vk::Queue,
    pool: vk::CommandPool,
    render_pass: vk::RenderPass,
    layout: vk::PipelineLayout,
    pipelines: Pipelines,
    memory: vk::PhysicalDeviceMemoryProperties,
    target: Option<Target>,
    /// Name of the Vulkan device in use.
    pub device_name: String,
}

const COLOR_FORMAT: vk::Format = vk::Format::R8G8B8A8_UNORM;
const DEPTH_FORMAT: vk::Format = vk::Format::D32_SFLOAT;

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
            let render_pass = create_render_pass(&device)?;
            let range = [vk::PushConstantRange::default()
                .stage_flags(vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT)
                .size(std::mem::size_of::<Push>() as u32)];
            let layout = device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default().push_constant_ranges(&range),
                None,
            )?;
            let line_width = if supported.wide_lines == vk::TRUE {
                2.5 * SS as f32 / 2.0
            } else {
                1.0
            };
            let pipelines = create_pipelines(&device, render_pass, layout, line_width)?;
            let memory = instance.get_physical_device_memory_properties(physical);
            Ok(Self {
                _entry: entry,
                instance,
                device,
                queue,
                pool,
                render_pass,
                layout,
                pipelines,
                memory,
                target: None,
                device_name,
            })
        }
    }

    /// Renders a scene at `width × height` and returns the pixels.
    pub fn render(
        &mut self,
        scene: &Scene<'_>,
        width: u32,
        height: u32,
    ) -> Result<RgbaImage, RenderError> {
        let (w, h) = (width.max(1) * SS, height.max(1) * SS);
        self.ensure_target(w, h)?;
        let target = self.target.as_ref().expect("target created");

        // Geometry: mesh vertices, then line vertices (grid, axes, section outlines).
        let normals = scene.mesh.vertex_normals();
        let mut vertices: Vec<Vertex> = scene
            .mesh
            .positions
            .iter()
            .zip(&normals)
            .map(|(p, n)| Vertex {
                pos: p.as_vec3().to_array(),
                normal: n.as_vec3().to_array(),
            })
            .collect();
        let tri_indices: Vec<u32> = scene.mesh.triangles.iter().flatten().copied().collect();
        let edge_indices: Vec<u32> = scene.mesh.edges.iter().flatten().copied().collect();
        let mut line_groups: Vec<(u32, u32, [f32; 4], bool)> = Vec::new(); // first, count, colour, overlay
        let mut push_lines =
            |verts: &mut Vec<Vertex>, pts: &[DVec3], colour: [f32; 4], overlay: bool| {
                let first = verts.len() as u32;
                verts.extend(pts.iter().map(|p| Vertex {
                    pos: p.as_vec3().to_array(),
                    normal: [0.0, 0.0, 1.0],
                }));
                line_groups.push((first, pts.len() as u32, colour, overlay));
            };
        let (centre, radius) = scene.mesh.bounding_sphere();
        let spacing = if scene.grid_spacing > 0.0 {
            scene.grid_spacing
        } else {
            10.0
        };
        if scene.grid {
            let extent = ((radius * 1.6 / spacing).ceil() * spacing).max(5.0 * spacing);
            let mut grid = Vec::new();
            let mut v = -extent;
            while v <= extent + 1e-9 {
                if v.abs() > 1e-9 {
                    grid.extend([DVec3::new(v, -extent, 0.0), DVec3::new(v, extent, 0.0)]);
                    grid.extend([DVec3::new(-extent, v, 0.0), DVec3::new(extent, v, 0.0)]);
                }
                v += spacing;
            }
            push_lines(&mut vertices, &grid, [0.80, 0.80, 0.82, 1.0], false);
            let axes = [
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
            ];
            for (pts, colour) in axes {
                push_lines(&mut vertices, &pts, colour, false);
            }
        }
        if let Some(frame) = scene.plane.filter(|f| f.n.dot(DVec3::Z) < 1.0 - 1e-12) {
            // Active sketch plane: its own grid in the plane frame (u, w) plus a border.
            let extent = ((radius * 1.2 / spacing).ceil() * spacing).max(5.0 * spacing);
            let mut lines = Vec::new();
            let mut v = -extent;
            while v <= extent + 1e-9 {
                lines.extend([
                    frame.to_world(DVec3::new(v, -extent, 0.0)),
                    frame.to_world(DVec3::new(v, extent, 0.0)),
                ]);
                lines.extend([
                    frame.to_world(DVec3::new(-extent, v, 0.0)),
                    frame.to_world(DVec3::new(extent, v, 0.0)),
                ]);
                v += spacing;
            }
            push_lines(&mut vertices, &lines, [0.21, 0.52, 0.89, 0.35], false);
            let corners = [
                (-1.0, -1.0),
                (1.0, -1.0),
                (1.0, 1.0),
                (-1.0, 1.0),
                (-1.0, -1.0),
            ]
            .map(|(a, b)| frame.to_world(DVec3::new(a * extent, b * extent, 0.0)));
            let border: Vec<DVec3> = corners.windows(2).flat_map(|w| [w[0], w[1]]).collect();
            push_lines(&mut vertices, &border, [0.11, 0.44, 0.85, 0.9], false);
        }
        let (plane, slab_bounds, has_slab) = match scene.slab {
            Some(slab) if scene.mode != SectionMode::Off => {
                let n = slab.frame.n;
                let offset = n.dot(slab.frame.origin);
                let (lo, hi) = match slab.mode {
                    SlabMode::Centred => (-slab.depth / 2.0, slab.depth / 2.0),
                    SlabMode::InFront => (0.0, slab.depth),
                };
                for o in [offset + lo, offset + hi] {
                    for poly in plane_section(scene.mesh, n, o) {
                        let seg: Vec<DVec3> = poly.windows(2).flat_map(|w| [w[0], w[1]]).collect();
                        push_lines(&mut vertices, &seg, [0.60, 0.22, 0.0, 1.0], true);
                    }
                }
                (
                    [n.x as f32, n.y as f32, n.z as f32, offset as f32],
                    [lo as f32, hi as f32],
                    1.0,
                )
            }
            _ => ([0.0, 0.0, 1.0, 0.0], [0.0, 0.0], 0.0),
        };

        let aspect = f64::from(w) / f64::from(h);
        let mvp: Mat4 =
            (scene.camera.projection_matrix(aspect) * scene.camera.view_matrix()).as_mat4();
        let (_, _, back) = scene.camera.axes();
        let light = (back + DVec3::new(0.2, 0.1, 0.5)).normalize().as_vec3();
        let push = |pass: f32, colour: [f32; 4]| Push {
            mvp: mvp.to_cols_array(),
            plane,
            slab: [slab_bounds[0], slab_bounds[1], scene.mode.index(), pass],
            light: [light.x, light.y, light.z, has_slab],
            color: colour,
        };
        let _ = centre;

        // SAFETY: buffers are created, used and destroyed within this call; the device waits
        // for the fence before reading back or freeing anything.
        unsafe {
            let vbuf = self.upload(&vertices, vk::BufferUsageFlags::VERTEX_BUFFER)?;
            let tbuf = self.upload(
                &tri_indices
                    .iter()
                    .chain(&[0])
                    .copied()
                    .collect::<Vec<u32>>(),
                vk::BufferUsageFlags::INDEX_BUFFER,
            )?;
            let ebuf = self.upload(
                &edge_indices
                    .iter()
                    .chain(&[0])
                    .copied()
                    .collect::<Vec<u32>>(),
                vk::BufferUsageFlags::INDEX_BUFFER,
            )?;
            let d = &self.device;
            let cmd = d.allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(self.pool)
                    .command_buffer_count(1),
            )?[0];
            d.begin_command_buffer(
                cmd,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )?;
            let clear = [
                vk::ClearValue {
                    color: vk::ClearColorValue {
                        float32: [0.965, 0.961, 0.957, 1.0],
                    },
                },
                vk::ClearValue {
                    depth_stencil: vk::ClearDepthStencilValue {
                        depth: 1.0,
                        stencil: 0,
                    },
                },
            ];
            let area = vk::Rect2D {
                offset: vk::Offset2D::default(),
                extent: vk::Extent2D {
                    width: w,
                    height: h,
                },
            };
            d.cmd_begin_render_pass(
                cmd,
                &vk::RenderPassBeginInfo::default()
                    .render_pass(self.render_pass)
                    .framebuffer(target.framebuffer)
                    .render_area(area)
                    .clear_values(&clear),
                vk::SubpassContents::INLINE,
            );
            d.cmd_set_viewport(
                cmd,
                0,
                &[vk::Viewport {
                    x: 0.0,
                    y: 0.0,
                    width: w as f32,
                    height: h as f32,
                    min_depth: 0.0,
                    max_depth: 1.0,
                }],
            );
            d.cmd_set_scissor(cmd, 0, &[area]);
            d.cmd_bind_vertex_buffers(cmd, 0, &[vbuf.buffer], &[0]);
            let stages = vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT;
            let push_bytes = |p: &Push| {
                std::slice::from_raw_parts(
                    (p as *const Push).cast::<u8>(),
                    std::mem::size_of::<Push>(),
                )
            };

            // 1. grid and axes (depth tested)
            d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, self.pipelines.lines);
            for (first, count, colour, overlay) in &line_groups {
                if !overlay {
                    d.cmd_push_constants(
                        cmd,
                        self.layout,
                        stages,
                        0,
                        push_bytes(&push(4.0, *colour)),
                    );
                    d.cmd_draw(cmd, *count, 1, *first, 0);
                }
            }
            // 2. opaque surfaces
            d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, self.pipelines.opaque);
            d.cmd_bind_index_buffer(cmd, tbuf.buffer, 0, vk::IndexType::UINT32);
            d.cmd_push_constants(
                cmd,
                self.layout,
                stages,
                0,
                push_bytes(&push(0.0, [0.0; 4])),
            );
            d.cmd_draw_indexed(cmd, tri_indices.len() as u32, 1, 0, 0, 0);
            // 3. woven edges
            d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, self.pipelines.lines);
            d.cmd_bind_index_buffer(cmd, ebuf.buffer, 0, vk::IndexType::UINT32);
            d.cmd_push_constants(
                cmd,
                self.layout,
                stages,
                0,
                push_bytes(&push(2.0, [0.0; 4])),
            );
            d.cmd_draw_indexed(cmd, edge_indices.len() as u32, 1, 0, 0, 0);
            // 4. X-ray: translucent outside
            if scene.mode == SectionMode::XRay {
                d.cmd_bind_pipeline(
                    cmd,
                    vk::PipelineBindPoint::GRAPHICS,
                    self.pipelines.translucent,
                );
                d.cmd_bind_index_buffer(cmd, tbuf.buffer, 0, vk::IndexType::UINT32);
                d.cmd_push_constants(
                    cmd,
                    self.layout,
                    stages,
                    0,
                    push_bytes(&push(1.0, [0.0; 4])),
                );
                d.cmd_draw_indexed(cmd, tri_indices.len() as u32, 1, 0, 0, 0);
            }
            // 5. see-through highlight of the inside and section outlines
            if matches!(
                scene.mode,
                SectionMode::Highlight | SectionMode::XRay | SectionMode::Cut | SectionMode::Slab
            ) {
                d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, self.pipelines.overlay);
                if matches!(scene.mode, SectionMode::Highlight | SectionMode::XRay) {
                    d.cmd_bind_index_buffer(cmd, ebuf.buffer, 0, vk::IndexType::UINT32);
                    d.cmd_push_constants(
                        cmd,
                        self.layout,
                        stages,
                        0,
                        push_bytes(&push(3.0, [0.0; 4])),
                    );
                    d.cmd_draw_indexed(cmd, edge_indices.len() as u32, 1, 0, 0, 0);
                }
                for (first, count, colour, overlay) in &line_groups {
                    if *overlay {
                        d.cmd_push_constants(
                            cmd,
                            self.layout,
                            stages,
                            0,
                            push_bytes(&push(4.0, *colour)),
                        );
                        d.cmd_draw(cmd, *count, 1, *first, 0);
                    }
                }
            }
            d.cmd_end_render_pass(cmd);
            let region = vk::BufferImageCopy::default()
                .image_subresource(
                    vk::ImageSubresourceLayers::default()
                        .aspect_mask(vk::ImageAspectFlags::COLOR)
                        .layer_count(1),
                )
                .image_extent(vk::Extent3D {
                    width: w,
                    height: h,
                    depth: 1,
                });
            d.cmd_copy_image_to_buffer(
                cmd,
                target.color.image,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                target.readback.buffer,
                &[region],
            );
            d.end_command_buffer(cmd)?;
            let fence = d.create_fence(&vk::FenceCreateInfo::default(), None)?;
            let cmds = [cmd];
            d.queue_submit(
                self.queue,
                &[vk::SubmitInfo::default().command_buffers(&cmds)],
                fence,
            )?;
            d.wait_for_fences(&[fence], true, u64::MAX)?;
            d.destroy_fence(fence, None);
            d.free_command_buffers(self.pool, &cmds);
            for b in [vbuf, tbuf, ebuf] {
                self.free_buffer(b);
            }
            let size = (w * h * 4) as usize;
            let ptr = d.map_memory(
                target.readback.memory,
                0,
                size as u64,
                vk::MemoryMapFlags::empty(),
            )?;
            let raw = std::slice::from_raw_parts(ptr.cast::<u8>(), size);
            let pixels = downsample(raw, w, h, SS);
            d.unmap_memory(target.readback.memory);
            Ok(RgbaImage {
                width: w / SS,
                height: h / SS,
                pixels,
            })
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
            Ok(Buffer { buffer, memory })
        }
    }

    unsafe fn free_buffer(&self, b: Buffer) {
        // SAFETY: the buffer is no longer used by the GPU (fence waited).
        unsafe {
            self.device.destroy_buffer(b.buffer, None);
            self.device.free_memory(b.memory, None);
        }
    }

    unsafe fn allocate(
        &self,
        req: vk::MemoryRequirements,
        props: vk::MemoryPropertyFlags,
    ) -> Result<vk::DeviceMemory, RenderError> {
        let index = (0..self.memory.memory_type_count)
            .find(|i| {
                req.memory_type_bits & (1 << i) != 0
                    && self.memory.memory_types[*i as usize]
                        .property_flags
                        .contains(props)
            })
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
                DEPTH_FORMAT,
                vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
                vk::ImageAspectFlags::DEPTH,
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
            let readback = self.create_buffer(
                u64::from(w) * u64::from(h) * 4,
                vk::BufferUsageFlags::TRANSFER_DST,
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            )?;
            self.target = Some(Target {
                width: w,
                height: h,
                color,
                depth,
                framebuffer,
                readback,
            });
        }
        Ok(())
    }

    unsafe fn destroy_target(&self, t: Target) {
        // SAFETY: the target is idle.
        unsafe {
            self.device.destroy_framebuffer(t.framebuffer, None);
            for img in [t.color, t.depth] {
                self.device.destroy_image_view(img.view, None);
                self.device.destroy_image(img.image, None);
                self.device.free_memory(img.memory, None);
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
            let p = self.pipelines;
            for pipeline in [p.opaque, p.translucent, p.lines, p.overlay] {
                self.device.destroy_pipeline(pipeline, None);
            }
            self.device.destroy_pipeline_layout(self.layout, None);
            self.device.destroy_render_pass(self.render_pass, None);
            self.device.destroy_command_pool(self.pool, None);
            self.device.destroy_device(None);
            self.instance.destroy_instance(None);
        }
    }
}

fn downsample(raw: &[u8], w: u32, h: u32, ss: u32) -> Vec<u8> {
    let (ow, oh) = (w / ss, h / ss);
    let mut out = vec![0u8; (ow * oh * 4) as usize];
    for y in 0..oh {
        for x in 0..ow {
            for c in 0..4 {
                let mut sum = 0u32;
                for dy in 0..ss {
                    for dx in 0..ss {
                        sum += u32::from(raw[(((y * ss + dy) * w + x * ss + dx) * 4 + c) as usize]);
                    }
                }
                out[((y * ow + x) * 4 + c) as usize] = (sum / (ss * ss)) as u8;
            }
        }
    }
    out
}

unsafe fn create_render_pass(device: &ash::Device) -> Result<vk::RenderPass, RenderError> {
    let attachments = [
        vk::AttachmentDescription::default()
            .format(COLOR_FORMAT)
            .samples(vk::SampleCountFlags::TYPE_1)
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .store_op(vk::AttachmentStoreOp::STORE)
            .initial_layout(vk::ImageLayout::UNDEFINED)
            .final_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL),
        vk::AttachmentDescription::default()
            .format(DEPTH_FORMAT)
            .samples(vk::SampleCountFlags::TYPE_1)
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .store_op(vk::AttachmentStoreOp::DONT_CARE)
            .initial_layout(vk::ImageLayout::UNDEFINED)
            .final_layout(vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL),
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
        .src_stage_mask(vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT)
        .dst_stage_mask(vk::PipelineStageFlags::TRANSFER)
        .src_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE)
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

unsafe fn create_pipelines(
    device: &ash::Device,
    render_pass: vk::RenderPass,
    layout: vk::PipelineLayout,
    line_width: f32,
) -> Result<Pipelines, RenderError> {
    let words = |bytes: &[u8]| -> Vec<u32> {
        bytes
            .chunks_exact(4)
            .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect()
    };
    let (vcode, fcode) = (words(VERT), words(FRAG));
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
    let bindings = [vk::VertexInputBindingDescription {
        binding: 0,
        stride: 24,
        input_rate: vk::VertexInputRate::VERTEX,
    }];
    let attrs = [
        vk::VertexInputAttributeDescription {
            location: 0,
            binding: 0,
            format: vk::Format::R32G32B32_SFLOAT,
            offset: 0,
        },
        vk::VertexInputAttributeDescription {
            location: 1,
            binding: 0,
            format: vk::Format::R32G32B32_SFLOAT,
            offset: 12,
        },
    ];
    let vertex_input = vk::PipelineVertexInputStateCreateInfo::default()
        .vertex_binding_descriptions(&bindings)
        .vertex_attribute_descriptions(&attrs);
    let viewport = vk::PipelineViewportStateCreateInfo::default()
        .viewport_count(1)
        .scissor_count(1);
    let dynamic = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
    let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dynamic);
    let multisample = vk::PipelineMultisampleStateCreateInfo::default()
        .rasterization_samples(vk::SampleCountFlags::TYPE_1);
    let blend_on = [vk::PipelineColorBlendAttachmentState::default()
        .blend_enable(true)
        .src_color_blend_factor(vk::BlendFactor::SRC_ALPHA)
        .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
        .color_blend_op(vk::BlendOp::ADD)
        .src_alpha_blend_factor(vk::BlendFactor::ONE)
        .dst_alpha_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
        .alpha_blend_op(vk::BlendOp::ADD)
        .color_write_mask(vk::ColorComponentFlags::RGBA)];
    let blend_on = vk::PipelineColorBlendStateCreateInfo::default().attachments(&blend_on);

    // (topology, depth test, depth write, depth bias)
    let configs = [
        (vk::PrimitiveTopology::TRIANGLE_LIST, true, true, true),
        (vk::PrimitiveTopology::TRIANGLE_LIST, true, false, true),
        (vk::PrimitiveTopology::LINE_LIST, true, false, false),
        (vk::PrimitiveTopology::LINE_LIST, false, false, false),
    ];
    let mut out = Vec::new();
    for (topology, test, write, bias) in configs {
        let assembly = vk::PipelineInputAssemblyStateCreateInfo::default().topology(topology);
        let raster = vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(vk::PolygonMode::FILL)
            .cull_mode(vk::CullModeFlags::NONE)
            .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
            .line_width(line_width)
            .depth_bias_enable(bias)
            .depth_bias_constant_factor(1.0)
            .depth_bias_slope_factor(1.0);
        let depth = vk::PipelineDepthStencilStateCreateInfo::default()
            .depth_test_enable(test)
            .depth_write_enable(write)
            .depth_compare_op(vk::CompareOp::LESS_OR_EQUAL);
        let info = vk::GraphicsPipelineCreateInfo::default()
            .stages(&stages)
            .vertex_input_state(&vertex_input)
            .input_assembly_state(&assembly)
            .viewport_state(&viewport)
            .rasterization_state(&raster)
            .multisample_state(&multisample)
            .depth_stencil_state(&depth)
            .color_blend_state(&blend_on)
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
    Ok(Pipelines {
        opaque: out[0],
        translucent: out[1],
        lines: out[2],
        overlay: out[3],
    })
}
