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
use std::time::{Duration, Instant};

use aurea_desktop_api::{
    application::{
        ApplicationCapability, AuthenticatedApplication, AuthenticatedUnixCallerResolver,
        CapabilityRequest, PermissionBroker, PermissionDecision, PermissionScope,
        UnixPeerCredentials,
    },
    clipboard::{
        ApplicationClipboard, CLIPBOARD_TRANSFER_IDLE_TIMEOUT, ClipboardClientId, ClipboardError,
        ClipboardHistoryEntry, ClipboardHistoryEntryId, ClipboardHistoryQuery, ClipboardMimeType,
        ClipboardOffer, ClipboardOfferId, ClipboardProvider, ClipboardReadStream,
        ClipboardTransferEvent, ClipboardTransferSender, ClipboardWriteOffer, ClipboardWriteSource,
        MAX_CLIPBOARD_CHUNK_BYTES, clipboard_read_stream,
    },
};

use crate::ClipboardService;

/// Trusted broker hook. Implementations must authenticate the application
/// identity and check the current grant on every call, not cache consent.
pub trait ClipboardApplicationAuthorizer: Send + Sync {
    fn authorize(&self, capability: ApplicationCapability) -> Result<(), ClipboardError>;
}

/// Adapter to AureaOS's authoritative permission broker. It checks the
/// installed manifest declaration and the current grant for every operation.
pub struct BrokerClipboardAuthorizer {
    broker: Arc<dyn PermissionBroker>,
    caller: AuthenticatedApplication,
}

impl BrokerClipboardAuthorizer {
    pub fn new(broker: Arc<dyn PermissionBroker>, caller: AuthenticatedApplication) -> Self {
        Self { broker, caller }
    }
}

impl ClipboardApplicationAuthorizer for BrokerClipboardAuthorizer {
    fn authorize(&self, capability: ApplicationCapability) -> Result<(), ClipboardError> {
        if !self.caller.declares(capability) {
            return Err(ClipboardError::PermissionDenied);
        }
        match self.broker.has_active_grant(&self.caller, capability) {
            Ok(true) => return Ok(()),
            Ok(false) => {}
            Err(aurea_desktop_api::application::PermissionBrokerError::PermissionDenied) => {
                return Err(ClipboardError::PermissionDenied);
            }
            Err(_) => return Err(ClipboardError::ProviderUnavailable),
        }

        let purpose = match capability {
            ApplicationCapability::ClipboardRead => "Read the current shared clipboard selection",
            ApplicationCapability::ClipboardWrite => {
                "Publish content to the shared system clipboard"
            }
            ApplicationCapability::ClipboardHistoryRead => "Read retained clipboard history",
            ApplicationCapability::ClipboardHistoryClear => "Clear retained clipboard history",
            _ => return Err(ClipboardError::PermissionDenied),
        };
        let request = CapabilityRequest {
            capability,
            scope: PermissionScope::Session,
            purpose: purpose.to_owned(),
        };
        match self.broker.request_capability(&self.caller, request) {
            Ok(PermissionDecision::Granted) => Ok(()),
            Ok(PermissionDecision::Denied) => Err(ClipboardError::PermissionDenied),
            Ok(PermissionDecision::RequiresUserConsent) => Err(ClipboardError::PermissionRequired),
            Err(aurea_desktop_api::application::PermissionBrokerError::PermissionDenied) => {
                Err(ClipboardError::PermissionDenied)
            }
            Err(_) => Err(ClipboardError::ProviderUnavailable),
        }
    }
}

/// Revalidates the write capability while an application-owned source is
/// streaming. Its history snapshot wraps the source's independent lease too.
struct AuthorizedWriteSource {
    source: Arc<dyn ClipboardWriteSource>,
    authorizer: Arc<dyn ClipboardApplicationAuthorizer>,
}

impl ClipboardWriteSource for AuthorizedWriteSource {
    fn stream(
        &self,
        mime_type: &ClipboardMimeType,
        sink: ClipboardTransferSender,
    ) -> Result<(), ClipboardError> {
        self.authorizer
            .authorize(ApplicationCapability::ClipboardWrite)?;
        let (producer_sender, producer_stream) = clipboard_read_stream();
        let source = Arc::clone(&self.source);
        let mime_type = mime_type.clone();
        let worker_sender = producer_sender.clone();
        thread::Builder::new()
            .name("aurea-clipboard-authorized-source".to_owned())
            .spawn(move || {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    source.stream(&mime_type, worker_sender.clone())
                }));
                match result {
                    Ok(Ok(())) => {
                        let _ = worker_sender.finish();
                    }
                    Ok(Err(error)) => {
                        let _ = worker_sender.fail(error);
                    }
                    Err(_) => {
                        let _ = worker_sender.fail(ClipboardError::TransportFailure);
                    }
                }
            })
            .map_err(|_| ClipboardError::TransportFailure)?;

        let mut last_progress = Instant::now();
        loop {
            if sink.is_cancelled() {
                let _ = producer_sender.cancel(ClipboardError::TransferClosed);
                return Err(ClipboardError::TransferClosed);
            }
            match producer_stream.recv_timeout(Duration::from_millis(100)) {
                Ok(ClipboardTransferEvent::Chunk(chunk)) => {
                    if let Err(error) = self
                        .authorizer
                        .authorize(ApplicationCapability::ClipboardWrite)
                    {
                        // Revocation must stop the producer as well as deny
                        // delivery of this chunk. Otherwise a source that keeps
                        // producing can remain blocked on the abandoned relay.
                        let _ = producer_sender.cancel(error);
                        self.source.cancel();
                        return Err(error);
                    }
                    if let Err(error) = sink.send_chunk(chunk) {
                        let _ = producer_sender.cancel(ClipboardError::TransferClosed);
                        self.source.cancel();
                        return Err(error);
                    }
                    last_progress = Instant::now();
                }
                Ok(ClipboardTransferEvent::Finished) => return Ok(()),
                Ok(ClipboardTransferEvent::Failed(error)) => return Err(error),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    if last_progress.elapsed() >= CLIPBOARD_TRANSFER_IDLE_TIMEOUT {
                        let _ = producer_sender.cancel(ClipboardError::TransportFailure);
                        self.source.cancel();
                        return Err(ClipboardError::TransportFailure);
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    self.source.cancel();
                    return Err(ClipboardError::TransferClosed);
                }
            }
        }
    }

    fn cancel(&self) {
        self.source.cancel();
    }

    fn history_snapshot(&self) -> Option<Arc<dyn ClipboardWriteSource>> {
        let source = self.source.history_snapshot()?;
        Some(Arc::new(Self {
            source,
            authorizer: Arc::clone(&self.authorizer),
        }))
    }

    fn is_valid(&self) -> bool {
        self.source.is_valid()
    }
}

/// Application-scoped facade. The client ID is issued by the trusted provider;
/// the authorizer binds each call to the authenticated application principal.
pub struct AuthorizedApplicationClipboard {
    service: Arc<ClipboardService>,
    client: ClipboardClientId,
    authorizer: Arc<dyn ClipboardApplicationAuthorizer>,
}

impl AuthorizedApplicationClipboard {
    /// Registers an application-scoped provider client and binds it to the
    /// already-authenticated permission authorizer.
    pub fn register(
        service: Arc<ClipboardService>,
        authorizer: Arc<dyn ClipboardApplicationAuthorizer>,
    ) -> Result<Self, ClipboardError> {
        let client = service.register_client()?;
        Ok(Self {
            service,
            client,
            authorizer,
        })
    }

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

    /// Creates an application facade from credentials obtained by a trusted
    /// Unix-domain transport from the accepted socket's SO_PEERCRED record.
    ///
    /// The caller must never populate `peer` from request bytes. The resolver
    /// binds PID/UID/GID and process start time to one active session and one
    /// installed application; every Clipboard operation then rechecks the
    /// authoritative permission broker.
    pub fn register_authenticated_unix_peer(
        service: Arc<ClipboardService>,
        resolver: &AuthenticatedUnixCallerResolver,
        peer: UnixPeerCredentials,
        permissions: Arc<dyn PermissionBroker>,
    ) -> Result<Self, ClipboardError> {
        let caller = resolver
            .resolve(peer)
            .map_err(|_| ClipboardError::PermissionDenied)?;
        let authorizer = Arc::new(BrokerClipboardAuthorizer::new(permissions, caller));
        Self::register(service, authorizer)
    }

    fn authorize(&self, capability: ApplicationCapability) -> Result<(), ClipboardError> {
        self.authorizer.authorize(capability)
    }
}

impl Drop for AuthorizedApplicationClipboard {
    fn drop(&mut self) {
        self.service.unregister_client(self.client);
    }
}

impl ApplicationClipboard for AuthorizedApplicationClipboard {
    fn write(
        &self,
        offer: ClipboardWriteOffer,
        source: Arc<dyn ClipboardWriteSource>,
    ) -> Result<ClipboardOfferId, ClipboardError> {
        self.authorize(ApplicationCapability::ClipboardWrite)?;
        let source: Arc<dyn ClipboardWriteSource> = Arc::new(AuthorizedWriteSource {
            source,
            authorizer: Arc::clone(&self.authorizer),
        });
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
        let offer = self
            .service
            .snapshot()
            .offer
            .ok_or(ClipboardError::ProviderUnavailable)?;
        let source = self.service.read_for(self.client, offer.id(), mime_type)?;
        relay_authorized_stream(
            source,
            Arc::clone(&self.authorizer),
            ApplicationCapability::ClipboardRead,
        )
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
        let authorizer = Arc::clone(&self.authorizer);
        thread::Builder::new()
            .name("aurea-clipboard-history-read".to_owned())
            .spawn(move || {
                for chunk in payload.chunks(MAX_CLIPBOARD_CHUNK_BYTES) {
                    if sender.is_cancelled() {
                        return;
                    }
                    if let Err(error) =
                        authorizer.authorize(ApplicationCapability::ClipboardHistoryRead)
                    {
                        let _ = sender.fail(error);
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    struct RevokeOnSecondCheck {
        checks: AtomicUsize,
    }

    impl ClipboardApplicationAuthorizer for RevokeOnSecondCheck {
        fn authorize(&self, _capability: ApplicationCapability) -> Result<(), ClipboardError> {
            if self.checks.fetch_add(1, Ordering::AcqRel) == 0 {
                Ok(())
            } else {
                Err(ClipboardError::PermissionDenied)
            }
        }
    }

    struct CancellationObservedSource {
        cancelled: Arc<AtomicBool>,
    }

    impl ClipboardWriteSource for CancellationObservedSource {
        fn stream(
            &self,
            _mime_type: &ClipboardMimeType,
            sink: ClipboardTransferSender,
        ) -> Result<(), ClipboardError> {
            sink.send_chunk(vec![1])?;
            Ok(())
        }

        fn cancel(&self) {
            self.cancelled.store(true, Ordering::Release);
        }
    }

    #[test]
    fn write_revocation_cancels_the_application_source_mid_transfer() {
        let cancelled = Arc::new(AtomicBool::new(false));
        let original: Arc<dyn ClipboardWriteSource> =
            Arc::new(CancellationObservedSource {
                cancelled: Arc::clone(&cancelled),
            });
        let guarded = AuthorizedWriteSource {
            source: original,
            authorizer: Arc::new(RevokeOnSecondCheck {
                checks: AtomicUsize::new(0),
            }),
        };
        let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();
        let (sink, _stream) = clipboard_read_stream();

        assert_eq!(
            guarded.stream(&mime, sink),
            Err(ClipboardError::PermissionDenied)
        );
        assert!(cancelled.load(Ordering::Acquire));
    }
}

/// Relays an already-authorized current-selection stream while rechecking the
/// grant for every delivered chunk. Revocation therefore stops an in-flight
/// application read instead of relying on the initial authorization result.
fn relay_authorized_stream(
    source: ClipboardReadStream,
    authorizer: Arc<dyn ClipboardApplicationAuthorizer>,
    capability: ApplicationCapability,
) -> Result<ClipboardReadStream, ClipboardError> {
    let (sender, stream) = clipboard_read_stream();
    thread::Builder::new()
        .name("aurea-clipboard-authorized-relay".to_owned())
        .spawn(move || {
            let mut last_progress = Instant::now();
            loop {
                if sender.is_cancelled() {
                    return;
                }
                match source.recv_timeout(Duration::from_millis(100)) {
                    Ok(ClipboardTransferEvent::Chunk(chunk)) => {
                        if let Err(error) = authorizer.authorize(capability) {
                            let _ = sender.fail(error);
                            return;
                        }
                        if sender.send_chunk(chunk).is_err() {
                            return;
                        }
                        last_progress = Instant::now();
                    }
                    Ok(ClipboardTransferEvent::Finished) => {
                        let _ = sender.finish();
                        return;
                    }
                    Ok(ClipboardTransferEvent::Failed(error)) => {
                        let _ = sender.fail(error);
                        return;
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                        if last_progress.elapsed() >= CLIPBOARD_TRANSFER_IDLE_TIMEOUT {
                            let _ = sender.fail(ClipboardError::TransportFailure);
                            return;
                        }
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                        let _ = sender.fail(ClipboardError::TransferClosed);
                        return;
                    }
                }
            }
        })
        .map_err(|_| ClipboardError::TransportFailure)?;
    Ok(stream)
}
