// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Radios and the airplane-mode switch.

use std::io::Write;
use std::path::Path;

/// Kind of radio an rfkill device controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RadioKind {
    Wlan,
    Bluetooth,
    Wwan,
    Other,
}

/// One radio device's block state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RadioReading {
    pub kind: RadioKind,
    /// Blocked by software (what airplane mode sets).
    pub soft_blocked: bool,
    /// Blocked by a hardware switch; software cannot change it.
    pub hard_blocked: bool,
}

/// What the Shell needs from the machine's radios.
pub trait RadioSwitch: Send + Sync {
    /// Every radio, or empty when the machine has none or they are unreadable.
    fn read(&self) -> Vec<RadioReading>;
    /// Blocks or unblocks every radio.
    fn set_all_blocked(&self, blocked: bool) -> std::io::Result<()>;
}

/// Linux rfkill: state from sysfs, changes through `/dev/rfkill`.
#[derive(Debug, Default, Clone, Copy)]
pub struct RfkillSwitch;

const SYSFS: &str = "/sys/class/rfkill";
const DEVICE: &str = "/dev/rfkill";
const RFKILL_TYPE_ALL: u8 = 0;
const RFKILL_OP_CHANGE_ALL: u8 = 3;

/// Parses the `type`, `soft` and `hard` files of one rfkill device.
pub fn parse_sysfs_radio(kind: &str, soft: &str, hard: &str) -> Option<RadioReading> {
    let flag = |text: &str| match text.trim() {
        "0" => Some(false),
        "1" => Some(true),
        _ => None,
    };
    Some(RadioReading {
        kind: match kind.trim() {
            "wlan" => RadioKind::Wlan,
            "bluetooth" => RadioKind::Bluetooth,
            "wwan" => RadioKind::Wwan,
            _ => RadioKind::Other,
        },
        soft_blocked: flag(soft)?,
        hard_blocked: flag(hard)?,
    })
}

impl RadioSwitch for RfkillSwitch {
    fn read(&self) -> Vec<RadioReading> {
        let Ok(entries) = std::fs::read_dir(SYSFS) else {
            return Vec::new();
        };
        entries
            .flatten()
            .filter_map(|entry| {
                let dir = entry.path();
                let text = |name: &str| std::fs::read_to_string(Path::new(&dir).join(name)).ok();
                parse_sysfs_radio(&text("type")?, &text("soft")?, &text("hard")?)
            })
            .collect()
    }

    fn set_all_blocked(&self, blocked: bool) -> std::io::Result<()> {
        // struct rfkill_event: idx (u32), type, op, soft, hard (one byte each).
        let mut event = [0_u8; 8];
        event[4] = RFKILL_TYPE_ALL;
        event[5] = RFKILL_OP_CHANGE_ALL;
        event[6] = u8::from(blocked);
        std::fs::OpenOptions::new()
            .write(true)
            .open(DEVICE)?
            .write_all(&event)
    }
}
