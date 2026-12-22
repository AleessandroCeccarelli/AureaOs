// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Default-output volume: the backend contract and the WirePlumber adapter.
//!
//! PipeWire/WirePlumber own the audio graph and the volume of the default
//! sink. This adapter asks them through `wpctl`, their maintained command
//! line, and never keeps volume state of its own.

use std::process::Command;

/// Volume of the default output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VolumeState {
    /// 0 to 100 (WirePlumber allows more; the desktop caps at 100).
    pub percent: u8,
    pub muted: bool,
}

/// Why a volume operation failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VolumeError {
    /// `wpctl` is missing or could not be started.
    Unavailable,
    /// The service answered with something unrecognized.
    BadReply,
    /// The service refused the change.
    Rejected,
}

/// What the Shell needs from the audio service.
pub trait VolumeBackend: Send + Sync {
    fn state(&self) -> Result<VolumeState, VolumeError>;
    fn set_percent(&self, percent: u8) -> Result<(), VolumeError>;
    fn toggle_mute(&self) -> Result<(), VolumeError>;
}

/// Parses `wpctl get-volume` output such as `Volume: 0.45` or
/// `Volume: 0.45 [MUTED]`.
pub fn parse_wpctl_volume(output: &str) -> Result<VolumeState, VolumeError> {
    let rest = output
        .trim()
        .strip_prefix("Volume:")
        .ok_or(VolumeError::BadReply)?;
    let mut parts = rest.split_whitespace();
    let value: f64 = parts
        .next()
        .and_then(|text| text.parse().ok())
        .ok_or(VolumeError::BadReply)?;
    if !value.is_finite() || value < 0.0 {
        return Err(VolumeError::BadReply);
    }
    Ok(VolumeState {
        percent: (value * 100.0).round().min(100.0) as u8,
        muted: parts.any(|part| part == "[MUTED]"),
    })
}

/// Runs a command and returns its standard output; replaceable in tests.
pub trait CommandRunner: Send + Sync {
    fn run(&self, program: &str, args: &[&str]) -> Result<String, VolumeError>;
}

/// Runs real processes.
pub struct ProcessRunner;

impl CommandRunner for ProcessRunner {
    fn run(&self, program: &str, args: &[&str]) -> Result<String, VolumeError> {
        let output = Command::new(program)
            .args(args)
            .output()
            .map_err(|_| VolumeError::Unavailable)?;
        if !output.status.success() {
            return Err(VolumeError::Rejected);
        }
        String::from_utf8(output.stdout).map_err(|_| VolumeError::BadReply)
    }
}

const SINK: &str = "@DEFAULT_AUDIO_SINK@";

/// WirePlumber default-sink volume through `wpctl`.
pub struct WpctlVolume<R: CommandRunner = ProcessRunner> {
    runner: R,
}

impl WpctlVolume<ProcessRunner> {
    pub fn new() -> Self {
        Self {
            runner: ProcessRunner,
        }
    }
}

impl Default for WpctlVolume<ProcessRunner> {
    fn default() -> Self {
        Self::new()
    }
}

impl<R: CommandRunner> WpctlVolume<R> {
    pub fn with_runner(runner: R) -> Self {
        Self { runner }
    }
}

impl<R: CommandRunner> VolumeBackend for WpctlVolume<R> {
    fn state(&self) -> Result<VolumeState, VolumeError> {
        parse_wpctl_volume(&self.runner.run("wpctl", &["get-volume", SINK])?)
    }

    fn set_percent(&self, percent: u8) -> Result<(), VolumeError> {
        let value = format!("{:.2}", f64::from(percent.min(100)) / 100.0);
        self.runner
            .run("wpctl", &["set-volume", SINK, &value])
            .map(|_| ())
    }

    fn toggle_mute(&self) -> Result<(), VolumeError> {
        self.runner
            .run("wpctl", &["set-mute", SINK, "toggle"])
            .map(|_| ())
    }
}

#[cfg(test)]
#[path = "../../tests/unit/audio_volume_tests.rs"]
mod tests;
