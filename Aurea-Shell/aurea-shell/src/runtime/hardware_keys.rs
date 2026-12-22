// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session wiring of the hardware media keys.

use super::*;
use aurea_desktop_api::desktop_interaction::{
    HardwareKeyController, OsdController, QuickSlidersController,
};
use aurea_system_status::{BrightnessBackend, VolumeBackend};

impl ShellRuntime {
    /// Connects the volume/brightness keys to the services they control.
    pub(crate) fn attach_hardware_keys(
        &mut self,
        keys: HardwareKeyController,
        volume: Arc<dyn VolumeBackend>,
        display: Arc<dyn BrightnessBackend>,
        osd: OsdController,
    ) {
        self.hardware_keys = Some((keys, volume, display, osd));
    }

    /// Connects the Quick Settings sliders to the display and audio services.
    pub(crate) fn attach_quick_sliders(
        &mut self,
        sliders: QuickSlidersController,
        volume: Arc<dyn VolumeBackend>,
        display: Arc<dyn BrightnessBackend>,
    ) {
        self.quick_sliders = Some(crate::quick_sliders::QuickSlidersService::new(
            sliders, volume, display,
        ));
    }

    /// Applies slider requests and refreshes the open panel's levels.
    pub(super) fn sync_quick_sliders(&self) {
        use crate::desktop::DesktopPanel;
        if let Some(service) = &self.quick_sliders {
            let open = self.desktop.panels.active() == Some(DesktopPanel::DockQuickSettings);
            service.sync(open, std::time::Instant::now());
        }
    }

    /// Applies key presses reported by the compositor.
    pub(super) fn sync_hardware_keys(&self) {
        if let Some((keys, volume, display, osd)) = &self.hardware_keys {
            crate::hardware_keys::sync_hardware_keys(keys, volume, display, osd);
        }
    }
}
