// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! Focused ClipboardService implementation.

use super::super::*;

impl ClipboardService {
    pub(super) fn next_id(&self) -> Result<ClipboardOfferId, ClipboardError> {
        let value = self
            .next_offer
            .try_update(Ordering::AcqRel, Ordering::Acquire, |current| {
                current.checked_add(1)
            })
            .map(|previous| previous + 1)
            .map_err(|_| ClipboardError::TransportFailure)?;
        Ok(ClipboardOfferId::from_provider(value))
    }
    pub(super) fn prune_invalid_offer(&self, expected: Option<ClipboardOfferId>) {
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
}
