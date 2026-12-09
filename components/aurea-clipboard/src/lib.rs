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
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{
    Arc, Mutex, RwLock,
    atomic::{AtomicU64, Ordering},
};
use std::thread;

use aurea_desktop_api::clipboard::{
    ClipboardClientEvent, ClipboardClientId, ClipboardError, ClipboardMimeType, ClipboardOffer,
    ClipboardOfferId, ClipboardPermission, ClipboardProvider, ClipboardReadStream,
    ClipboardSnapshot, ClipboardTransferSender, ClipboardWriteOffer, ClipboardWriteSource,
    clipboard_read_stream,
};

/// Maximum concurrent clipboard reads serviced by worker threads.
pub const MAX_ACTIVE_CLIPBOARD_TRANSFERS: usize = 8;

struct ActiveTransfer {
    offer: ClipboardOfferId,
    client: Option<ClipboardClientId>,
    sender: ClipboardTransferSender,
}

#[derive(Clone, Copy)]
struct ClientPermissions {
    read: ClipboardPermission,
    write: ClipboardPermission,
}

struct ActiveTransferGuard {
    transfers: Arc<Mutex<HashMap<u64, ActiveTransfer>>>,
    id: u64,
}

impl Drop for ActiveTransferGuard {
    fn drop(&mut self) {
        self.transfers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&self.id);
    }
}

struct ActiveOffer {
    id: ClipboardOfferId,
    owner: Option<ClipboardClientId>,
    metadata: ClipboardOffer,
    source: Arc<dyn ClipboardWriteSource>,
}

#[derive(Default)]
struct State {
    active: Option<ActiveOffer>,
    read_permission: ClipboardPermission,
    write_permission: ClipboardPermission,
    clients: HashMap<ClipboardClientId, ClientPermissions>,
}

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
            }),
            next_offer: AtomicU64::new(1),
            next_client: AtomicU64::new(1),
            active_transfers: Arc::new(Mutex::new(HashMap::new())),
            next_transfer: AtomicU64::new(1),
            client_event_subscribers: Mutex::new(Vec::new()),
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
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |current| {
                current.checked_add(1)
            })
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
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |current| {
                current.checked_add(1)
            })
            .map_err(|_| ClipboardError::TransportFailure)?;
        {
            let mut transfers = self
                .active_transfers
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if transfers.len() >= MAX_ACTIVE_CLIPBOARD_TRANSFERS {
                return Err(ClipboardError::TransportFailure);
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
    fn register_client(&self) -> Result<ClipboardClientId, ClipboardError> {
        let client_value = self
            .next_client
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |current| {
                current.checked_add(1)
            })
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

    fn current_offer_owner(&self) -> Option<ClipboardClientId> {
        self.state
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .active
            .as_ref()
            .and_then(|offer| offer.owner)
    }

    fn write(
        &self,
        offer: ClipboardWriteOffer,
        source: Arc<dyn ClipboardWriteSource>,
    ) -> Result<ClipboardOfferId, ClipboardError> {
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
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurea_desktop_api::clipboard::{ClipboardTransferEvent, MAX_CLIPBOARD_CHUNK_BYTES};
    use std::{sync::atomic::AtomicUsize, time::Duration};

    struct BytesSource(Vec<u8>);

    impl ClipboardWriteSource for BytesSource {
        fn stream(
            &self,
            _mime_type: &ClipboardMimeType,
            sink: ClipboardTransferSender,
        ) -> Result<(), ClipboardError> {
            for chunk in self.0.chunks(MAX_CLIPBOARD_CHUNK_BYTES) {
                sink.send_chunk(chunk.to_vec())?;
            }
            Ok(())
        }
    }

    fn offer() -> ClipboardWriteOffer {
        ClipboardWriteOffer::new(vec![
            ClipboardMimeType::new("text/plain;charset=utf-8").unwrap(),
        ])
        .unwrap()
    }

    #[test]
    fn shell_subscribers_receive_client_lifecycle_and_permission_events() {
        let service = ClipboardService::new();
        let events = service.subscribe_client_events();
        let client = service.register_client().unwrap();

        assert_eq!(
            events.recv_timeout(Duration::from_secs(1)).unwrap(),
            ClipboardClientEvent::Connected { client }
        );

        service
            .set_client_permissions(
                client,
                ClipboardPermission::Denied,
                ClipboardPermission::Granted,
            )
            .unwrap();
        assert_eq!(
            events.recv_timeout(Duration::from_secs(1)).unwrap(),
            ClipboardClientEvent::PermissionsChanged {
                client,
                read: ClipboardPermission::Denied,
                write: ClipboardPermission::Granted,
            }
        );

        service.unregister_client(client);
        assert_eq!(
            events.recv_timeout(Duration::from_secs(1)).unwrap(),
            ClipboardClientEvent::Disconnected { client }
        );
    }

    #[test]
    fn clipboard_clients_receive_isolated_default_permissions() {
        let service = ClipboardService::new();
        let writer = service.register_client().unwrap();
        let reader = service.register_client().unwrap();

        assert!(service.client_can_read(writer));
        assert!(service.client_can_read(reader));

        let offer_id = service
            .write_for(writer, offer(), Arc::new(BytesSource(b"private".to_vec())))
            .unwrap();

        assert_eq!(
            service.set_client_permissions(
                reader,
                ClipboardPermission::Denied,
                ClipboardPermission::Granted,
            ),
            Ok(true)
        );
        assert!(!service.client_can_read(reader));
        assert!(service.client_can_read(writer));
        assert_eq!(
            service.client_permissions(reader),
            Ok((ClipboardPermission::Denied, ClipboardPermission::Granted))
        );
        assert_eq!(
            service.set_client_permissions(
                reader,
                ClipboardPermission::Granted,
                ClipboardPermission::Granted,
            ),
            Ok(true)
        );
        assert!(service.client_can_read(reader));

        service.unregister_client(writer);
        assert!(service.snapshot().offer.is_none());
        assert!(service.client_can_read(reader));
        assert!(matches!(
            service.set_client_permissions(
                writer,
                ClipboardPermission::Granted,
                ClipboardPermission::Granted,
            ),
            Err(ClipboardError::PermissionDenied)
        ));
        assert_ne!(offer_id.value(), 0);
    }

    #[test]
    fn revoking_a_client_write_grant_removes_only_its_offer() {
        let service = ClipboardService::new();
        let writer = service.register_client().unwrap();
        let other = service.register_client().unwrap();

        service
            .write_for(writer, offer(), Arc::new(BytesSource(vec![1])))
            .unwrap();
        assert_eq!(
            service.set_client_permissions(
                writer,
                ClipboardPermission::PromptRequired,
                ClipboardPermission::Denied,
            ),
            Ok(true)
        );
        assert!(service.snapshot().offer.is_none());

        assert_eq!(
            service.set_client_permissions(
                other,
                ClipboardPermission::Denied,
                ClipboardPermission::Granted,
            ),
            Ok(true)
        );
        assert!(!service.client_can_read(other));
        assert_eq!(
            service.set_client_permissions(
                other,
                ClipboardPermission::Granted,
                ClipboardPermission::Granted,
            ),
            Ok(true)
        );
        assert!(service.client_can_read(other));
        assert!(
            service
                .write_for(other, offer(), Arc::new(BytesSource(vec![2])))
                .is_ok()
        );
    }

    #[test]
    fn per_client_read_revocation_cancels_only_that_clients_active_transfer() {
        let service = ClipboardService::new();
        let writer = service.register_client().unwrap();
        let reader = service.register_client().unwrap();
        let id = service
            .write_for(writer, offer(), Arc::new(CancellationAwareSource))
            .unwrap();
        let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();
        let stream = service.read_for(reader, id, &mime).unwrap();

        service
            .set_client_permissions(
                reader,
                ClipboardPermission::Denied,
                ClipboardPermission::Granted,
            )
            .unwrap();

        assert_eq!(
            stream.recv_timeout(Duration::from_secs(1)).unwrap(),
            ClipboardTransferEvent::Failed(ClipboardError::PermissionDenied)
        );
        assert!(service.client_can_read(writer));
        assert!(!service.client_can_read(reader));
        assert_eq!(service.snapshot().offer.unwrap().id(), id);
    }

    #[test]
    fn writes_offer_and_reads_its_payload_asynchronously() {
        let service = ClipboardService::new();
        service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
        let id = service
            .write(
                offer(),
                Arc::new(BytesSource("AureaOS".as_bytes().to_vec())),
            )
            .unwrap();
        let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();
        let stream = service.read(id, &mime).unwrap();
        assert_eq!(
            stream.recv_timeout(Duration::from_secs(1)).unwrap(),
            ClipboardTransferEvent::Chunk(b"AureaOS".to_vec())
        );
        assert_eq!(
            stream.recv_timeout(Duration::from_secs(1)).unwrap(),
            ClipboardTransferEvent::Finished
        );
    }

    #[test]
    fn large_payload_is_streamed_in_bounded_chunks_without_truncation() {
        let service = ClipboardService::new();
        service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
        let payload = vec![0x5a; MAX_CLIPBOARD_CHUNK_BYTES * 20 + 17];
        let expected_len = payload.len();
        let id = service
            .write(offer(), Arc::new(BytesSource(payload)))
            .unwrap();
        let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();
        let stream = service.read(id, &mime).unwrap();

        let mut received = 0;
        loop {
            match stream.recv_timeout(Duration::from_secs(2)).unwrap() {
                ClipboardTransferEvent::Chunk(chunk) => {
                    assert!(!chunk.is_empty());
                    assert!(chunk.len() <= MAX_CLIPBOARD_CHUNK_BYTES);
                    received += chunk.len();
                }
                ClipboardTransferEvent::Finished => break,
                ClipboardTransferEvent::Failed(error) => panic!("transfer failed: {error:?}"),
            }
        }
        assert_eq!(received, expected_len);
    }

    struct FailingSource;

    impl ClipboardWriteSource for FailingSource {
        fn stream(
            &self,
            _mime_type: &ClipboardMimeType,
            _sink: ClipboardTransferSender,
        ) -> Result<(), ClipboardError> {
            Err(ClipboardError::TransportFailure)
        }
    }

    struct PanickingSource;

    impl ClipboardWriteSource for PanickingSource {
        fn stream(
            &self,
            _mime_type: &ClipboardMimeType,
            _sink: ClipboardTransferSender,
        ) -> Result<(), ClipboardError> {
            panic!("clipboard source panic fixture");
        }
    }

    #[test]
    fn source_panics_are_contained_as_transfer_failures() {
        let service = ClipboardService::new();
        service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
        let id = service.write(offer(), Arc::new(PanickingSource)).unwrap();
        let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();
        let stream = service.read(id, &mime).unwrap();

        assert_eq!(
            stream.recv_timeout(Duration::from_secs(1)).unwrap(),
            ClipboardTransferEvent::Failed(ClipboardError::TransportFailure)
        );
    }

    #[test]
    fn source_failure_is_delivered_as_a_terminal_transfer_event() {
        let service = ClipboardService::new();
        service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
        let id = service.write(offer(), Arc::new(FailingSource)).unwrap();
        let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();
        let stream = service.read(id, &mime).unwrap();

        assert_eq!(
            stream.recv_timeout(Duration::from_secs(1)).unwrap(),
            ClipboardTransferEvent::Failed(ClipboardError::TransportFailure)
        );
    }

    #[test]
    fn stale_offer_and_unsupported_mime_are_rejected() {
        let service = ClipboardService::new();
        service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
        let id = service
            .write(offer(), Arc::new(BytesSource(vec![1])))
            .unwrap();
        let mime = ClipboardMimeType::new("text/plain").unwrap();
        assert!(matches!(
            service.read(ClipboardOfferId::from_provider(id.value() + 1), &mime),
            Err(ClipboardError::OfferChanged)
        ));
        assert!(matches!(
            service.read(id, &mime),
            Err(ClipboardError::UnsupportedMimeType)
        ));
    }

    #[test]
    fn read_permission_is_enforced_and_revocation_takes_effect() {
        let service = ClipboardService::new();
        let id = service
            .write(offer(), Arc::new(BytesSource(vec![1])))
            .unwrap();
        let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();
        assert!(matches!(
            service.read(id, &mime),
            Err(ClipboardError::PermissionRequired)
        ));
        service.set_permissions(ClipboardPermission::Denied, ClipboardPermission::Granted);
        assert!(matches!(
            service.read(id, &mime),
            Err(ClipboardError::PermissionDenied)
        ));
    }

    struct CancellationAwareSource;

    impl ClipboardWriteSource for CancellationAwareSource {
        fn stream(
            &self,
            _mime_type: &ClipboardMimeType,
            sink: ClipboardTransferSender,
        ) -> Result<(), ClipboardError> {
            while !sink.is_cancelled() {
                std::thread::sleep(Duration::from_millis(2));
            }
            Err(ClipboardError::TransferClosed)
        }
    }

    #[test]
    fn read_permission_revocation_cancels_in_flight_transfer_without_erasing_offer() {
        let service = ClipboardService::new();
        service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
        let id = service
            .write(offer(), Arc::new(CancellationAwareSource))
            .unwrap();
        let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();
        let stream = service.read(id, &mime).unwrap();

        service.set_permissions(ClipboardPermission::Denied, ClipboardPermission::Granted);

        assert_eq!(
            stream.recv_timeout(Duration::from_secs(1)).unwrap(),
            ClipboardTransferEvent::Failed(ClipboardError::PermissionDenied)
        );
        assert_eq!(service.snapshot().offer.unwrap().id(), id);
    }

    #[test]
    fn replacing_an_offer_cancels_reads_of_the_previous_generation() {
        let service = ClipboardService::new();
        service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
        let id = service
            .write(offer(), Arc::new(CancellationAwareSource))
            .unwrap();
        let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();
        let stream = service.read(id, &mime).unwrap();

        service
            .write(offer(), Arc::new(CancellationAwareSource))
            .unwrap();

        assert_eq!(
            stream.recv_timeout(Duration::from_secs(1)).unwrap(),
            ClipboardTransferEvent::Failed(ClipboardError::OfferChanged)
        );
    }

    struct InvalidSource(Arc<AtomicUsize>);

    impl ClipboardWriteSource for InvalidSource {
        fn stream(
            &self,
            _mime_type: &ClipboardMimeType,
            _sink: ClipboardTransferSender,
        ) -> Result<(), ClipboardError> {
            Err(ClipboardError::ProviderUnavailable)
        }

        fn cancel(&self) {
            self.0.fetch_add(1, Ordering::AcqRel);
        }

        fn is_valid(&self) -> bool {
            false
        }
    }

    #[test]
    fn dead_wayland_sources_are_pruned_from_the_authoritative_snapshot() {
        let service = ClipboardService::new();
        service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
        let cancellations = Arc::new(AtomicUsize::new(0));
        service
            .write(offer(), Arc::new(InvalidSource(Arc::clone(&cancellations))))
            .unwrap();

        assert!(service.snapshot().offer.is_none());
        assert_eq!(cancellations.load(Ordering::Acquire), 1);
    }

    struct CancelTrackingSource(Arc<AtomicUsize>);

    impl ClipboardWriteSource for CancelTrackingSource {
        fn stream(
            &self,
            _mime_type: &ClipboardMimeType,
            _sink: ClipboardTransferSender,
        ) -> Result<(), ClipboardError> {
            Ok(())
        }

        fn cancel(&self) {
            self.0.fetch_add(1, Ordering::AcqRel);
        }
    }

    #[test]
    fn revoking_write_permission_clears_the_owned_source() {
        let service = ClipboardService::new();
        service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
        let cancellations = Arc::new(AtomicUsize::new(0));
        service
            .write(
                offer(),
                Arc::new(CancelTrackingSource(Arc::clone(&cancellations))),
            )
            .unwrap();

        service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Denied);

        assert!(service.snapshot().offer.is_none());
        assert_eq!(cancellations.load(Ordering::Acquire), 1);
    }

    #[test]
    fn replaced_and_cleared_sources_are_cancelled_once() {
        let service = ClipboardService::new();
        service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
        let first_cancellations = Arc::new(AtomicUsize::new(0));
        let second_cancellations = Arc::new(AtomicUsize::new(0));

        service
            .write(
                offer(),
                Arc::new(CancelTrackingSource(Arc::clone(&first_cancellations))),
            )
            .unwrap();
        service
            .write(
                offer(),
                Arc::new(CancelTrackingSource(Arc::clone(&second_cancellations))),
            )
            .unwrap();

        assert_eq!(first_cancellations.load(Ordering::Acquire), 1);
        assert_eq!(second_cancellations.load(Ordering::Acquire), 0);

        service.clear().unwrap();
        assert_eq!(second_cancellations.load(Ordering::Acquire), 1);
    }

    #[test]
    fn replacing_and_clearing_offer_updates_the_single_authoritative_snapshot() {
        let service = ClipboardService::new();
        service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
        let first = service
            .write(offer(), Arc::new(BytesSource(vec![1])))
            .unwrap();
        let second = service
            .write(offer(), Arc::new(BytesSource(vec![2])))
            .unwrap();
        assert_ne!(first, second);
        assert_eq!(service.snapshot().offer.unwrap().id(), second);
        service.clear().unwrap();
        assert!(service.snapshot().offer.is_none());
    }
}
