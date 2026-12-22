// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session wiring of the hardware media keys.

use super::*;
use aurea_desktop_api::desktop_interaction::{HardwareKeyController, OsdController};
use aurea_system_status::VolumeBackend;

impl ShellRuntime {
    /// Connects the volume/brightness keys to the services they control.
    pub(crate) fn attach_hardware_keys(
        &mut self,
        keys: HardwareKeyController,
        volume: Arc<dyn VolumeBackend>,
        osd: OsdController,
    ) {
        self.hardware_keys = Some((keys, volume, osd));
    }

    /// Applies key presses reported by the compositor.
    pub(super) fn sync_hardware_keys(&self) {
        if let Some((keys, volume, osd)) = &self.hardware_keys {
            crate::hardware_keys::sync_hardware_keys(keys, volume, osd);
        }
    }
}
