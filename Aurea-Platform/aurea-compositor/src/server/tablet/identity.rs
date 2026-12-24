// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Stable identity for physical tablet tools.

use aurea_desktop_api::input::InputDeviceId;
use aurea_input::TabletToolId;

/// Stable protocol-facing identity of one physical tablet tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct NativeTabletToolId {
    pub device: InputDeviceId,
    pub serial: u64,
    pub tool_id: u64,
}

impl From<TabletToolId> for NativeTabletToolId {
    fn from(value: TabletToolId) -> Self {
        Self {
            device: value.device,
            serial: value.serial,
            tool_id: value.tool_id,
        }
    }
}
