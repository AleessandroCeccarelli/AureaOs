// SPDX-License-Identifier: GPL-3.0-or-later
//! Private in-process capability held by the active AureaOS Shell.

use std::sync::{Arc, Mutex};

use crate::{
    PowerAction, PowerBackend, PowerManager, PowerManagerError, PowerRequestSnapshot, Result,
};

/// Capability proving that the caller is the Shell instance wired by the
/// desktop composition root. The private fields prevent construction by
/// external D-Bus clients; this value must never cross an IPC boundary.
pub struct ShellConfirmationHandle<B> {
    manager: Arc<Mutex<PowerManager<B>>>,
}

impl<B> Clone for ShellConfirmationHandle<B> {
    fn clone(&self) -> Self {
        Self {
            manager: Arc::clone(&self.manager),
        }
    }
}

impl<B: PowerBackend> ShellConfirmationHandle<B> {
    pub(super) fn new(manager: Arc<Mutex<PowerManager<B>>>) -> Self {
        Self { manager }
    }

    /// Creates a power request from the trusted in-process Shell itself.
    pub fn request_action(&self, action: PowerAction) -> Result<PowerRequestSnapshot> {
        let mut manager = self
            .manager
            .lock()
            .map_err(|_| PowerManagerError::BackendUnavailable)?;
        manager.request_action("org.aureaos.Shell", action)
    }

    /// Confirms a request using the unforgeable in-process Shell capability.
    pub fn confirm_request(&self, request_id: &str) -> Result<PowerRequestSnapshot> {
        let mut manager = self
            .manager
            .lock()
            .map_err(|_| PowerManagerError::BackendUnavailable)?;
        manager.confirm_request(request_id, request_id, &InProcessShellAuthority)
    }

    /// Reads a request for the Shell confirmation surface.
    pub fn get_request(&self, request_id: &str) -> Result<PowerRequestSnapshot> {
        let mut manager = self
            .manager
            .lock()
            .map_err(|_| PowerManagerError::BackendUnavailable)?;
        manager.get_request(request_id, request_id, &InProcessShellAuthority)
    }

    /// Cancels a request from the trusted Shell surface.
    pub fn cancel_request(&self, request_id: &str) -> Result<PowerRequestSnapshot> {
        let mut manager = self
            .manager
            .lock()
            .map_err(|_| PowerManagerError::BackendUnavailable)?;
        manager.cancel_request(request_id, request_id, &InProcessShellAuthority)
    }
}

struct InProcessShellAuthority;

impl crate::ConfirmationAuthority for InProcessShellAuthority {
    fn is_authorized_shell(&self, confirmer: &str) -> bool {
        !confirmer.is_empty()
    }
}
