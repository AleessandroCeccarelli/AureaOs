// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! Focused ClipboardService implementation.

use super::super::*;

impl ClipboardService {
    pub(super) fn read_internal(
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
    pub(super) fn cancel_transfers(&self, offer: Option<ClipboardOfferId>, error: ClipboardError) {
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
}
