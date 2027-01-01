// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Versioned, bounded binary codec for monitor preference records.

use super::{DisplayMonitorPreference, PersistedDisplayMode, PersistedRefreshPolicy};

pub(super) const FORMAT_VERSION: u8 = 1;
pub(super) const KEY_PREFIX: &[u8] = b"monitor:";
pub(super) const MAX_RECORD_BYTES: u64 = 32;

pub(super) fn encode(value: DisplayMonitorPreference) -> Option<Vec<u8>> {
    if !(120..=480).contains(&value.scale_numerator) {
        return None;
    }
    let mut bytes = Vec::with_capacity(20);
    bytes.push(FORMAT_VERSION);
    bytes.push(u8::from(value.enabled));
    bytes.extend_from_slice(&value.position_x.to_le_bytes());
    bytes.extend_from_slice(&value.position_y.to_le_bytes());
    bytes.extend_from_slice(&value.scale_numerator.to_le_bytes());
    match value.mode {
        Some(mode) if mode.width > 0 && mode.height > 0 && mode.refresh_millihz > 0 => {
            bytes.push(1);
            bytes.extend_from_slice(&mode.width.to_le_bytes());
            bytes.extend_from_slice(&mode.height.to_le_bytes());
            bytes.extend_from_slice(&mode.refresh_millihz.to_le_bytes());
        }
        Some(_) => return None,
        None => bytes.push(0),
    }
    bytes.push(match value.refresh_policy {
        PersistedRefreshPolicy::Automatic => 0,
        PersistedRefreshPolicy::Fixed => 1,
        PersistedRefreshPolicy::PreferVariable => 2,
    });
    Some(bytes)
}

pub(super) fn decode(bytes: &[u8]) -> Option<DisplayMonitorPreference> {
    if bytes.len() != 16 && bytes.len() != 28 || bytes.first().copied()? != FORMAT_VERSION {
        return None;
    }
    let enabled = match bytes[1] {
        0 => false,
        1 => true,
        _ => return None,
    };
    let position_x = i32::from_le_bytes(bytes[2..6].try_into().ok()?);
    let position_y = i32::from_le_bytes(bytes[6..10].try_into().ok()?);
    let scale_numerator = u32::from_le_bytes(bytes[10..14].try_into().ok()?);
    if !(120..=480).contains(&scale_numerator) {
        return None;
    }
    let (mode, policy_offset) = match bytes[14] {
        0 if bytes.len() == 16 => (None, 15),
        1 if bytes.len() == 28 => {
            let width = u32::from_le_bytes(bytes[15..19].try_into().ok()?);
            let height = u32::from_le_bytes(bytes[19..23].try_into().ok()?);
            let refresh_millihz = u32::from_le_bytes(bytes[23..27].try_into().ok()?);
            if width == 0 || height == 0 || refresh_millihz == 0 {
                return None;
            }
            (
                Some(PersistedDisplayMode {
                    width,
                    height,
                    refresh_millihz,
                }),
                27,
            )
        }
        _ => return None,
    };
    let refresh_policy = match bytes[policy_offset] {
        0 => PersistedRefreshPolicy::Automatic,
        1 => PersistedRefreshPolicy::Fixed,
        2 => PersistedRefreshPolicy::PreferVariable,
        _ => return None,
    };
    Some(DisplayMonitorPreference {
        enabled,
        position_x,
        position_y,
        scale_numerator,
        mode,
        refresh_policy,
    })
}
