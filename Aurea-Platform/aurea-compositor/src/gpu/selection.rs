// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Primary and render-device selection policy.

use super::*;

impl GpuManager {
    /// Chooses a primary GPU using the same priority classes as Mutter.
    ///
    /// The explicit udev preference wins first. Other hardware-rendering
    /// candidates precede software candidates; within each class the order is
    /// built-in panel, platform device, boot VGA, then any remaining device.
    /// Ties are stable
    /// because the inventory is ordered by DRM path.
    ///
    /// This only chooses the compositor's primary GPU. Each output continues
    /// to be owned and presented by its actual DRM device.
    pub fn select_primary_by_policy(&mut self) -> Option<&GpuDevice> {
        // Mutter's explicit udev preference takes precedence even when the
        // selected device needs the software-rendering pass.
        let selected = self
            .devices
            .values()
            .find(|device| device.is_available() && device.selection.preferred_primary)
            .or_else(|| {
                [true, false].into_iter().find_map(|hardware_only| {
                    self.devices
                        .values()
                        .find(|device| {
                            device.is_available()
                                && (!hardware_only || device.selection.hardware_rendering)
                                && device.selection.has_builtin_panel
                        })
                        .or_else(|| {
                            self.devices.values().find(|device| {
                                device.is_available()
                                    && (!hardware_only || device.selection.hardware_rendering)
                                    && device.selection.is_platform_device
                            })
                        })
                        .or_else(|| {
                            self.devices.values().find(|device| {
                                device.is_available()
                                    && (!hardware_only || device.selection.hardware_rendering)
                                    && device.selection.is_boot_vga
                            })
                        })
                        .or_else(|| {
                            self.devices.values().find(|device| {
                                device.is_available()
                                    && (!hardware_only || device.selection.hardware_rendering)
                            })
                        })
                })
            })?;

        self.primary_device = Some(selected.path.clone());
        self.primary_device()
    }

    /// Sets the primary GPU explicitly.
    pub fn set_primary_device(&mut self, path: impl AsRef<Path>) -> Result<(), GpuManagerError> {
        let path = path.as_ref();
        if !self.devices.contains_key(path) {
            return Err(GpuManagerError::UnknownDevice(path.to_path_buf()));
        }
        self.primary_device = Some(path.to_path_buf());
        Ok(())
    }

    /// Returns the configured primary GPU, if registered.
    pub fn primary_device(&self) -> Option<&GpuDevice> {
        self.primary_device
            .as_ref()
            .and_then(|path| self.devices.get(path))
    }

    /// Sets an explicit preferred rendering GPU.
    pub fn set_preferred_render_device(
        &mut self,
        path: impl AsRef<Path>,
    ) -> Result<(), GpuManagerError> {
        let path = path.as_ref();
        if !self.devices.contains_key(path) {
            return Err(GpuManagerError::UnknownDevice(path.to_path_buf()));
        }
        self.preferred_render_device = Some(path.to_path_buf());
        Ok(())
    }

    /// Clears the explicit rendering GPU preference.
    pub fn clear_preferred_render_device(&mut self) {
        self.preferred_render_device = None;
    }

    /// Returns the explicitly preferred rendering GPU, if configured.
    pub fn preferred_render_device(&self) -> Option<&GpuDevice> {
        self.preferred_render_device
            .as_ref()
            .and_then(|path| self.devices.get(path))
    }

    /// Selects an available rendering GPU.
    pub fn selected_render_device(&self) -> Option<&GpuDevice> {
        self.preferred_render_device()
            .filter(|device| device.is_available())
            .or_else(|| self.primary_device().filter(|device| device.is_available()))
            .or_else(|| self.devices.values().find(|device| device.is_available()))
    }

    /// Selects a rendering GPU for one output.
    ///
    /// The active Smithay output path renders on the DRM device that owns
    /// each output. This helper chooses a candidate only; it does not establish
    /// cross-GPU import, readback or scanout compatibility.
    pub fn selected_render_device_for_output(
        &self,
        output_device_path: &Path,
    ) -> Option<&GpuDevice> {
        self.selected_render_device_for_output_if(output_device_path, |_| true)
    }

    /// Selects only a GPU whose runtime renderer is actually initialized.
    ///
    /// Discovery and policy metadata alone never make a GPU render-capable.
    /// The caller supplies the live backend check, allowing hotplug and
    /// initialization failures to be reflected without duplicating ownership.
    pub fn selected_render_device_for_output_if<F>(
        &self,
        output_device_path: &Path,
        mut renderer_ready: F,
    ) -> Option<&GpuDevice>
    where
        F: FnMut(&GpuDevice) -> bool,
    {
        let eligible = |device: &&GpuDevice| device.is_available();
        let candidates = self
            .preferred_render_device()
            .into_iter()
            .chain(self.primary_device())
            .chain(self.get_device(output_device_path))
            .chain(self.devices.values())
            .filter(|device| eligible(device))
            .collect::<Vec<_>>();

        // A configured preference must not make a software backend outrank
        // an initialized hardware renderer. Preserve the policy order within
        // each capability class and use software only when hardware is absent.
        candidates
            .iter()
            .copied()
            .find(|device| device.selection.hardware_rendering && renderer_ready(device))
            .or_else(|| {
                candidates
                    .iter()
                    .copied()
                    .find(|device| renderer_ready(device))
            })
    }


}
