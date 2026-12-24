// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Thread-safe requests for live per-touchpad gesture preference updates.

use std::sync::mpsc::{self, Receiver, SendError, Sender};

use super::{GestureProfile, InputDeviceId};

/// A gesture profile update addressed to one connected touchpad.
#[derive(Debug, Clone, PartialEq)]
pub struct TouchpadGestureProfileCommand {
    pub device: InputDeviceId,
    pub profile: GestureProfile,
}

/// Shell-facing handle for requesting live touchpad gesture changes.
#[derive(Clone)]
pub struct TouchpadGestureProfileController {
    sender: Sender<TouchpadGestureProfileCommand>,
}

impl TouchpadGestureProfileController {
    /// Queues a profile update for the compositor event loop.
    pub fn set(
        &self,
        device: InputDeviceId,
        profile: GestureProfile,
    ) -> Result<(), SendError<TouchpadGestureProfileCommand>> {
        self.sender
            .send(TouchpadGestureProfileCommand { device, profile })
    }
}

/// Creates the Shell controller and its compositor-owned command receiver.
pub fn touchpad_gesture_profile_channel() -> (
    TouchpadGestureProfileController,
    Receiver<TouchpadGestureProfileCommand>,
) {
    let (sender, receiver) = mpsc::channel();
    (TouchpadGestureProfileController { sender }, receiver)
}
