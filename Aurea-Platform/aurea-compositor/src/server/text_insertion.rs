// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Compositor
// Copyright (C) 2026 Alessandro Ceccarelli
//
//! Bounded Shell-to-Compositor text insertion dispatch.

use super::state::WaylandState;

/// Drains queued requests on the owning Calloop thread and replies once.
///
/// The inbox is bounded at admission. Requests are moved into a local batch
/// before mutably borrowing the compositor, and no wait occurs on this thread.
pub(super) fn process_requests(state: &mut WaylandState) {
    let mut pending = Vec::new();
    if let Some(receiver) = state.text_insertion_receiver.as_ref() {
        while let Ok(request) = receiver.try_recv() {
            pending.push(request);
        }
    }

    if pending.is_empty() {
        return;
    }

    let mut replies = Vec::with_capacity(pending.len());
    for request in pending {
        let outcome = if request.is_cancelled() {
            aurea_desktop_api::text_services::TextInsertionOutcome::TransportFailure
        } else {
            state
                .compositor
                .insert_text(request.request(), request.target())
        };
        replies.push((request, outcome));
    }

    let flush_failed = match state.display.flush_clients() {
        Ok(()) => false,
        Err(error) => {
            state.error = Some(std::io::Error::other(error));
            true
        }
    };

    for (request, outcome) in replies {
        let outcome = if flush_failed
            && outcome == aurea_desktop_api::text_services::TextInsertionOutcome::Accepted
        {
            aurea_desktop_api::text_services::TextInsertionOutcome::TransportFailure
        } else {
            outcome
        };
        request.complete(outcome);
    }
}
