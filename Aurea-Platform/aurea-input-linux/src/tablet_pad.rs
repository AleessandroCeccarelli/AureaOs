// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Input Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Observed physical topology for libinput tablet-pad devices.

use input::{Device, DeviceCapability};

/// One libinput-reported mode group and the controls assigned to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabletPadModeGroupDescriptor {
    pub index: u32,
    pub current_mode: u32,
    pub mode_count: u32,
    pub buttons: Vec<u32>,
    pub rings: Vec<u32>,
    pub strips: Vec<u32>,
    pub mode_switch_buttons: Vec<u32>,
}

/// Physical controls reported by libinput for one tablet-pad device.
///
/// Counts and group membership are queried from libinput; no model-name
/// heuristics or synthetic controls are introduced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabletPadDescriptor {
    pub button_count: u32,
    pub ring_count: u32,
    pub strip_count: u32,
    pub groups: Vec<TabletPadModeGroupDescriptor>,
}

/// Reads the physical tablet-pad topology while the libinput device is live.
pub fn describe_tablet_pad(device: &Device) -> Option<TabletPadDescriptor> {
    if !device.has_capability(DeviceCapability::TabletPad) {
        return None;
    }

    let button_count = u32::try_from(device.tablet_pad_number_of_buttons()).ok()?;
    let ring_count = u32::try_from(device.tablet_pad_number_of_rings()).ok()?;
    let strip_count = u32::try_from(device.tablet_pad_number_of_strips()).ok()?;
    let group_count = u32::try_from(device.tablet_pad_number_of_mode_groups()).ok()?;
    if group_count == 0 {
        return None;
    }

    let mut groups = Vec::with_capacity(group_count as usize);
    for index in 0..group_count {
        let group = device.tablet_pad_mode_group(index)?;
        let buttons = (0..button_count)
            .filter(|control| group.has_button(*control))
            .collect::<Vec<_>>();
        let rings = (0..ring_count)
            .filter(|control| group.has_ring(*control))
            .collect::<Vec<_>>();
        let strips = (0..strip_count)
            .filter(|control| group.has_strip(*control))
            .collect::<Vec<_>>();
        let mode_switch_buttons = buttons
            .iter()
            .copied()
            .filter(|button| group.button_is_toggle(*button))
            .collect();

        groups.push(TabletPadModeGroupDescriptor {
            index: group.index(),
            current_mode: group.mode(),
            mode_count: group.number_of_modes(),
            buttons,
            rings,
            strips,
            mode_switch_buttons,
        });
    }

    Some(TabletPadDescriptor {
        button_count,
        ring_count,
        strip_count,
        groups,
    })
}

#[cfg(test)]
#[path = "../tests/unit/tablet_pad_tests.rs"]
mod tests;
