// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shield settings command contract
// Copyright (C) 2027 Alessandro Ceccarelli

//! Narrow in-process capability for requesting Shield preference changes.

use std::sync::mpsc::{self, Receiver, Sender, SyncSender};

use super::super::protection::ShieldProtectionSettings;

/// Stable, bounded error categories returned to Settings clients.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShieldSettingsCommandError {
    /// The Shell session no longer accepts commands.
    Unavailable,
    /// The Shell could not complete the requested transition.
    TransitionFailed,
}

/// Internal command delivered only to the Shell-owned receiver.
pub(super) enum ShieldSettingsCommand {
    Update {
        settings: ShieldProtectionSettings,
        reply: SyncSender<Result<(), ShieldSettingsCommandError>>,
    },
}

/// Capability held by trusted in-process Settings presentation code.
#[derive(Clone)]
pub struct ShieldSettingsController {
    sender: Sender<ShieldSettingsCommand>,
}

impl ShieldSettingsController {
    /// Queues a serialized preference update without blocking the caller.
    ///
    /// The returned receiver yields the authoritative transition result when
    /// the Shell session processes the command.
    pub fn request_update(
        &self,
        settings: ShieldProtectionSettings,
    ) -> Result<Receiver<Result<(), ShieldSettingsCommandError>>, ShieldSettingsCommandError> {
        let (reply, result) = mpsc::sync_channel(1);
        self.sender
            .send(ShieldSettingsCommand::Update { settings, reply })
            .map_err(|_| ShieldSettingsCommandError::Unavailable)?;
        Ok(result)
    }
}

/// Receiver owned by the Shell session supervisor integration.
pub struct ShieldSettingsReceiver {
    receiver: Receiver<ShieldSettingsCommand>,
}

impl ShieldSettingsReceiver {
    /// Applies all currently queued requests through the supplied trusted handler.
    pub fn process_pending(
        &self,
        mut apply: impl FnMut(ShieldProtectionSettings) -> Result<(), ()>,
    ) {
        while let Ok(command) = self.receiver.try_recv() {
            match command {
                ShieldSettingsCommand::Update { settings, reply } => {
                    let result = apply(settings)
                        .map_err(|_| ShieldSettingsCommandError::TransitionFailed);
                    let _ = reply.send(result);
                }
            }
        }
    }
}

/// Creates the private Settings-to-Shell command capability.
pub fn shield_settings_channel() -> (ShieldSettingsController, ShieldSettingsReceiver) {
    let (sender, receiver) = mpsc::channel();
    (
        ShieldSettingsController { sender },
        ShieldSettingsReceiver { receiver },
    )
}
