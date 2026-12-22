// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Direct-touch capability detection and output-map binding.

use crate::output::OutputId;
use aurea_desktop_api::input::InputDeviceId;

pub type TouchscreenOutputMap = aurea_input::AbsoluteDeviceOutputMap<OutputId>;

#[cfg(feature = "drm")]
use smithay::reexports::input::{Device, DeviceCapability};

/// Returns whether a libinput device exposes direct-touch input.
#[cfg(feature = "drm")]
pub(super) fn supports(device: &Device) -> bool {
    device.has_capability(DeviceCapability::Touch)
        && !device.has_capability(DeviceCapability::TabletTool)
        && !device.has_capability(DeviceCapability::TabletPad)
}

#[cfg(test)]
#[path = "../../../tests/unit/input/pointing/touchscreen_tests.rs"]
mod tests;
