// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Section rendering beyond the scene pass (ROADMAP §3.15, §7 M3.6): weighted blended
//! order-independent transparency for the X-ray mode and the section outline computed on the
//! GPU.
//!
//! X-ray splits the scene pass in three: the opaque part (`keep_pass`), the see-through
//! surfaces accumulated into two extra images (`oit_pass`), and a composite of those images
//! followed by the overlays (`after_pass`). `keep_pass` and `after_pass` are compatible with the
//! scene pass, so they use its pipelines and framebuffer.

use ash::vk;
use glam::Vec3;

use super::{Buffer, OffscreenRenderer, spirv};
use crate::RenderError;

const OIT_VERT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/scene.vert.spv"));
const OIT_FRAG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/scene.oit.frag.spv"));
const COMPOSITE_VERT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/composite.vert.spv"));
const COMPOSITE_FRAG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/composite.frag.spv"));
const OUTLINE_COMP: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/outline.comp.spv"));

/// Accumulated colour × weight (RGBA16F) of the see-through surfaces.
pub(super) const ACCUM_FORMAT: vk::Format = vk::Format::R16G16B16A16_SFLOAT;
/// Revealage: the product of (1 − α) of the see-through surfaces.
pub(super) const REVEAL_FORMAT: vk::Format = vk::Format::R8_UNORM;

/// The most outline vertices kept per frame (two per segment, both planes together).
const MAX_OUTLINE_VERTICES: u32 = 1 << 18;

/// Push constants of the outline compute shader.
#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct OutlineParams {
    pub plane0: [f32; 4],
    pub plane1: [f32; 4],
    pub counts: [u32; 4],
}

/// Pipelines, passes and buffers for X-ray transparency and the GPU outline.
pub(super) struct SectionPasses {
    pub keep_pass: vk::RenderPass,
    pub oit_pass: vk::RenderPass,
    pub after_pass: vk::RenderPass,
    pub oit: vk::Pipeline,
    pub composite: vk::Pipeline,
    composite_layout: vk::PipelineLayout,
    composite_set_layout: vk::DescriptorSetLayout,
    pub composite_set: vk::DescriptorSet,
    pub outline: vk::Pipeline,
    pub outline_layout: vk::PipelineLayout,
    outline_set_layout: vk::DescriptorSetLayout,
    pub outline_set: vk::DescriptorSet,
    pool: vk::DescriptorPool,
    /// Outline vertices (scene vertex layout) and the indirect draw command counting them.
    pub segments: Option<(Buffer, Buffer)>,
    /// Mesh revision the outline descriptor set points at.
    pub bound_revision: Option<u64>,
}

impl SectionPasses {
    /// Creates the passes and pipelines.
    ///
    /// # Safety
    /// `device` must be valid; `scene_layout` is the scene pass's pipeline layout.
    pub unsafe fn new(
        device: &ash::Device,
        color_format: vk::Format,
        depth_format: vk::Format,
        scene_pass: vk::RenderPass,
        scene_layout: vk::PipelineLayout,
    ) -> Result<Self, RenderError> {
        // SAFETY: all objects are created on `device` and destroyed in `destroy`.
        unsafe {
            let keep_pass = scene_pass_variant(device, color_format, depth_format, false)?;
            let after_pass = scene_pass_variant(device, color_format, depth_format, true)?;
            let oit_pass = create_oit_pass(device, depth_format)?;

            let sampled = |binding| {
                vk::DescriptorSetLayoutBinding::default()
                    .binding(binding)
                    .descriptor_type(vk::DescriptorType::SAMPLED_IMAGE)
                    .descriptor_count(1)
                    .stage_flags(vk::ShaderStageFlags::FRAGMENT)
            };
            let composite_set_layout = device.create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default().bindings(&[sampled(0), sampled(1)]),
                None,
            )?;
            let storage = |binding| {
                vk::DescriptorSetLayoutBinding::default()
                    .binding(binding)
                    .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                    .descriptor_count(1)
                    .stage_flags(vk::ShaderStageFlags::COMPUTE)
            };
            let outline_set_layout = device.create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default().bindings(&[
                    storage(0),
                    storage(1),
                    storage(2),
                    storage(3),
                ]),
                None,
            )?;
            let sizes = [
                vk::DescriptorPoolSize {
                    ty: vk::DescriptorType::SAMPLED_IMAGE,
                    descriptor_count: 2,
                },
                vk::DescriptorPoolSize {
                    ty: vk::DescriptorType::STORAGE_BUFFER,
                    descriptor_count: 4,
                },
            ];
            let pool = device.create_descriptor_pool(
                &vk::DescriptorPoolCreateInfo::default()
                    .max_sets(2)
                    .pool_sizes(&sizes),
                None,
            )?;
            let sets = device.allocate_descriptor_sets(
                &vk::DescriptorSetAllocateInfo::default()
                    .descriptor_pool(pool)
                    .set_layouts(&[composite_set_layout, outline_set_layout]),
            )?;
            let composite_layout = device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default().set_layouts(&[composite_set_layout]),
                None,
            )?;
            let range = [vk::PushConstantRange::default()
                .stage_flags(vk::ShaderStageFlags::COMPUTE)
                .size(std::mem::size_of::<OutlineParams>() as u32)];
            let outline_layout = device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default()
                    .set_layouts(&[outline_set_layout])
                    .push_constant_ranges(&range),
                None,
            )?;

            let oit = graphics_pipeline(
                device,
                oit_pass,
                scene_layout,
                OIT_VERT,
                OIT_FRAG,
                true,
                &[
                    blend(vk::BlendFactor::ONE, vk::BlendFactor::ONE),
                    blend(vk::BlendFactor::ZERO, vk::BlendFactor::ONE_MINUS_SRC_COLOR),
                ],
            )?;
            let composite = graphics_pipeline(
                device,
                scene_pass,
                composite_layout,
                COMPOSITE_VERT,
                COMPOSITE_FRAG,
                false,
                &[blend(
                    vk::BlendFactor::SRC_ALPHA,
                    vk::BlendFactor::ONE_MINUS_SRC_ALPHA,
                )],
            )?;
            let code = spirv(OUTLINE_COMP);
            let module = device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&code), None)?;
            let outline = device
                .create_compute_pipelines(
                    vk::PipelineCache::null(),
                    &[vk::ComputePipelineCreateInfo::default()
                        .stage(
                            vk::PipelineShaderStageCreateInfo::default()
                                .stage(vk::ShaderStageFlags::COMPUTE)
                                .module(module)
                                .name(c"cs_main"),
                        )
                        .layout(outline_layout)],
                    None,
                )
                .map_err(|(_, e)| e)?[0];
            device.destroy_shader_module(module, None);
            Ok(Self {
                keep_pass,
                oit_pass,
                after_pass,
                oit,
                composite,
                composite_layout,
                composite_set_layout,
                composite_set: sets[0],
                outline,
                outline_layout,
                outline_set_layout,
                outline_set: sets[1],
                pool,
                segments: None,
                bound_revision: None,
            })
        }
    }

    /// The composite pipeline's layout (for binding its descriptor set).
    pub fn composite_layout(&self) -> vk::PipelineLayout {
        self.composite_layout
    }

    /// Destroys everything but the segment buffers (freed by the renderer).
    ///
    /// # Safety
    /// The device must be idle.
    pub unsafe fn destroy(&self, device: &ash::Device) {
        // SAFETY: the device is idle.
        unsafe {
            for p in [self.oit, self.composite, self.outline] {
                device.destroy_pipeline(p, None);
            }
            device.destroy_pipeline_layout(self.composite_layout, None);
            device.destroy_pipeline_layout(self.outline_layout, None);
            device.destroy_descriptor_pool(self.pool, None);
            device.destroy_descriptor_set_layout(self.composite_set_layout, None);
            device.destroy_descriptor_set_layout(self.outline_set_layout, None);
            for p in [self.keep_pass, self.oit_pass, self.after_pass] {
                device.destroy_render_pass(p, None);
            }
        }
    }
}

impl OffscreenRenderer {
    /// Points the composite descriptor set at the target's accumulation images.
    pub(super) fn bind_oit_images(&self, accum: vk::ImageView, reveal: vk::ImageView) {
        let info = |view| {
            [vk::DescriptorImageInfo::default()
                .image_view(view)
                .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)]
        };
        let (a, r) = (info(accum), info(reveal));
        let s = &self.section;
        let writes = [
            vk::WriteDescriptorSet::default()
                .dst_set(s.composite_set)
                .dst_binding(0)
                .descriptor_type(vk::DescriptorType::SAMPLED_IMAGE)
                .image_info(&a),
            vk::WriteDescriptorSet::default()
                .dst_set(s.composite_set)
                .dst_binding(1)
                .descriptor_type(vk::DescriptorType::SAMPLED_IMAGE)
                .image_info(&r),
        ];
        // SAFETY: the set is not in use (every submission waits for its fence).
        unsafe { self.device.update_descriptor_sets(&writes, &[]) };
    }

    /// Records the outline compute pass for the uploaded mesh and up to two planes
    /// (`normal`, `offset`); the result is drawn with [`Self::segments`] and
    /// `cmd_draw_indirect`, or read back with [`Self::read_segments`].
    ///
    /// # Safety
    /// `cmd` is recording outside a render pass; the mesh is uploaded.
    pub(super) unsafe fn record_outline(
        &mut self,
        cmd: vk::CommandBuffer,
        planes: &[(Vec3, f32)],
    ) -> Result<(), RenderError> {
        let mesh = self.mesh.as_ref().expect("mesh uploaded");
        let tri_count = mesh.tri_count / 3;
        let revision = mesh.revision;
        // SAFETY: buffers are idle between submissions; the command buffer is recording.
        unsafe {
            if self.section.segments.is_none() {
                let segments = self.create_buffer(
                    u64::from(MAX_OUTLINE_VERTICES) * 24,
                    vk::BufferUsageFlags::STORAGE_BUFFER | vk::BufferUsageFlags::VERTEX_BUFFER,
                    vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
                )?;
                let indirect = self.create_buffer(
                    16,
                    vk::BufferUsageFlags::STORAGE_BUFFER
                        | vk::BufferUsageFlags::INDIRECT_BUFFER
                        | vk::BufferUsageFlags::TRANSFER_DST,
                    vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
                )?;
                self.section.segments = Some((segments, indirect));
                self.section.bound_revision = None;
            }
            let mesh = self.mesh.as_ref().expect("mesh uploaded");
            let (segments, indirect) = self.section.segments.as_ref().expect("created");
            if self.section.bound_revision != Some(revision) || revision == 0 {
                let info = |b: &Buffer| {
                    [vk::DescriptorBufferInfo::default()
                        .buffer(b.buffer)
                        .range(vk::WHOLE_SIZE)]
                };
                let infos = [
                    info(&mesh.vertices),
                    info(&mesh.triangles),
                    info(segments),
                    info(indirect),
                ];
                let writes: Vec<_> = infos
                    .iter()
                    .enumerate()
                    .map(|(i, b)| {
                        vk::WriteDescriptorSet::default()
                            .dst_set(self.section.outline_set)
                            .dst_binding(i as u32)
                            .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                            .buffer_info(b)
                    })
                    .collect();
                self.device.update_descriptor_sets(&writes, &[]);
                self.section.bound_revision = Some(revision);
            }
            let d = &self.device;
            // vertex_count = 0, instance_count = 1, first_vertex = 0, first_instance = 0
            d.cmd_update_buffer(cmd, indirect.buffer, 0, bytemuck_u32(&[0, 1, 0, 0]));
            d.cmd_pipeline_barrier(
                cmd,
                vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::COMPUTE_SHADER,
                vk::DependencyFlags::empty(),
                &[vk::MemoryBarrier::default()
                    .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                    .dst_access_mask(vk::AccessFlags::SHADER_READ | vk::AccessFlags::SHADER_WRITE)],
                &[],
                &[],
            );
            let plane = |i: usize| planes.get(i).map_or([0.0; 4], |(n, o)| [n.x, n.y, n.z, *o]);
            let params = OutlineParams {
                plane0: plane(0),
                plane1: plane(1),
                counts: [
                    tri_count,
                    MAX_OUTLINE_VERTICES,
                    planes.len().min(2) as u32,
                    0,
                ],
            };
            d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::COMPUTE, self.section.outline);
            d.cmd_bind_descriptor_sets(
                cmd,
                vk::PipelineBindPoint::COMPUTE,
                self.section.outline_layout,
                0,
                &[self.section.outline_set],
                &[],
            );
            d.cmd_push_constants(
                cmd,
                self.section.outline_layout,
                vk::ShaderStageFlags::COMPUTE,
                0,
                std::slice::from_raw_parts(
                    (&raw const params).cast::<u8>(),
                    std::mem::size_of::<OutlineParams>(),
                ),
            );
            d.cmd_dispatch(cmd, tri_count.div_ceil(64).max(1), 1, 1);
            d.cmd_pipeline_barrier(
                cmd,
                vk::PipelineStageFlags::COMPUTE_SHADER,
                vk::PipelineStageFlags::DRAW_INDIRECT
                    | vk::PipelineStageFlags::VERTEX_INPUT
                    | vk::PipelineStageFlags::HOST,
                vk::DependencyFlags::empty(),
                &[vk::MemoryBarrier::default()
                    .src_access_mask(vk::AccessFlags::SHADER_WRITE)
                    .dst_access_mask(
                        vk::AccessFlags::INDIRECT_COMMAND_READ
                            | vk::AccessFlags::VERTEX_ATTRIBUTE_READ
                            | vk::AccessFlags::HOST_READ,
                    )],
                &[],
                &[],
            );
        }
        Ok(())
    }

    /// The outline segments of the last compute pass (pairs of world points).
    pub(super) fn read_segments(&self) -> Result<Vec<[Vec3; 2]>, RenderError> {
        let Some((segments, indirect)) = self.section.segments.as_ref() else {
            return Ok(Vec::new());
        };
        // SAFETY: the last submission has completed; both buffers are host-visible.
        unsafe {
            let d = &self.device;
            let ptr = d.map_memory(indirect.memory, 0, 16, vk::MemoryMapFlags::empty())?;
            let count = (*ptr.cast::<u32>()).min(MAX_OUTLINE_VERTICES) as usize;
            d.unmap_memory(indirect.memory);
            if count == 0 {
                return Ok(Vec::new());
            }
            let size = (count * 24) as u64;
            let ptr = d.map_memory(segments.memory, 0, size, vk::MemoryMapFlags::empty())?;
            let floats = std::slice::from_raw_parts(ptr.cast::<f32>(), count * 6);
            let out = floats
                .chunks_exact(12)
                .map(|c| [Vec3::new(c[0], c[1], c[2]), Vec3::new(c[6], c[7], c[8])])
                .collect();
            d.unmap_memory(segments.memory);
            Ok(out)
        }
    }
}

fn bytemuck_u32(v: &[u32; 4]) -> &[u8] {
    // SAFETY: u32 has no padding; the slice covers exactly the array.
    unsafe { std::slice::from_raw_parts(v.as_ptr().cast::<u8>(), 16) }
}

fn blend(src: vk::BlendFactor, dst: vk::BlendFactor) -> vk::PipelineColorBlendAttachmentState {
    vk::PipelineColorBlendAttachmentState::default()
        .blend_enable(true)
        .src_color_blend_factor(src)
        .dst_color_blend_factor(dst)
        .color_blend_op(vk::BlendOp::ADD)
        .src_alpha_blend_factor(src)
        .dst_alpha_blend_factor(dst)
        .alpha_blend_op(vk::BlendOp::ADD)
        .color_write_mask(vk::ColorComponentFlags::RGBA)
}

/// A triangle pipeline: the scene's vertex layout (`scene_input`) or none (full-screen).
unsafe fn graphics_pipeline(
    device: &ash::Device,
    pass: vk::RenderPass,
    layout: vk::PipelineLayout,
    vert: &[u8],
    frag: &[u8],
    scene_input: bool,
    blends: &[vk::PipelineColorBlendAttachmentState],
) -> Result<vk::Pipeline, RenderError> {
    let (vcode, fcode) = (spirv(vert), spirv(frag));
    // SAFETY: SPIR-V produced and validated by naga at build time; state lives for the call.
    unsafe {
        let vs = device
            .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&vcode), None)?;
        let fs = device
            .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&fcode), None)?;
        let stages = [
            vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::VERTEX)
                .module(vs)
                .name(c"vs_main"),
            vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::FRAGMENT)
                .module(fs)
                .name(if scene_input { c"fs_oit" } else { c"fs_main" }),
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
        let input = if scene_input {
            vk::PipelineVertexInputStateCreateInfo::default()
                .vertex_binding_descriptions(&bindings)
                .vertex_attribute_descriptions(&attrs)
        } else {
            vk::PipelineVertexInputStateCreateInfo::default()
        };
        let assembly = vk::PipelineInputAssemblyStateCreateInfo::default()
            .topology(vk::PrimitiveTopology::TRIANGLE_LIST);
        let viewport = vk::PipelineViewportStateCreateInfo::default()
            .viewport_count(1)
            .scissor_count(1);
        let raster = vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(vk::PolygonMode::FILL)
            .cull_mode(vk::CullModeFlags::NONE)
            .line_width(1.0);
        let multisample = vk::PipelineMultisampleStateCreateInfo::default()
            .rasterization_samples(vk::SampleCountFlags::TYPE_1);
        let depth = vk::PipelineDepthStencilStateCreateInfo::default()
            .depth_test_enable(scene_input)
            .depth_write_enable(false)
            .depth_compare_op(vk::CompareOp::LESS_OR_EQUAL);
        let blend_state = vk::PipelineColorBlendStateCreateInfo::default().attachments(blends);
        let dynamic = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
        let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dynamic);
        let info = vk::GraphicsPipelineCreateInfo::default()
            .stages(&stages)
            .vertex_input_state(&input)
            .input_assembly_state(&assembly)
            .viewport_state(&viewport)
            .rasterization_state(&raster)
            .multisample_state(&multisample)
            .depth_stencil_state(&depth)
            .color_blend_state(&blend_state)
            .dynamic_state(&dynamic)
            .layout(layout)
            .render_pass(pass);
        let pipeline = device
            .create_graphics_pipelines(vk::PipelineCache::null(), &[info], None)
            .map_err(|(_, e)| e)?[0];
        device.destroy_shader_module(vs, None);
        device.destroy_shader_module(fs, None);
        Ok(pipeline)
    }
}

/// The scene pass split for X-ray: `after == false` clears and keeps the attachments for the
/// later passes; `after == true` loads them, finishes the frame and leaves the colour image
/// ready for the blit.
unsafe fn scene_pass_variant(
    device: &ash::Device,
    color_format: vk::Format,
    depth_format: vk::Format,
    after: bool,
) -> Result<vk::RenderPass, RenderError> {
    let (load, initial_color, initial_depth) = if after {
        (
            vk::AttachmentLoadOp::LOAD,
            vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
            vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
        )
    } else {
        (
            vk::AttachmentLoadOp::CLEAR,
            vk::ImageLayout::UNDEFINED,
            vk::ImageLayout::UNDEFINED,
        )
    };
    let attachments = [
        vk::AttachmentDescription::default()
            .format(color_format)
            .samples(vk::SampleCountFlags::TYPE_1)
            .load_op(load)
            .store_op(vk::AttachmentStoreOp::STORE)
            .initial_layout(initial_color)
            .final_layout(if after {
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL
            } else {
                vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL
            }),
        vk::AttachmentDescription::default()
            .format(depth_format)
            .samples(vk::SampleCountFlags::TYPE_1)
            .load_op(load)
            .store_op(vk::AttachmentStoreOp::STORE)
            .stencil_load_op(load)
            .stencil_store_op(vk::AttachmentStoreOp::STORE)
            .initial_layout(initial_depth)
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
    let all_fragment = vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT
        | vk::PipelineStageFlags::EARLY_FRAGMENT_TESTS
        | vk::PipelineStageFlags::LATE_FRAGMENT_TESTS
        | vk::PipelineStageFlags::FRAGMENT_SHADER;
    let deps = [
        vk::SubpassDependency::default()
            .src_subpass(vk::SUBPASS_EXTERNAL)
            .dst_subpass(0)
            .src_stage_mask(all_fragment)
            .dst_stage_mask(all_fragment)
            .src_access_mask(
                vk::AccessFlags::COLOR_ATTACHMENT_WRITE
                    | vk::AccessFlags::DEPTH_STENCIL_ATTACHMENT_WRITE,
            )
            .dst_access_mask(
                vk::AccessFlags::COLOR_ATTACHMENT_READ
                    | vk::AccessFlags::COLOR_ATTACHMENT_WRITE
                    | vk::AccessFlags::DEPTH_STENCIL_ATTACHMENT_READ
                    | vk::AccessFlags::DEPTH_STENCIL_ATTACHMENT_WRITE
                    | vk::AccessFlags::SHADER_READ,
            ),
        vk::SubpassDependency::default()
            .src_subpass(0)
            .dst_subpass(vk::SUBPASS_EXTERNAL)
            .src_stage_mask(
                vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT
                    | vk::PipelineStageFlags::LATE_FRAGMENT_TESTS,
            )
            .dst_stage_mask(all_fragment | vk::PipelineStageFlags::TRANSFER)
            .src_access_mask(
                vk::AccessFlags::COLOR_ATTACHMENT_WRITE
                    | vk::AccessFlags::DEPTH_STENCIL_ATTACHMENT_WRITE,
            )
            .dst_access_mask(
                vk::AccessFlags::TRANSFER_READ
                    | vk::AccessFlags::COLOR_ATTACHMENT_READ
                    | vk::AccessFlags::DEPTH_STENCIL_ATTACHMENT_READ,
            ),
    ];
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

/// The accumulation pass: accum and revealage cleared, the scene's depth tested read-only.
unsafe fn create_oit_pass(
    device: &ash::Device,
    depth_format: vk::Format,
) -> Result<vk::RenderPass, RenderError> {
    let target = |format| {
        vk::AttachmentDescription::default()
            .format(format)
            .samples(vk::SampleCountFlags::TYPE_1)
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .store_op(vk::AttachmentStoreOp::STORE)
            .initial_layout(vk::ImageLayout::UNDEFINED)
            .final_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
    };
    let attachments = [
        target(ACCUM_FORMAT),
        target(REVEAL_FORMAT),
        vk::AttachmentDescription::default()
            .format(depth_format)
            .samples(vk::SampleCountFlags::TYPE_1)
            .load_op(vk::AttachmentLoadOp::LOAD)
            .store_op(vk::AttachmentStoreOp::STORE)
            .stencil_load_op(vk::AttachmentLoadOp::LOAD)
            .stencil_store_op(vk::AttachmentStoreOp::STORE)
            .initial_layout(vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL)
            .final_layout(vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL),
    ];
    let color_refs = [
        vk::AttachmentReference {
            attachment: 0,
            layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
        },
        vk::AttachmentReference {
            attachment: 1,
            layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
        },
    ];
    let depth_ref = vk::AttachmentReference {
        attachment: 2,
        layout: vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
    };
    let subpass = [vk::SubpassDescription::default()
        .pipeline_bind_point(vk::PipelineBindPoint::GRAPHICS)
        .color_attachments(&color_refs)
        .depth_stencil_attachment(&depth_ref)];
    let deps = [
        vk::SubpassDependency::default()
            .src_subpass(vk::SUBPASS_EXTERNAL)
            .dst_subpass(0)
            .src_stage_mask(
                vk::PipelineStageFlags::LATE_FRAGMENT_TESTS
                    | vk::PipelineStageFlags::FRAGMENT_SHADER,
            )
            .dst_stage_mask(
                vk::PipelineStageFlags::EARLY_FRAGMENT_TESTS
                    | vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
            )
            .src_access_mask(
                vk::AccessFlags::DEPTH_STENCIL_ATTACHMENT_WRITE | vk::AccessFlags::SHADER_READ,
            )
            .dst_access_mask(
                vk::AccessFlags::DEPTH_STENCIL_ATTACHMENT_READ
                    | vk::AccessFlags::COLOR_ATTACHMENT_WRITE,
            ),
        vk::SubpassDependency::default()
            .src_subpass(0)
            .dst_subpass(vk::SUBPASS_EXTERNAL)
            .src_stage_mask(vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT)
            .dst_stage_mask(vk::PipelineStageFlags::FRAGMENT_SHADER)
            .src_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE)
            .dst_access_mask(vk::AccessFlags::SHADER_READ),
    ];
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
