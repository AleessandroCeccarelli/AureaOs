// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! Focused ClipboardService implementation.

use super::super::*;

impl ClipboardService {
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
}
