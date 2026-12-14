// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! PipeWire service availability lifecycle and Dock status projection.
//!
//! This module reports only whether the per-user PipeWire endpoint exists.
//! It deliberately does not infer a selected device, volume, mute state or
//! active playback from socket availability.

use super::ShellRuntime;
use aurea_system_status::{AudioServiceMonitor, AudioServiceStatus};

impl ShellRuntime {
    /// Attaches the read-only PipeWire endpoint monitor to the session runtime.
    pub fn attach_audio_monitor(&mut self, monitor: AudioServiceMonitor) {
        self.audio_monitor = Some(monitor);
    }

    /// Applies the newest PipeWire availability event without blocking the Shell loop.
    pub fn poll_audio_status(&mut self) {
        let Some(monitor) = self.audio_monitor.as_ref() else {
            return;
        };

        let mut latest = None;
        while let Ok(status) = monitor.try_recv() {
            latest = Some(status);
        }
        let Some(status) = latest else {
            return;
        };

        let available = matches!(status, AudioServiceStatus::Available);
        if self.desktop.system_status.audio().available == available {
            return;
        }

        let mut audio = self.desktop.system_status.audio().clone();
        audio.available = available;
        self.desktop.system_status.set_audio(audio);
        self.publish_dock_system_status();
    }
}
