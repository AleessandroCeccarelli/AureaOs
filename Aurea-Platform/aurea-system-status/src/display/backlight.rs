// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Backlight brightness.
//!
//! The kernel exposes backlights under `/sys/class/backlight`, readable by
//! anyone but writable only by root. Unprivileged sessions change brightness
//! through systemd-logind (`Session.SetBrightness`), which checks that the
//! session is the active one. This module reads sysfs and writes through a
//! [`BacklightWriter`]; it keeps no brightness state of its own.

use std::path::{Path, PathBuf};

/// Brightness of the built-in display.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BrightnessState {
    /// 0 to 100.
    pub percent: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BrightnessError {
    /// No backlight device exists (desktop PC, external-only display).
    Unavailable,
    /// The kernel files were unreadable or malformed.
    BadReply,
    /// The change was refused (not the active session, no logind).
    Rejected,
}

/// What the Shell needs from the display service.
pub trait BrightnessBackend: Send + Sync {
    fn state(&self) -> Result<BrightnessState, BrightnessError>;
    fn set_percent(&self, percent: u8) -> Result<(), BrightnessError>;
}

/// One backlight class device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BacklightDevice {
    pub name: String,
    pub raw: u32,
    pub max: u32,
}

pub fn raw_to_percent(raw: u32, max: u32) -> u8 {
    if max == 0 {
        return 0;
    }
    ((u64::from(raw.min(max)) * 100 + u64::from(max) / 2) / u64::from(max)) as u8
}

/// Raw value for `percent`; never 0 for a non-zero request, so the screen
/// does not go black.
pub fn percent_to_raw(percent: u8, max: u32) -> u32 {
    let raw = (u64::from(percent.min(100)) * u64::from(max) + 50) / 100;
    if percent > 0 { (raw as u32).max(1) } else { 0 }
}

/// Applies a raw brightness to a backlight device.
pub trait BacklightWriter: Send + Sync {
    fn write(&self, device: &str, raw: u32) -> Result<(), BrightnessError>;
}

/// systemd-logind writer: `Session.SetBrightness("backlight", name, value)`.
pub struct LogindBacklightWriter;

impl BacklightWriter for LogindBacklightWriter {
    fn write(&self, device: &str, raw: u32) -> Result<(), BrightnessError> {
        let connection =
            zbus::blocking::Connection::system().map_err(|_| BrightnessError::Rejected)?;
        let session = zbus::blocking::Proxy::new(
            &connection,
            "org.freedesktop.login1",
            "/org/freedesktop/login1/session/auto",
            "org.freedesktop.login1.Session",
        )
        .map_err(|_| BrightnessError::Rejected)?;
        session
            .call_method("SetBrightness", &("backlight", device, raw))
            .map(|_| ())
            .map_err(|_| BrightnessError::Rejected)
    }
}

/// Reads `/sys/class/backlight` and writes through `W`.
pub struct SysfsBacklight<W: BacklightWriter = LogindBacklightWriter> {
    root: PathBuf,
    writer: W,
}

impl SysfsBacklight<LogindBacklightWriter> {
    pub fn new() -> Self {
        Self::with(PathBuf::from("/sys/class/backlight"), LogindBacklightWriter)
    }
}

impl Default for SysfsBacklight<LogindBacklightWriter> {
    fn default() -> Self {
        Self::new()
    }
}

fn read_number(path: &Path) -> Option<u32> {
    std::fs::read_to_string(path).ok()?.trim().parse().ok()
}

/// Kernel preference: firmware, then platform, then raw.
fn type_rank(kind: &str) -> u8 {
    match kind.trim() {
        "firmware" => 0,
        "platform" => 1,
        _ => 2,
    }
}

impl<W: BacklightWriter> SysfsBacklight<W> {
    pub fn with(root: PathBuf, writer: W) -> Self {
        Self { root, writer }
    }

    /// The preferred backlight, if the machine has one.
    pub fn device(&self) -> Result<BacklightDevice, BrightnessError> {
        let entries = std::fs::read_dir(&self.root).map_err(|_| BrightnessError::Unavailable)?;
        let mut found: Vec<(u8, BacklightDevice)> = entries
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                let name = entry.file_name().into_string().ok()?;
                let max = read_number(&path.join("max_brightness"))?;
                let raw = read_number(&path.join("brightness"))?;
                let kind = std::fs::read_to_string(path.join("type")).unwrap_or_default();
                (max > 0).then_some((type_rank(&kind), BacklightDevice { name, raw, max }))
            })
            .collect();
        found.sort_by(|a, b| (a.0, &a.1.name).cmp(&(b.0, &b.1.name)));
        found
            .into_iter()
            .next()
            .map(|(_, device)| device)
            .ok_or(BrightnessError::Unavailable)
    }
}

impl<W: BacklightWriter> BrightnessBackend for SysfsBacklight<W> {
    fn state(&self) -> Result<BrightnessState, BrightnessError> {
        let device = self.device()?;
        Ok(BrightnessState {
            percent: raw_to_percent(device.raw, device.max),
        })
    }

    fn set_percent(&self, percent: u8) -> Result<(), BrightnessError> {
        let device = self.device()?;
        self.writer
            .write(&device.name, percent_to_raw(percent, device.max))
    }
}

#[cfg(test)]
#[path = "../../tests/unit/display_backlight_tests.rs"]
mod tests;
