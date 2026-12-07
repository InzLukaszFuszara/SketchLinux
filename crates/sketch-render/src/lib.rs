// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Vulkan renderer of SketchLinux.
//!
//! [`probe`] lists Vulkan devices (diagnostics, CI); [`OffscreenRenderer`] draws the 3D object
//! with the section display modes of ROADMAP §3.15, picks elements through an ID buffer and
//! shares frames with GTK as dma-bufs (CPU copy as the fallback).
#![allow(unsafe_code)] // Vulkan calls are unsafe by nature; every block is documented.

mod geometry;
mod heat;
mod offscreen;
mod scene;

use std::ffi::CStr;

pub use geometry::{grid_extent, horizon_line, world_per_pixel};
pub use heat::{HEAT_BANDS, HEAT_STOPS, heat_band, heat_colour, luminance};
pub use offscreen::{
    DRM_FORMAT_ABGR8888, DRM_FORMAT_MOD_LINEAR, Diagnostics, DmabufFrame, FrameOutput,
    OffscreenRenderer, RgbaImage, SS, Transfer,
};
pub use scene::{
    Element, ElementKind, Pick, Region, Scene, SectionMode, SeeThroughOverlay, SoftOverlay, Style,
    Theme,
};

use ash::vk;

/// A Vulkan physical device found on this machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceInfo {
    /// Driver-reported device name.
    pub name: String,
    /// Device type, e.g. `DISCRETE_GPU` or `CPU` for lavapipe.
    pub kind: String,
    /// Supported Vulkan API version as `major.minor.patch`.
    pub api_version: String,
}

/// Errors when talking to Vulkan.
#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    /// The Vulkan loader library could not be loaded.
    #[error("Vulkan loader not found: {0}")]
    Loader(String),
    /// No device with a graphics queue.
    #[error("no Vulkan device with a graphics queue")]
    NoDevice,
    /// File output failed.
    #[error("cannot write image: {0}")]
    Io(String),
    /// No suitable memory type.
    #[error("no suitable Vulkan memory type")]
    NoMemoryType,
    /// A Vulkan call failed.
    #[error("Vulkan error: {0}")]
    Vulkan(#[from] vk::Result),
}

/// Lists the Vulkan devices available to SketchLinux.
pub fn probe() -> Result<Vec<DeviceInfo>, RenderError> {
    // SAFETY: loading the system Vulkan loader; no Vulkan objects exist yet.
    let entry = unsafe { ash::Entry::load() }.map_err(|e| RenderError::Loader(e.to_string()))?;
    let app_name = c"SketchLinux";
    let app_info = vk::ApplicationInfo::default()
        .application_name(app_name)
        .api_version(vk::make_api_version(0, 1, 2, 0));
    let create_info = vk::InstanceCreateInfo::default().application_info(&app_info);
    // SAFETY: valid create info; the instance is destroyed before returning.
    let instance = unsafe { entry.create_instance(&create_info, None) }?;
    // SAFETY: the instance is alive for the duration of these calls.
    let result = unsafe { instance.enumerate_physical_devices() }.map(|devices| {
        devices
            .into_iter()
            .map(|device| {
                // SAFETY: `device` was returned by this instance.
                let props = unsafe { instance.get_physical_device_properties(device) };
                // SAFETY: Vulkan guarantees a NUL-terminated device name.
                let name = unsafe { CStr::from_ptr(props.device_name.as_ptr()) };
                DeviceInfo {
                    name: name.to_string_lossy().into_owned(),
                    kind: format!("{:?}", props.device_type),
                    api_version: format!(
                        "{}.{}.{}",
                        vk::api_version_major(props.api_version),
                        vk::api_version_minor(props.api_version),
                        vk::api_version_patch(props.api_version)
                    ),
                }
            })
            .collect()
    });
    // SAFETY: no child objects were created.
    unsafe { instance.destroy_instance(None) };
    Ok(result?)
}
