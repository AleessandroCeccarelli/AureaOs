// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Thread-safe requests for live per-device pen preference updates.

use std::sync::mpsc::{self, Receiver, SendError, Sender};

use super::{InputDeviceId, PenSettings};

/// A pen profile update addressed to one connected physical tablet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PenSettingsCommand {
    pub device: InputDeviceId,
    pub settings: PenSettings,
}

/// Shell-facing handle for requesting live pen profile changes.
#[derive(Clone)]
pub struct PenSettingsController {
    sender: Sender<PenSettingsCommand>,
}

impl PenSettingsController {
    /// Queues a profile update for the compositor event loop.
    pub fn set(
        &self,
        device: InputDeviceId,
        settings: PenSettings,
    ) -> Result<(), SendError<PenSettingsCommand>> {
        self.sender.send(PenSettingsCommand { device, settings })
    }
}

/// Creates the Shell controller and compositor-owned command receiver.
pub fn pen_settings_channel() -> (PenSettingsController, Receiver<PenSettingsCommand>) {
    let (sender, receiver) = mpsc::channel();
    (PenSettingsController { sender }, receiver)
}
