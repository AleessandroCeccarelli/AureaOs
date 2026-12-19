// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! ClipboardProvider trait adapter for the session ClipboardService.

use super::super::*;

impl ClipboardProvider for ClipboardService {
    fn history_capture_enabled(&self) -> bool {
        ClipboardService::history_capture_enabled(self)
    }

    fn record_native_text(&self, text: &str) -> Result<(), ClipboardError> {
        ClipboardService::record_native_text(self, text)
    }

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
            self.cancel_transfers(Some(offer.id), ClipboardError::OfferChanged);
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
        if history_classification
            == aurea_desktop_api::clipboard::ClipboardContentClassification::General
        {
            // History must own an independent immutable lease. The live source
            // may be cancelled as soon as another selection replaces it.
            // Snapshot failure is best-effort and must not undo the live write.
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
