// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! Capability-checked application facade over the trusted clipboard provider.
//!
//! The facade is suitable for the authenticated application IPC adapter. It
//! never exposes the storage archive and re-authorizes every operation.

use std::sync::Arc;
use std::thread;

use aurea_desktop_api::{
    application::ApplicationCapability,
    clipboard::{
        ApplicationClipboard, ClipboardClientId, ClipboardError, ClipboardHistoryEntry,
        ClipboardHistoryEntryId, ClipboardHistoryQuery, ClipboardMimeType, ClipboardOffer,
        ClipboardOfferId, ClipboardProvider, ClipboardReadStream, ClipboardTransferEvent,
        ClipboardTransferSender, ClipboardWriteOffer, ClipboardWriteSource,
        MAX_CLIPBOARD_CHUNK_BYTES, clipboard_read_stream,
    },
};

use crate::ClipboardService;

/// Trusted broker hook. Implementations must authenticate the application
/// identity and check the current grant on every call, not cache consent.
pub trait ClipboardApplicationAuthorizer: Send + Sync {
    fn authorize(&self, capability: ApplicationCapability) -> Result<(), ClipboardError>;
}

/// Application-scoped facade. The client ID is issued by the trusted provider;
/// the authorizer binds each call to the authenticated application principal.
pub struct AuthorizedApplicationClipboard {
    service: Arc<ClipboardService>,
    client: ClipboardClientId,
    authorizer: Arc<dyn ClipboardApplicationAuthorizer>,
}

impl AuthorizedApplicationClipboard {
    pub fn new(
        service: Arc<ClipboardService>,
        client: ClipboardClientId,
        authorizer: Arc<dyn ClipboardApplicationAuthorizer>,
    ) -> Self {
        Self {
            service,
            client,
            authorizer,
        }
    }

    fn authorize(&self, capability: ApplicationCapability) -> Result<(), ClipboardError> {
        self.authorizer.authorize(capability)
    }
}

impl ApplicationClipboard for AuthorizedApplicationClipboard {
    fn write(
        &self,
        offer: ClipboardWriteOffer,
        source: Arc<dyn ClipboardWriteSource>,
    ) -> Result<ClipboardOfferId, ClipboardError> {
        self.authorize(ApplicationCapability::ClipboardWrite)?;
        self.service.write_for(self.client, offer, source)
    }

    fn current(&self) -> Result<Option<ClipboardOffer>, ClipboardError> {
        self.authorize(ApplicationCapability::ClipboardRead)?;
        let (read, _) = self.service.client_permissions(self.client)?;
        match read {
            aurea_desktop_api::clipboard::ClipboardPermission::Granted => {}
            aurea_desktop_api::clipboard::ClipboardPermission::PromptRequired => {
                return Err(ClipboardError::PermissionRequired);
            }
            aurea_desktop_api::clipboard::ClipboardPermission::Denied => {
                return Err(ClipboardError::PermissionDenied);
            }
            aurea_desktop_api::clipboard::ClipboardPermission::Unavailable => {
                return Err(ClipboardError::ProviderUnavailable);
            }
        }
        Ok(self.service.snapshot().offer)
    }

    fn read_current(
        &self,
        mime_type: &ClipboardMimeType,
    ) -> Result<ClipboardReadStream, ClipboardError> {
        self.authorize(ApplicationCapability::ClipboardRead)?;
        let offer = self.service.snapshot().offer.ok_or(ClipboardError::ProviderUnavailable)?;
        self.service.read_for(self.client, offer.id(), mime_type)
    }

    fn history(
        &self,
        query: ClipboardHistoryQuery,
    ) -> Result<Vec<ClipboardHistoryEntry>, ClipboardError> {
        self.authorize(ApplicationCapability::ClipboardHistoryRead)?;
        self.service.history(query)
    }

    fn read_history(
        &self,
        entry: ClipboardHistoryEntryId,
        mime_type: &ClipboardMimeType,
    ) -> Result<ClipboardReadStream, ClipboardError> {
        self.authorize(ApplicationCapability::ClipboardHistoryRead)?;
        let payload = self.service.read_history(entry, mime_type)?;
        let (sender, stream) = clipboard_read_stream();
        thread::Builder::new()
            .name("aurea-clipboard-history-read".to_owned())
            .spawn(move || {
                for chunk in payload.chunks(MAX_CLIPBOARD_CHUNK_BYTES) {
                    if sender.is_cancelled() {
                        return;
                    }
                    if sender.send_chunk(chunk.to_vec()).is_err() {
                        return;
                    }
                }
                let _ = sender.finish();
            })
            .map_err(|_| ClipboardError::TransportFailure)?;
        Ok(stream)
    }

    fn clear_history(&self) -> Result<(), ClipboardError> {
        self.authorize(ApplicationCapability::ClipboardHistoryClear)?;
        self.service.clear_history()
    }
}
