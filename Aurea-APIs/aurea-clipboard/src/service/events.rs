// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! Focused ClipboardService implementation.

use super::super::*;

impl ClipboardService {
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
    pub(super) fn publish_selection_event(&self) {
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
    pub(super) fn publish_client_event(&self, event: ClipboardClientEvent) {
        self.client_event_subscribers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .retain(|subscriber| subscriber.send(event).is_ok());
    }
    pub(super) fn lookup_client_permissions(
        state: &State,
        client: ClipboardClientId,
    ) -> Result<ClientPermissions, ClipboardError> {
        state
            .clients
            .get(&client)
            .copied()
            .ok_or(ClipboardError::PermissionDenied)
    }
    pub(super) fn cancel_client_transfers(&self, client: ClipboardClientId, error: ClipboardError) {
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
    pub(super) fn permission_error(permission: ClipboardPermission) -> Result<(), ClipboardError> {
        match permission {
            ClipboardPermission::Granted => Ok(()),
            ClipboardPermission::PromptRequired => Err(ClipboardError::PermissionRequired),
            ClipboardPermission::Denied => Err(ClipboardError::PermissionDenied),
            ClipboardPermission::Unavailable => Err(ClipboardError::ProviderUnavailable),
        }
    }
}
