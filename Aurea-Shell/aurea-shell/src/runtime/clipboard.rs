// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! clipboard responsibilities for the Shell runtime.

use super::*;

    pub(crate) fn attach_clipboard_service(&mut self, service: Arc<ClipboardService>) {
        self.clipboard_service = Some(service);
    }

    /// Returns the shared clipboard provider handle for trusted Shell clients.
    pub fn clipboard_service(&self) -> Option<Arc<ClipboardService>> {
        self.clipboard_service.as_ref().map(Arc::clone)
    }

    /// Subscribes to clipboard client lifecycle and permission changes.
    ///
    /// The Shell can use this stream to present per-application clipboard
    /// permission controls without exposing the provider to client processes.
    pub fn subscribe_clipboard_client_events(
        &self,
    ) -> Option<std::sync::mpsc::Receiver<ClipboardClientEvent>> {
        self.clipboard_service
            .as_ref()
            .map(|service| service.subscribe_client_events())
    }

    /// Returns one application's current clipboard grants to trusted Shell UI.
    pub fn clipboard_client_permissions(
        &self,
        client: ClipboardClientId,
    ) -> Result<(ClipboardPermission, ClipboardPermission), ClipboardError> {
        let service = self
            .clipboard_service
            .as_ref()
            .ok_or(ClipboardError::ProviderUnavailable)?;
        aurea_desktop_api::clipboard::ClipboardProvider::client_permissions(
            service.as_ref(),
            client,
        )
    }

    /// Updates one application's clipboard grants from trusted Shell UI.
    pub fn set_clipboard_client_permissions(
        &self,
        client: ClipboardClientId,
        read: ClipboardPermission,
        write: ClipboardPermission,
    ) -> Result<bool, ClipboardError> {
        let service = self
            .clipboard_service
            .as_ref()
            .ok_or(ClipboardError::ProviderUnavailable)?;
        aurea_desktop_api::clipboard::ClipboardProvider::set_client_permissions(
            service.as_ref(),
            client,
            read,
            write,
        )
    }

    /// Shares the process-wide text provider with this Shell runtime.
