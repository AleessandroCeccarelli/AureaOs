// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Thread-safe requests for global desktop pointer behavior preferences.

use std::sync::mpsc::{self, Receiver, SendError, Sender};

/// Global pointer behavior preferences, independent from physical devices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DesktopPointerBehaviorSettings {
    double_click_interval_ms: u64,
}

impl Default for DesktopPointerBehaviorSettings {
    fn default() -> Self {
        Self {
            double_click_interval_ms: 400,
        }
    }
}

impl DesktopPointerBehaviorSettings {
    pub const MIN_DOUBLE_CLICK_INTERVAL_MS: u64 = 150;
    pub const MAX_DOUBLE_CLICK_INTERVAL_MS: u64 = 1_000;

    /// Creates settings, clamping the interval to the supported range.
    pub fn new(double_click_interval_ms: u64) -> Self {
        Self {
            double_click_interval_ms: double_click_interval_ms.clamp(
                Self::MIN_DOUBLE_CLICK_INTERVAL_MS,
                Self::MAX_DOUBLE_CLICK_INTERVAL_MS,
            ),
        }
    }

    pub fn double_click_interval_ms(self) -> u64 {
        self.double_click_interval_ms
    }
}

/// A global desktop pointer behavior update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DesktopPointerBehaviorCommand {
    pub settings: DesktopPointerBehaviorSettings,
}

/// Shell-facing handle for global desktop pointer behavior preferences.
#[derive(Clone)]
pub struct DesktopPointerBehaviorController {
    sender: Sender<DesktopPointerBehaviorCommand>,
}

impl DesktopPointerBehaviorController {
    pub fn set(
        &self,
        settings: DesktopPointerBehaviorSettings,
    ) -> Result<(), SendError<DesktopPointerBehaviorCommand>> {
        self.sender.send(DesktopPointerBehaviorCommand { settings })
    }
}

/// Creates the shell controller and compositor command receiver.
pub fn desktop_pointer_behavior_channel() -> (
    DesktopPointerBehaviorController,
    Receiver<DesktopPointerBehaviorCommand>,
) {
    let (sender, receiver) = mpsc::channel();
    (DesktopPointerBehaviorController { sender }, receiver)
}

#[cfg(test)]
#[path = "../../tests/unit/input/desktop_pointer_behavior_tests.rs"]
mod tests;
