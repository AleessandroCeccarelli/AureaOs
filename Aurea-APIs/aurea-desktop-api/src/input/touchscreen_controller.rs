// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Thread-safe Shell requests for per-device touchscreen management.

use std::sync::mpsc::{self, Receiver, SendError, Sender};

use super::InputDeviceId;
use crate::display::DisplayId;

/// A compositor operation addressed to one connected touchscreen.
///
/// Output IDs are transient compositor identifiers. The compositor resolves
/// them against its live output registry and persists only stable physical
/// monitor identities.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TouchscreenCommand {
    SetCalibration {
        device: InputDeviceId,
        coefficients: [f64; 6],
    },
    ResetCalibration {
        device: InputDeviceId,
    },
    AssignOutput {
        device: InputDeviceId,
        output: DisplayId,
    },
    UnassignOutput {
        device: InputDeviceId,
    },
    BeginGuidedCalibration {
        device: InputDeviceId,
    },
    ConfirmGuidedCalibration {
        device: InputDeviceId,
    },
    CancelGuidedCalibration {
        device: InputDeviceId,
    },
}

/// Shell-facing handle for requesting touchscreen configuration changes.
#[derive(Clone)]
pub struct TouchscreenController {
    sender: Sender<TouchscreenCommand>,
}

impl TouchscreenController {
    /// Queues an affine calibration update for one connected touchscreen.
    pub fn set_calibration(
        &self,
        device: InputDeviceId,
        coefficients: [f64; 6],
    ) -> Result<(), SendError<TouchscreenCommand>> {
        self.sender.send(TouchscreenCommand::SetCalibration {
            device,
            coefficients,
        })
    }

    /// Starts a guided five-point calibration session for one connected touchscreen.
    pub fn begin_guided_calibration(
        &self,
        device: InputDeviceId,
    ) -> Result<(), SendError<TouchscreenCommand>> {
        self.sender
            .send(TouchscreenCommand::BeginGuidedCalibration { device })
    }

    /// Confirms and persists the candidate from a completed guided calibration.
    pub fn confirm_guided_calibration(
        &self,
        device: InputDeviceId,
    ) -> Result<(), SendError<TouchscreenCommand>> {
        self.sender
            .send(TouchscreenCommand::ConfirmGuidedCalibration { device })
    }

    /// Cancels a guided calibration without changing the active profile.
    pub fn cancel_guided_calibration(
        &self,
        device: InputDeviceId,
    ) -> Result<(), SendError<TouchscreenCommand>> {
        self.sender
            .send(TouchscreenCommand::CancelGuidedCalibration { device })
    }

    /// Queues a reset to identity calibration for one connected touchscreen.
    pub fn reset_calibration(
        &self,
        device: InputDeviceId,
    ) -> Result<(), SendError<TouchscreenCommand>> {
        self.sender
            .send(TouchscreenCommand::ResetCalibration { device })
    }

    /// Queues assignment to a currently enabled compositor output.
    pub fn assign_output(
        &self,
        device: InputDeviceId,
        output: DisplayId,
    ) -> Result<(), SendError<TouchscreenCommand>> {
        self.sender
            .send(TouchscreenCommand::AssignOutput { device, output })
    }

    /// Queues removal of the explicit output assignment.
    pub fn unassign_output(
        &self,
        device: InputDeviceId,
    ) -> Result<(), SendError<TouchscreenCommand>> {
        self.sender
            .send(TouchscreenCommand::UnassignOutput { device })
    }
}

/// Creates the Shell controller and compositor-owned command receiver.
pub fn touchscreen_channel() -> (TouchscreenController, Receiver<TouchscreenCommand>) {
    let (sender, receiver) = mpsc::channel();
    (TouchscreenController { sender }, receiver)
}
