// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! In-process clipboard provider core.
//!
//! The compositor authenticates native Wayland clients and maps their identities
//! to provider-issued capabilities. This service owns per-client grants, offer
//! ownership, transfer limits and cancellation; it never exposes Wayland types.

use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, Sender, SyncSender, TrySendError};
use std::sync::{
    Arc, Mutex, RwLock,
    atomic::{AtomicU64, Ordering},
};
use std::thread;

mod application;
mod history;
pub mod ipc;
mod state;
mod transfer;

pub use application::{
    AuthorizedApplicationClipboard, BrokerClipboardAuthorizer, ClipboardApplicationAuthorizer,
};
pub use history::{
    ClipboardHistoryEngine, ClipboardHistoryStore, HISTORY_CAPTURE_QUEUE_CAPACITY,
    HistoryPersistenceMode, HistoryRecovery, HistoryRepresentation, MAX_HISTORY_QUERY_ENTRIES,
    MAX_HISTORY_REPRESENTATIONS, NewHistoryEntry, StorageClipboardHistoryStore,
    VolatileClipboardHistoryStore,
};
use state::{ActiveOffer, ClientPermissions, State};
use transfer::{ActiveTransfer, ActiveTransferGuard};

use aurea_desktop_api::clipboard::{
    ClipboardClientEvent, ClipboardClientId, ClipboardError, ClipboardHistoryEntry,
    ClipboardHistoryEntryId, ClipboardHistoryPolicy, ClipboardHistoryQuery, ClipboardMimeType,
    ClipboardOffer, ClipboardOfferId, ClipboardPermission, ClipboardProvider, ClipboardReadStream,
    ClipboardSelectionEvent, ClipboardSnapshot, ClipboardWriteOffer, ClipboardWriteSource,
    clipboard_read_stream,
};

/// Maximum concurrent clipboard reads serviced by worker threads.
pub const MAX_ACTIVE_CLIPBOARD_TRANSFERS: usize = 8;

/// Authoritative in-process clipboard state for one logged-in desktop session.
///
/// The provider never stores payload bytes: an offer retains a source capable
/// of streaming the requested MIME representation on demand. Replacing or
/// clearing an offer releases the previous source as soon as active transfers
/// finish their own source reference.
pub struct ClipboardService {
    state: RwLock<State>,
    next_offer: AtomicU64,
    next_client: AtomicU64,
    active_transfers: Arc<Mutex<HashMap<u64, ActiveTransfer>>>,
    next_transfer: AtomicU64,
    client_event_subscribers: Mutex<Vec<Sender<ClipboardClientEvent>>>,
    selection_event_subscribers: Mutex<Vec<SyncSender<ClipboardSelectionEvent>>>,
    selection_revision: AtomicU64,
    history: Mutex<Option<ClipboardHistoryEngine>>,
}

impl Default for ClipboardService {
    fn default() -> Self {
        Self::new()
    }
}

impl ClipboardService {
    pub fn new() -> Self {
        Self {
            state: RwLock::new(State {
                active: None,
                read_permission: ClipboardPermission::PromptRequired,
                write_permission: ClipboardPermission::Granted,
                clients: HashMap::new(),
            }),
            next_offer: AtomicU64::new(1),
            next_client: AtomicU64::new(1),
            active_transfers: Arc::new(Mutex::new(HashMap::new())),
            next_transfer: AtomicU64::new(1),
            client_event_subscribers: Mutex::new(Vec::new()),
            selection_event_subscribers: Mutex::new(Vec::new()),
            selection_revision: AtomicU64::new(0),
            history: Mutex::new(None),
        }
    }

    /// Installs the session history engine. Storage recovery is completed
    /// before the engine becomes visible to clipboard writers.
    pub fn configure_history(
        &self,
        policy: ClipboardHistoryPolicy,
        store: Arc<dyn ClipboardHistoryStore>,
    ) -> Result<(), ClipboardError> {
        let engine = ClipboardHistoryEngine::new(policy, store)?;
        *self
            .history
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(engine);
        Ok(())
    }

    /// Updates history preferences without changing the current selection.
    pub fn set_history_policy(&self, policy: ClipboardHistoryPolicy) -> Result<(), ClipboardError> {
        let history = self
            .history
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let engine = history
            .as_ref()
            .ok_or(ClipboardError::ProviderUnavailable)?;
        engine.set_policy(policy)
    }

    /// Returns bounded history metadata through the trusted service boundary.
    /// The application IPC adapter must authorize callers before reaching here.
    pub fn history(
        &self,
        query: ClipboardHistoryQuery,
    ) -> Result<Vec<ClipboardHistoryEntry>, ClipboardError> {
        let history = self
            .history
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        history
            .as_ref()
            .ok_or(ClipboardError::ProviderUnavailable)?
            .list(query)
    }

    /// Reads one retained representation. Callers must pass through the
    /// application permission broker; the store is never exposed to clients.
    pub fn read_history(
        &self,
        entry: ClipboardHistoryEntryId,
        mime_type: &ClipboardMimeType,
    ) -> Result<Vec<u8>, ClipboardError> {
        let history = self
            .history
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        history
            .as_ref()
            .ok_or(ClipboardError::ProviderUnavailable)?
            .read(entry, mime_type)
    }

    /// Clears retained history without clearing the active clipboard selection.
    pub fn clear_history(&self) -> Result<(), ClipboardError> {
        let history = self
            .history
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        history
            .as_ref()
            .ok_or(ClipboardError::ProviderUnavailable)?
            .clear()
    }

    fn enqueue_history_capture(
        &self,
        source: Arc<dyn ClipboardWriteSource>,
        mime_types: Vec<ClipboardMimeType>,
        classification: aurea_desktop_api::clipboard::ClipboardContentClassification,
    ) {
        let history = self
            .history
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(engine) = history.as_ref() {
            // Capture is best-effort and bounded. A queue/storage failure must
            // never turn a successful clipboard write into a failed write.
            let _ = engine.capture(source, mime_types, classification);
        }
    }

    /// Updates the trusted session policy and returns whether it changed.
    pub fn set_permissions(&self, read: ClipboardPermission, write: ClipboardPermission) -> bool {
        let (revoked_source, revoke_reads) = {
            let mut state = self
                .state
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if state.read_permission == read && state.write_permission == write {
                return false;
            }
            let revoke_reads = state.read_permission == ClipboardPermission::Granted
                && read != ClipboardPermission::Granted;
            state.read_permission = read;
            state.write_permission = write;

            // A source must not remain active after its write capability is
            // withdrawn. Read access is independent and does not erase content.
            let revoked_source = if write != ClipboardPermission::Granted {
                state.active.take()
            } else {
                None
            };
            (revoked_source, revoke_reads)
        };

        let revoked_offer = revoked_source.as_ref().map(|offer| offer.id);
        // Stop data delivery before notifying the Wayland source. Otherwise an
        // EOF caused by source cancellation could race and look like success.
        if revoke_reads {
            self.cancel_transfers(None, ClipboardError::PermissionDenied);
        }
        if let Some(offer) = revoked_offer {
            self.cancel_transfers(Some(offer), ClipboardError::PermissionDenied);
        }
        if let Some(source) = revoked_source {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                source.source.cancel();
            }));
        }
        if revoked_offer.is_some() {
            self.publish_selection_event();
        }
        true
    }

    /// Subscribes to client lifecycle and permission changes for Shell policy UI.
    pub fn subscribe_client_events(&self) -> Receiver<ClipboardClientEvent> {
        let (sender, receiver) = mpsc::channel();
        self.client_event_subscribers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(sender);
        receiver
    }

    /// A one-slot channel coalesces bursts: the receiver always refreshes
    /// from the provider snapshot, so an already-pending wake-up is sufficient.
    pub fn subscribe_selection_events(&self) -> Receiver<ClipboardSelectionEvent> {
        let (sender, receiver) = mpsc::sync_channel(1);
        self.selection_event_subscribers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(sender);
        receiver
    }

    fn publish_selection_event(&self) {
        let revision = self
            .selection_revision
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |value| {
                value.checked_add(1)
            })
            .map(|previous| previous + 1)
            .unwrap_or(u64::MAX);
        let event = ClipboardSelectionEvent { revision };
        self.selection_event_subscribers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .retain(|subscriber| match subscriber.try_send(event) {
                Ok(()) | Err(TrySendError::Full(_)) => true,
                Err(TrySendError::Disconnected(_)) => false,
            });
    }

    fn publish_client_event(&self, event: ClipboardClientEvent) {
        self.client_event_subscribers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .retain(|subscriber| subscriber.send(event).is_ok());
    }

    fn lookup_client_permissions(
        state: &State,
        client: ClipboardClientId,
    ) -> Result<ClientPermissions, ClipboardError> {
        state
            .clients
            .get(&client)
            .copied()
            .ok_or(ClipboardError::PermissionDenied)
    }

    fn cancel_client_transfers(&self, client: ClipboardClientId, error: ClipboardError) {
        let senders = {
            let transfers = self
                .active_transfers
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            transfers
                .values()
                .filter(|transfer| transfer.client == Some(client))
                .map(|transfer| transfer.sender.clone())
                .collect::<Vec<_>>()
        };
        for sender in senders {
            let _ = sender.cancel(error);
        }
    }

    fn permission_error(permission: ClipboardPermission) -> Result<(), ClipboardError> {
        match permission {
            ClipboardPermission::Granted => Ok(()),
            ClipboardPermission::PromptRequired => Err(ClipboardError::PermissionRequired),
            ClipboardPermission::Denied => Err(ClipboardError::PermissionDenied),
            ClipboardPermission::Unavailable => Err(ClipboardError::ProviderUnavailable),
        }
    }

    fn next_id(&self) -> Result<ClipboardOfferId, ClipboardError> {
        let value = self
            .next_offer
            .try_update(Ordering::AcqRel, Ordering::Acquire, |current| {
                current.checked_add(1)
            })
            .map(|previous| previous + 1)
            .map_err(|_| ClipboardError::TransportFailure)?;
        Ok(ClipboardOfferId::from_provider(value))
    }

    fn prune_invalid_offer(&self, expected: Option<ClipboardOfferId>) {
        let candidate = {
            let state = self
                .state
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            state.active.as_ref().and_then(|offer| {
                expected
                    .is_none_or(|id| id == offer.id)
                    .then(|| (offer.id, Arc::clone(&offer.source)))
            })
        };

        let Some((id, source)) = candidate else {
            return;
        };
        let valid = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| source.is_valid()))
            .unwrap_or(false);
        if valid {
            return;
        }

        let removed = {
            let mut state = self
                .state
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if state.active.as_ref().is_some_and(|offer| offer.id == id) {
                state.active.take()
            } else {
                None
            }
        };

        if let Some(removed) = removed {
            self.cancel_transfers(Some(id), ClipboardError::ProviderUnavailable);
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                removed.source.cancel();
            }));
            self.publish_selection_event();
        }
    }

    fn read_internal(
        &self,
        offer_id: ClipboardOfferId,
        mime_type: &ClipboardMimeType,
        client: Option<ClipboardClientId>,
    ) -> Result<ClipboardReadStream, ClipboardError> {
        self.prune_invalid_offer(Some(offer_id));
        let source = {
            let state = self
                .state
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(client) = client {
                let permissions = Self::lookup_client_permissions(&state, client)?;
                Self::permission_error(permissions.read)?;
            } else {
                Self::permission_error(state.read_permission)?;
            }
            let offer = state
                .active
                .as_ref()
                .ok_or(ClipboardError::ProviderUnavailable)?;
            if offer.id != offer_id {
                return Err(ClipboardError::OfferChanged);
            }
            if !offer.metadata.supports(mime_type) {
                return Err(ClipboardError::UnsupportedMimeType);
            }
            Arc::clone(&offer.source)
        };

        let (sender, stream) = clipboard_read_stream();
        let transfer_id = self
            .next_transfer
            .try_update(Ordering::AcqRel, Ordering::Acquire, |current| {
                current.checked_add(1)
            })
            .map(|previous| previous + 1)
            .map_err(|_| ClipboardError::TransportFailure)?;
        {
            let mut transfers = self
                .active_transfers
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if transfers.len() >= MAX_ACTIVE_CLIPBOARD_TRANSFERS {
                return Err(ClipboardError::TooManyTransfers);
            }
            transfers.insert(
                transfer_id,
                ActiveTransfer {
                    offer: offer_id,
                    client,
                    sender: sender.clone(),
                },
            );
        }

        // Recheck after registration to close the race with a concurrent
        // permission revocation or offer replacement.
        let validation = {
            let state = self
                .state
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let permission = if let Some(client) = client {
                Self::lookup_client_permissions(&state, client)
                    .and_then(|permissions| Self::permission_error(permissions.read))
            } else {
                Self::permission_error(state.read_permission)
            };
            permission.and_then(|()| {
                let active = state
                    .active
                    .as_ref()
                    .ok_or(ClipboardError::ProviderUnavailable)?;
                if active.id != offer_id {
                    return Err(ClipboardError::OfferChanged);
                }
                Ok(())
            })
        };
        if let Err(error) = validation {
            self.active_transfers
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .remove(&transfer_id);
            let _ = sender.cancel(error);
            return Err(error);
        }

        let active_transfers = Arc::clone(&self.active_transfers);
        let mime_type = mime_type.clone();
        let worker_sender = sender.clone();
        let spawn_result = thread::Builder::new()
            .name("aurea-clipboard-read".to_owned())
            .spawn(move || {
                let _registration = ActiveTransferGuard {
                    transfers: active_transfers,
                    id: transfer_id,
                };
                let failure_sender = sender.clone();
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    source.stream(&mime_type, sender)
                }));
                match result {
                    Ok(Ok(())) => {
                        let _ = failure_sender.finish();
                    }
                    Ok(Err(error)) => {
                        let _ = failure_sender.fail(error);
                    }
                    Err(_) => {
                        let _ = failure_sender.fail(ClipboardError::TransportFailure);
                    }
                }
            });

        if spawn_result.is_err() {
            self.active_transfers
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .remove(&transfer_id);
            let _ = worker_sender.cancel(ClipboardError::TransportFailure);
            return Err(ClipboardError::TransportFailure);
        }
        Ok(stream)
    }

    fn cancel_transfers(&self, offer: Option<ClipboardOfferId>, error: ClipboardError) {
        let senders = {
            let transfers = self
                .active_transfers
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            transfers
                .values()
                .filter(|transfer| offer.is_none_or(|id| transfer.offer == id))
                .map(|transfer| transfer.sender.clone())
                .collect::<Vec<_>>()
        };

        for sender in senders {
            let _ = sender.cancel(error);
        }
    }
}

impl ClipboardProvider for ClipboardService {
    fn subscribe_selection_events(&self) -> Receiver<ClipboardSelectionEvent> {
        ClipboardService::subscribe_selection_events(self)
    }

    fn register_client(&self) -> Result<ClipboardClientId, ClipboardError> {
        let client_value = self
            .next_client
            .try_update(Ordering::AcqRel, Ordering::Acquire, |current| {
                current.checked_add(1)
            })
            .map(|previous| previous + 1)
            .map_err(|_| ClipboardError::TransportFailure)?;
        let id = ClipboardClientId::from_provider(client_value);
        let mut state = self
            .state
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.clients.insert(
            id,
            ClientPermissions {
                read: ClipboardPermission::Granted,
                write: ClipboardPermission::Granted,
            },
        );
        drop(state);
        self.publish_client_event(ClipboardClientEvent::Connected { client: id });
        Ok(id)
    }

    fn unregister_client(&self, client: ClipboardClientId) {
        let removed = {
            let mut state = self
                .state
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            state.clients.remove(&client);
            if state
                .active
                .as_ref()
                .is_some_and(|offer| offer.owner == Some(client))
            {
                state.active.take()
            } else {
                None
            }
        };
        self.cancel_client_transfers(client, ClipboardError::PermissionDenied);
        if let Some(offer) = removed {
            self.cancel_transfers(Some(offer.id), ClipboardError::PermissionDenied);
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                offer.source.cancel();
            }));
            self.publish_selection_event();
        }
        self.publish_client_event(ClipboardClientEvent::Disconnected { client });
    }

    fn client_permissions(
        &self,
        client: ClipboardClientId,
    ) -> Result<(ClipboardPermission, ClipboardPermission), ClipboardError> {
        let state = self
            .state
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let permissions = Self::lookup_client_permissions(&state, client)?;
        Ok((permissions.read, permissions.write))
    }

    fn set_client_permissions(
        &self,
        client: ClipboardClientId,
        read: ClipboardPermission,
        write: ClipboardPermission,
    ) -> Result<bool, ClipboardError> {
        let (changed, revoked_offer) = {
            let mut state = self
                .state
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let current = Self::lookup_client_permissions(&state, client)?;
            if current.read == read && current.write == write {
                return Ok(false);
            }
            let Some(permissions) = state.clients.get_mut(&client) else {
                return Err(ClipboardError::PermissionDenied);
            };
            permissions.read = read;
            permissions.write = write;
            let revoked_offer = if write != ClipboardPermission::Granted
                && state
                    .active
                    .as_ref()
                    .is_some_and(|offer| offer.owner == Some(client))
            {
                state.active.take()
            } else {
                None
            };
            (true, revoked_offer)
        };

        if changed {
            if read != ClipboardPermission::Granted {
                self.cancel_client_transfers(client, ClipboardError::PermissionDenied);
            }
            if let Some(offer) = revoked_offer {
                self.cancel_transfers(Some(offer.id), ClipboardError::PermissionDenied);
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    offer.source.cancel();
                }));
                self.publish_selection_event();
            }
            self.publish_client_event(ClipboardClientEvent::PermissionsChanged {
                client,
                read,
                write,
            });
        }
        Ok(changed)
    }

    fn client_can_read(&self, client: ClipboardClientId) -> bool {
        self.state
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clients
            .get(&client)
            .is_some_and(|permissions| permissions.read == ClipboardPermission::Granted)
    }

    fn write_for(
        &self,
        client: ClipboardClientId,
        offer: ClipboardWriteOffer,
        source: Arc<dyn ClipboardWriteSource>,
    ) -> Result<ClipboardOfferId, ClipboardError> {
        let history_source = Arc::clone(&source);
        let history_mime_types = offer.mime_types().to_vec();
        let history_classification = offer.classification();
        let (id, previous) = {
            let mut state = self
                .state
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let permissions = Self::lookup_client_permissions(&state, client)?;
            Self::permission_error(permissions.write)?;
            let id = self.next_id()?;
            let metadata = ClipboardOffer::new(id, offer.mime_types().to_vec())?;
            let previous = state.active.replace(ActiveOffer {
                id,
                owner: Some(client),
                metadata,
                classification: offer.classification(),
                source,
            });
            (id, previous)
        };

        if let Some(previous) = previous {
            self.cancel_transfers(Some(previous.id), ClipboardError::OfferChanged);
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                previous.source.cancel();
            }));
        }
        self.publish_selection_event();
        if history_classification
            == aurea_desktop_api::clipboard::ClipboardContentClassification::General
        {
            // Snapshot acquisition is an optional history concern. A buggy or
            // unavailable snapshot implementation must never unwind the live
            // Wayland selection publication that has already succeeded.
            let history_source = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                history_source.history_snapshot()
            }))
            .unwrap_or(None);
            if let Some(history_source) = history_source {
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    self.enqueue_history_capture(
                        history_source,
                        history_mime_types,
                        history_classification,
                    );
                }));
            }
        }
        Ok(id)
    }

    fn snapshot(&self) -> ClipboardSnapshot {
        self.prune_invalid_offer(None);
        let state = self
            .state
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        ClipboardSnapshot {
            offer: state.active.as_ref().map(|offer| offer.metadata.clone()),
            owner: state.active.as_ref().and_then(|offer| offer.owner),
            read_permission: state.read_permission,
            write_permission: state.write_permission,
        }
    }

    fn read(
        &self,
        offer_id: ClipboardOfferId,
        mime_type: &ClipboardMimeType,
    ) -> Result<ClipboardReadStream, ClipboardError> {
        self.read_internal(offer_id, mime_type, None)
    }

    fn read_for(
        &self,
        client: ClipboardClientId,
        offer_id: ClipboardOfferId,
        mime_type: &ClipboardMimeType,
    ) -> Result<ClipboardReadStream, ClipboardError> {
        self.read_internal(offer_id, mime_type, Some(client))
    }

    fn owned_offer(
        &self,
        client: ClipboardClientId,
    ) -> Result<Option<ClipboardOffer>, ClipboardError> {
        self.prune_invalid_offer(None);
        let state = self
            .state
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Self::lookup_client_permissions(&state, client)?;
        Ok(state
            .active
            .as_ref()
            .filter(|offer| offer.owner == Some(client))
            .map(|offer| offer.metadata.clone()))
    }

    fn write(
        &self,
        offer: ClipboardWriteOffer,
        source: Arc<dyn ClipboardWriteSource>,
    ) -> Result<ClipboardOfferId, ClipboardError> {
        let history_source = Arc::clone(&source);
        let history_mime_types = offer.mime_types().to_vec();
        let history_classification = offer.classification();
        let (id, previous) = {
            let mut state = self
                .state
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            Self::permission_error(state.write_permission)?;
            let id = self.next_id()?;
            let metadata = ClipboardOffer::new(id, offer.mime_types().to_vec())?;
            let previous = state.active.replace(ActiveOffer {
                id,
                owner: None,
                metadata,
                classification: offer.classification(),
                source,
            });
            (id, previous)
        };

        // Never invoke application-owned callbacks while holding service state.
        if let Some(previous) = previous {
            self.cancel_transfers(Some(previous.id), ClipboardError::OfferChanged);
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                previous.source.cancel();
            }));
        }
        self.publish_selection_event();
        self.enqueue_history_capture(history_source, history_mime_types, history_classification);
        Ok(id)
    }

    fn clear(&self) -> Result<(), ClipboardError> {
        let previous = {
            let mut state = self
                .state
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            // Clearing is a revocation/cleanup operation, not a new write.
            // It must remain available even after write permission is denied.
            state.active.take()
        };

        // Cancellation may call into an application or protocol adapter.
        // Keep it outside the lock to avoid re-entrant deadlocks.
        if let Some(previous) = previous {
            self.cancel_transfers(Some(previous.id), ClipboardError::OfferChanged);
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                previous.source.cancel();
            }));
            self.publish_selection_event();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
