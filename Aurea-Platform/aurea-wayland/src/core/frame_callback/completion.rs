// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Generation-scoped frame completion identity and pending callback ownership.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::core::surface::WaylandSurfaceId;

use super::{FrameCallbackBatch, accounting::MAX_OUTSTANDING_FRAME_CALLBACKS_PER_CLIENT};

/// Immutable completion token produced by the frame scheduling owner.
/// `callback_data` is supplied by that owner and is not a Wayland object serial.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FrameCompletion {
    surface: WaylandSurfaceId,
    callback_generation: u64,
    presentation_generation: u64,
    callback_data: u32,
}

impl FrameCompletion {
    /// Identifies the exact surface generation whose frame has completed.
    fn new(
        surface: WaylandSurfaceId,
        callback_generation: u64,
        presentation_generation: u64,
        callback_data: u32,
    ) -> Self {
        Self {
            surface,
            callback_generation,
            presentation_generation,
            callback_data,
        }
    }

    /// Creates a completion tied to a submission returned by the Wayland owner.
    /// The callback data is supplied by the actual presentation completion.
    pub fn from_submission(submission: &FrameSubmission, callback_data: u32) -> Self {
        Self::new(
            submission.surface().clone(),
            submission.callback_generation(),
            submission.presentation_generation(),
            callback_data,
        )
    }

    pub fn surface(&self) -> &WaylandSurfaceId {
        &self.surface
    }

    pub fn callback_generation(&self) -> u64 {
        self.callback_generation
    }

    pub fn presentation_generation(&self) -> u64 {
        self.presentation_generation
    }

    /// Request-specific value forwarded unchanged to wl_callback.done.
    pub fn callback_data(&self) -> u32 {
        self.callback_data
    }
}

/// Work item handed to the frame scheduler for one applicable surface generation.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FrameSubmission {
    surface: WaylandSurfaceId,
    callback_generation: u64,
    presentation_generation: u64,
}

impl FrameSubmission {
    fn from_batch(batch: &FrameCallbackBatch, presentation_generation: u64) -> Self {
        Self {
            surface: batch.surface().clone(),
            callback_generation: batch.generation(),
            presentation_generation,
        }
    }

    pub fn surface(&self) -> &WaylandSurfaceId {
        &self.surface
    }

    pub fn callback_generation(&self) -> u64 {
        self.callback_generation
    }

    pub fn presentation_generation(&self) -> u64 {
        self.presentation_generation
    }
}

/// Maximum number of live or not-yet-consumed cancellation tokens.
/// Every pending batch owns exactly one submission identity. Counting pending
/// and queued cancellations together bounds cancellation storage even when
/// clients repeatedly connect and disconnect without draining notices.
pub(in crate::core) const MAX_TRACKED_FRAME_SUBMISSIONS: usize = 65_536;

/// A batch rejected because its owner exceeded a coordinator resource limit.
#[derive(Debug)]
pub(in crate::core) struct RejectedFrameCallbackBatch(pub FrameCallbackBatch);

/// Owns committed callbacks until the presentation owner reports completion.
#[derive(Debug, Default)]
pub(in crate::core) struct FrameCompletionCoordinator {
    pending: HashMap<FrameCompletion, FrameCallbackBatch>,
    ready: VecDeque<FrameSubmission>,
    published: HashSet<FrameSubmission>,
    cancelled: VecDeque<FrameSubmission>,
    per_client: HashMap<crate::WaylandClientId, usize>,
}

impl FrameCompletionCoordinator {
    pub(in crate::core) fn register(
        &mut self,
        batch: FrameCallbackBatch,
        presentation_generation: u64,
    ) -> Result<(), RejectedFrameCallbackBatch> {
        let key = FrameCompletion::new(
            batch.surface().clone(),
            batch.generation(),
            presentation_generation,
            0,
        );
        if self.pending.contains_key(&key)
            || self.pending.len().saturating_add(self.cancelled.len())
                >= MAX_TRACKED_FRAME_SUBMISSIONS
        {
            return Err(RejectedFrameCallbackBatch(batch));
        }
        let Some(owner) = batch
            .registrations()
            .first()
            .map(|item| item.client().clone())
        else {
            return Ok(());
        };
        if batch
            .registrations()
            .iter()
            .any(|item| item.client() != &owner)
        {
            return Err(RejectedFrameCallbackBatch(batch));
        }
        let count = self.per_client.get(&owner).copied().unwrap_or_default();
        if count.saturating_add(batch.registrations().len())
            > MAX_OUTSTANDING_FRAME_CALLBACKS_PER_CLIENT
        {
            return Err(RejectedFrameCallbackBatch(batch));
        }
        *self.per_client.entry(owner).or_default() += batch.registrations().len();
        let submission = FrameSubmission::from_batch(&batch, presentation_generation);
        self.ready.push_back(submission);
        self.pending.insert(key, batch);
        Ok(())
    }

    pub(in crate::core) fn complete(
        &mut self,
        completion: &FrameCompletion,
    ) -> Option<FrameCallbackBatch> {
        let key = FrameCompletion::new(
            completion.surface().clone(),
            completion.callback_generation(),
            completion.presentation_generation(),
            0,
        );
        let submission = FrameSubmission {
            surface: completion.surface().clone(),
            callback_generation: completion.callback_generation(),
            presentation_generation: completion.presentation_generation(),
        };
        if !self.pending.contains_key(&key) || !self.published.contains(&submission) {
            return None;
        }
        let batch = self.pending.remove(&key)?;
        self.published.remove(&submission);
        self.ready.retain(|item| {
            item.surface() != completion.surface()
                || item.callback_generation() != completion.callback_generation()
                || item.presentation_generation() != completion.presentation_generation()
        });
        if let Some(owner) = batch
            .registrations()
            .first()
            .map(|item| item.client().clone())
        {
            let count = self.per_client.get(&owner).copied().unwrap_or_default();
            let remaining = count.saturating_sub(batch.registrations().len());
            if remaining == 0 {
                self.per_client.remove(&owner);
            } else {
                self.per_client.insert(owner, remaining);
            }
        }
        Some(batch)
    }

    pub(in crate::core) fn take_ready_submissions(&mut self) -> Vec<FrameSubmission> {
        let submissions = self.ready.drain(..).collect::<Vec<_>>();
        self.published.extend(submissions.iter().cloned());
        submissions
    }

    /// Returns cancellations for submissions already handed to the scheduler.
    pub(in crate::core) fn take_cancellations(&mut self) -> Vec<FrameSubmission> {
        self.cancelled.drain(..).collect()
    }

    pub(in crate::core) fn remove_surface(&mut self, surface: &WaylandSurfaceId) -> usize {
        self.ready.retain(|item| item.surface() != surface);
        let keys = self
            .pending
            .keys()
            .filter(|key| key.surface() == surface)
            .cloned()
            .collect::<Vec<_>>();
        let mut removed = 0;
        for key in &keys {
            if let Some(batch) = self.pending.remove(key) {
                let submission = FrameSubmission::from_batch(&batch, key.presentation_generation());
                if self.published.remove(&submission) {
                    self.cancelled.push_back(submission);
                }
                if let Some(owner) = batch
                    .registrations()
                    .first()
                    .map(|item| item.client().clone())
                {
                    let count = self.per_client.get(&owner).copied().unwrap_or_default();
                    let remaining = count.saturating_sub(batch.registrations().len());
                    if remaining == 0 {
                        self.per_client.remove(&owner);
                    } else {
                        self.per_client.insert(owner, remaining);
                    }
                }
                removed += batch.registrations().len();
            }
        }
        removed
    }

    pub(in crate::core) fn remove_client(&mut self, client: &crate::WaylandClientId) -> usize {
        let keys = self
            .pending
            .iter()
            .filter(|(_, batch)| {
                batch
                    .registrations()
                    .iter()
                    .any(|item| item.client() == client)
            })
            .map(|(key, _)| key.clone())
            .collect::<Vec<_>>();
        let mut removed = 0;
        for key in &keys {
            if let Some(batch) = self.pending.remove(key) {
                let submission = FrameSubmission::from_batch(&batch, key.presentation_generation());
                if self.published.remove(&submission) {
                    self.cancelled.push_back(submission);
                }
                removed += batch.registrations().len();
            }
        }
        self.ready.retain(|item| {
            !keys.iter().any(|key| {
                key.surface() == item.surface()
                    && key.callback_generation() == item.callback_generation()
                    && key.presentation_generation() == item.presentation_generation()
            })
        });
        self.per_client.remove(client);
        removed
    }
}

/// A completion record did not match a live committed callback batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameCompletionError {
    UnknownOrStale,
}
