// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Transitional compositor adapter for native AureaOS pointer acceleration.

use smithay::reexports::input::Device;

use super::pointer_settings::PointerSettings;

/// Delegates physical pointer configuration to the AureaOS Linux backend.
pub fn apply(device: &mut Device, settings: PointerSettings) {
    aurea_input_linux::configure_pointer_acceleration(device, settings);
}
