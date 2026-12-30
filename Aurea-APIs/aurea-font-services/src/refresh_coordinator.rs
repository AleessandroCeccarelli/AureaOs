// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Font Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coalesces inventory invalidations into bounded refresh requests.
//!
//! This type does not create threads, timers or filesystem watches. A platform
//! worker supplies monotonic timestamps, waits until the returned deadline is
//! due, and performs the actual catalog refresh outside this coordinator.

use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

use crate::error::{FontServiceError, FontServiceResult};

/// Opaque identity for one refresh attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FontCatalogRefreshTicket {
    request_sequence: u64,
}

#[derive(Debug)]
struct RefreshState {
    requested_sequence: u64,
    completed_sequence: u64,
    deadline: Option<Instant>,
    in_flight: Option<FontCatalogRefreshTicket>,
}

/// Debounces inventory changes without owning a scheduler or worker thread.
///
/// Every invalidation moves the deadline forward. A worker can start only one
/// refresh at a time. If another invalidation arrives during a refresh, its
/// sequence remains pending after the older ticket completes.
#[derive(Debug)]
pub struct FontCatalogRefreshCoordinator {
    debounce: Duration,
    state: Mutex<RefreshState>,
}

impl FontCatalogRefreshCoordinator {
    /// Create a coordinator with the caller-selected debounce interval.
    pub fn new(debounce: Duration) -> Self {
        Self {
            debounce,
            state: Mutex::new(RefreshState {
                requested_sequence: 0,
                completed_sequence: 0,
                deadline: None,
                in_flight: None,
            }),
        }
    }

    /// Record an inventory invalidation and move the quiet-period deadline.
    pub fn request_refresh(&self, now: Instant) -> FontServiceResult<u64> {
        let deadline = now
            .checked_add(self.debounce)
            .ok_or(FontServiceError::RefreshDeadlineOverflow)?;
        let mut state = self
            .state
            .lock()
            .map_err(|_| FontServiceError::RefreshLockUnavailable)?;
        state.requested_sequence = state
            .requested_sequence
            .checked_add(1)
            .ok_or(FontServiceError::RefreshRequestSequenceExhausted)?;
        state.deadline = Some(deadline);
        Ok(state.requested_sequence)
    }

    /// Claim the coalesced request once its quiet period has elapsed.
    ///
    /// Returns None when no work is pending, the debounce period has not
    /// elapsed, or another refresh ticket is still in flight.
    pub fn begin_due_refresh(
        &self,
        now: Instant,
    ) -> FontServiceResult<Option<FontCatalogRefreshTicket>> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| FontServiceError::RefreshLockUnavailable)?;
        if state.in_flight.is_some()
            || state.requested_sequence == state.completed_sequence
            || state.deadline.is_none_or(|deadline| now < deadline)
        {
            return Ok(None);
        }

        let ticket = FontCatalogRefreshTicket {
            request_sequence: state.requested_sequence,
        };
        state.in_flight = Some(ticket);
        Ok(Some(ticket))
    }

    /// Finish a claimed refresh.
    ///
    /// A failed refresh remains pending and is retried only after another
    /// debounce interval. Invalidations received during the attempt remain
    /// pending even when the older attempt succeeds.
    pub fn complete_refresh(
        &self,
        ticket: FontCatalogRefreshTicket,
        succeeded: bool,
        now: Instant,
    ) -> FontServiceResult<()> {
        let retry_deadline = if succeeded {
            None
        } else {
            Some(
                now.checked_add(self.debounce)
                    .ok_or(FontServiceError::RefreshDeadlineOverflow)?,
            )
        };
        let mut state = self
            .state
            .lock()
            .map_err(|_| FontServiceError::RefreshLockUnavailable)?;
        if state.in_flight != Some(ticket) {
            return Err(FontServiceError::InvalidRefreshTicket);
        }

        state.in_flight = None;
        if succeeded {
            state.completed_sequence = ticket.request_sequence;
            if state.requested_sequence == state.completed_sequence {
                state.deadline = None;
            }
        } else if let Some(retry_deadline) = retry_deadline {
            // A newer invalidation may have moved the quiet-period deadline
            // while this ticket was in flight. Never let failure retry earlier
            // than that newer request's debounce window.
            state.deadline = Some(
                state
                    .deadline
                    .map_or(retry_deadline, |deadline| deadline.max(retry_deadline)),
            );
        }
        Ok(())
    }

    /// Earliest monotonic deadline a worker should wait for.
    ///
    /// Returns None when no refresh is pending or a refresh is already in
    /// flight. The caller owns the actual wait and must re-check the state
    /// after waking because a newer invalidation may move the deadline.
    pub fn next_deadline(&self) -> FontServiceResult<Option<Instant>> {
        let state = self
            .state
            .lock()
            .map_err(|_| FontServiceError::RefreshLockUnavailable)?;
        if state.in_flight.is_some()
            || state.requested_sequence == state.completed_sequence
        {
            return Ok(None);
        }
        Ok(state.deadline)
    }

    /// Whether invalidations remain uncompleted.
    pub fn has_pending_refresh(&self) -> FontServiceResult<bool> {
        let state = self
            .state
            .lock()
            .map_err(|_| FontServiceError::RefreshLockUnavailable)?;
        Ok(state.requested_sequence != state.completed_sequence)
    }
}
