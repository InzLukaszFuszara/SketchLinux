// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Vulkan renderer of SketchLinux.
//!
//! M0 provides only [`probe`], used by the diagnostics page and CI to check that a Vulkan
//! driver (a GPU or Mesa lavapipe) is available. Rendering arrives in M1.
#![allow(unsafe_code)] // Vulkan calls are unsafe by nature; every block is documented.

use std::ffi::CStr;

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
