// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owns pending, current and synchronized-cached commit snapshots.

use std::sync::Arc;

use crate::WaylandClientId;

use super::{
    BufferAttachmentDelta, PendingBufferOffset, PendingSurfaceDamage, SurfaceBufferOffset,
    SurfaceBufferScale, SurfaceBufferTransform, SurfaceCommitSnapshot, SurfaceCommitTransaction,
    SurfaceDamageAccounting, SurfaceRegionDelta,
};
use crate::core::{
    frame_callback::{FrameCallbackBatch, FrameCallbackManager, FrameCallbackRegistration},
    region::RegionSnapshot,
    surface::WaylandSurfaceId,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::core) enum SurfaceCommitError {
    DamageLimitExceeded,
    InvalidBufferSize,
}

/// Maximum number of rectangles retained by one committed surface snapshot.
pub(in crate::core) const MAX_COMMITTED_DAMAGE_RECTANGLES: usize =
    super::damage::MAX_PENDING_DAMAGE_RECTANGLES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::core) enum SurfaceCommitBufferChange {
    Attached,
    Detached,
    Unchanged,
}

/// Fully built next snapshot, not yet visible to downstream consumers.
///
/// The token keeps the expected base generation so publication can reject a
/// stale preparation without consuming pending requests or callback ownership.
#[derive(Clone, Debug)]
pub(in crate::core) struct PreparedSurfaceCommit {
    base_generation: u64,
    synchronized: bool,
    next: SurfaceCommitSnapshot,
    change: SurfaceCommitBufferChange,
}

/// Cached synchronized snapshot prepared for promotion, but not yet visible.
#[derive(Clone, Debug)]
pub(in crate::core) struct PreparedCachedPromotion {
    current_generation: u64,
    cached_generation: u64,
    next: SurfaceCommitSnapshot,
    change: SurfaceCommitBufferChange,
}

impl PreparedSurfaceCommit {
    pub(in crate::core) fn snapshot(&self) -> &SurfaceCommitSnapshot {
        &self.next
    }

    pub(in crate::core) fn is_synchronized(&self) -> bool {
        self.synchronized
    }
}

impl PreparedCachedPromotion {
    pub(in crate::core) fn snapshot(&self) -> &SurfaceCommitSnapshot {
        &self.next
    }
}

/// Per-surface commit state. All transitions are serialized by the Wayland
/// owner thread; the mutex only protects shared resource user-data access.
#[derive(Clone, Debug)]
pub(in crate::core) struct SurfaceCommitManager {
    client: WaylandClientId,
    damage_accounting: Arc<SurfaceDamageAccounting>,
    pending_buffer: BufferAttachmentDelta,
    pending_offset: PendingBufferOffset,
    pending_buffer_scale: Option<SurfaceBufferScale>,
    pending_buffer_transform: Option<SurfaceBufferTransform>,
    pending_damage: PendingSurfaceDamage,
    pending_damage_reservations: Vec<Arc<super::SurfaceDamageReservation>>,
    pending_opaque_region: SurfaceRegionDelta,
    pending_input_region: SurfaceRegionDelta,
    frame_callbacks: FrameCallbackManager,
    current: SurfaceCommitSnapshot,
    synchronized_cached: Option<SurfaceCommitSnapshot>,
    current_frame_callbacks: Vec<FrameCallbackBatch>,
    synchronized_cached_frame_callbacks: Vec<FrameCallbackBatch>,
}

impl SurfaceCommitManager {
    pub(in crate::core) fn new(
        client: WaylandClientId,
        damage_accounting: Arc<SurfaceDamageAccounting>,
    ) -> Self {
        Self {
            client,
            damage_accounting,
            pending_buffer: BufferAttachmentDelta::Unchanged,
            pending_offset: PendingBufferOffset::default(),
            pending_buffer_scale: None,
            pending_buffer_transform: None,
            pending_damage: PendingSurfaceDamage::default(),
            pending_damage_reservations: Vec::new(),
            pending_opaque_region: SurfaceRegionDelta::default(),
            pending_input_region: SurfaceRegionDelta::default(),
            frame_callbacks: FrameCallbackManager::default(),
            current: SurfaceCommitSnapshot::initial(),
            synchronized_cached: None,
            current_frame_callbacks: Vec::new(),
            synchronized_cached_frame_callbacks: Vec::new(),
        }
    }

    pub(in crate::core) fn stage_frame_callback(
        &mut self,
        registration: FrameCallbackRegistration,
    ) -> Result<(), FrameCallbackRegistration> {
        self.frame_callbacks.stage(registration)
    }

    pub(in crate::core) fn stage_attachment(&mut self, attachment: BufferAttachmentDelta) {
        self.pending_buffer = attachment;
    }

    pub(in crate::core) fn stage_offset(&mut self, x: i32, y: i32) {
        self.pending_offset.set(x, y);
    }

    pub(in crate::core) fn stage_buffer_scale(&mut self, scale: SurfaceBufferScale) {
        self.pending_buffer_scale = Some(scale);
    }

    pub(in crate::core) fn stage_buffer_transform(&mut self, transform: SurfaceBufferTransform) {
        self.pending_buffer_transform = Some(transform);
    }

    pub(in crate::core) fn stage_surface_damage(
        &mut self,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> bool {
        if self.pending_damage.len() >= super::damage::MAX_PENDING_DAMAGE_RECTANGLES {
            return false;
        }
        let Some(reservation) = self.damage_accounting.reserve(self.client.clone(), 1) else {
            return false;
        };
        if !self.pending_damage.add_surface(x, y, width, height) {
            return false;
        }
        self.pending_damage_reservations.push(reservation);
        true
    }

    pub(in crate::core) fn stage_buffer_damage(
        &mut self,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> bool {
        if self.pending_damage.len() >= super::damage::MAX_PENDING_DAMAGE_RECTANGLES {
            return false;
        }
        let Some(reservation) = self.damage_accounting.reserve(self.client.clone(), 1) else {
            return false;
        };
        if !self.pending_damage.add_buffer(x, y, width, height) {
            return false;
        }
        self.pending_damage_reservations.push(reservation);
        true
    }

    /// Replaces the pending opaque-region property; None resets it to the protocol default.
    pub(in crate::core) fn stage_opaque_region(&mut self, region: Option<Arc<RegionSnapshot>>) {
        self.pending_opaque_region = SurfaceRegionDelta::Set(region);
    }

    /// Replaces the pending input-region property; None resets it to the protocol default.
    pub(in crate::core) fn stage_input_region(&mut self, region: Option<Arc<RegionSnapshot>>) {
        self.pending_input_region = SurfaceRegionDelta::Set(region);
    }

    /// Builds the next snapshot and reserves copied damage without changing
    /// pending state, callback ownership, or the currently visible snapshot.
    pub(in crate::core) fn prepare_commit(
        &self,
        synchronized: bool,
    ) -> Result<Option<PreparedSurfaceCommit>, SurfaceCommitError> {
        let change = match &self.pending_buffer {
            BufferAttachmentDelta::Unchanged => SurfaceCommitBufferChange::Unchanged,
            BufferAttachmentDelta::Attach(_) => SurfaceCommitBufferChange::Attached,
            BufferAttachmentDelta::Detach => SurfaceCommitBufferChange::Detached,
        };
        let base = self.synchronized_cached.as_ref().unwrap_or(&self.current);
        let accumulate_damage = synchronized && self.synchronized_cached.is_some();
        let pending_damage_count = self.pending_damage.len();
        let committed_damage_count = if accumulate_damage {
            base.damage().len().saturating_add(pending_damage_count)
        } else {
            pending_damage_count
        };
        if committed_damage_count > MAX_COMMITTED_DAMAGE_RECTANGLES {
            return Err(SurfaceCommitError::DamageLimitExceeded);
        }

        let mut damage_reservations = self.pending_damage_reservations.clone();
        if accumulate_damage && !base.damage().is_empty() {
            let reservation = self
                .damage_accounting
                .reserve(self.client.clone(), base.damage().len())
                .ok_or(SurfaceCommitError::DamageLimitExceeded)?;
            damage_reservations.push(reservation);
        }

        let transaction = SurfaceCommitTransaction::new(
            self.pending_buffer.clone(),
            self.pending_offset,
            self.pending_buffer_scale,
            self.pending_buffer_transform,
            self.pending_damage.clone().take(),
            damage_reservations,
            self.pending_opaque_region.clone(),
            self.pending_input_region.clone(),
        );
        let Some(next) = transaction.build_next(base, accumulate_damage) else {
            return Ok(None);
        };
        if next
            .buffer()
            .is_some_and(|buffer| crate::shm::shm_buffer(buffer).is_some())
            && next.logical_size().is_none()
        {
            return Err(SurfaceCommitError::InvalidBufferSize);
        }
        Ok(Some(PreparedSurfaceCommit {
            base_generation: base.generation(),
            synchronized,
            next,
            change,
        }))
    }

    /// Publishes a prepared snapshot only if its captured base is still current.
    /// A rejected token leaves pending requests and callback registrations intact.
    pub(in crate::core) fn publish_prepared(
        &mut self,
        prepared: PreparedSurfaceCommit,
        surface: WaylandSurfaceId,
    ) -> Option<SurfaceCommitBufferChange> {
        let base = self.synchronized_cached.as_ref().unwrap_or(&self.current);
        if base.generation() != prepared.base_generation {
            return None;
        }
        let callback_batch = self
            .frame_callbacks
            .take_batch(surface, prepared.next.generation());
        self.pending_buffer = BufferAttachmentDelta::Unchanged;
        self.pending_offset = PendingBufferOffset::default();
        self.pending_buffer_scale = None;
        self.pending_buffer_transform = None;
        self.pending_damage = PendingSurfaceDamage::default();
        self.pending_damage_reservations.clear();
        self.pending_opaque_region = SurfaceRegionDelta::default();
        self.pending_input_region = SurfaceRegionDelta::default();
        if prepared.synchronized {
            self.synchronized_cached = Some(prepared.next);
            if let Some(batch) = callback_batch {
                self.synchronized_cached_frame_callbacks.push(batch);
            }
        } else {
            self.current = prepared.next;
            self.synchronized_cached = None;
            self.current_frame_callbacks
                .append(&mut self.synchronized_cached_frame_callbacks);
            if let Some(batch) = callback_batch {
                self.current_frame_callbacks.push(batch);
            }
        }
        Some(prepared.change)
    }

    /// Compatibility path for callers that do not yet need an external
    /// pre-publication reservation. New BufferUse integration must call the
    /// prepare and publish phases separately.
    pub(in crate::core) fn commit(
        &mut self,
        synchronized: bool,
        surface: WaylandSurfaceId,
    ) -> Result<Option<SurfaceCommitBufferChange>, SurfaceCommitError> {
        let Some(prepared) = self.prepare_commit(synchronized)? else {
            return Ok(None);
        };
        Ok(self.publish_prepared(prepared, surface))
    }

    /// Prepares the final synchronized snapshot without consuming the cache.
    pub(in crate::core) fn prepare_cached_promotion(&self) -> Option<PreparedCachedPromotion> {
        let cached = self.synchronized_cached.as_ref()?;
        let change = match (self.current.buffer().is_some(), cached.buffer().is_some()) {
            (true, false) => SurfaceCommitBufferChange::Detached,
            (false, true) => SurfaceCommitBufferChange::Attached,
            (true, true)
                if self.current.attachment_generation() != cached.attachment_generation() =>
            {
                SurfaceCommitBufferChange::Attached
            }
            _ => SurfaceCommitBufferChange::Unchanged,
        };
        Some(PreparedCachedPromotion {
            current_generation: self.current.generation(),
            cached_generation: cached.generation(),
            next: cached.clone(),
            change,
        })
    }

    /// Publishes a cached promotion only while both captured generations match.
    pub(in crate::core) fn publish_cached_promotion(
        &mut self,
        prepared: PreparedCachedPromotion,
    ) -> Option<SurfaceCommitBufferChange> {
        if self.current.generation() != prepared.current_generation
            || self
                .synchronized_cached
                .as_ref()
                .map(SurfaceCommitSnapshot::generation)
                != Some(prepared.cached_generation)
        {
            return None;
        }
        self.current = prepared.next;
        self.synchronized_cached = None;
        self.current_frame_callbacks
            .append(&mut self.synchronized_cached_frame_callbacks);
        Some(prepared.change)
    }

    /// Compatibility path for callers that do not yet need an external
    /// pre-publication reservation. BufferUse integration must use the two phases.
    pub(in crate::core) fn apply_synchronized_cached(
        &mut self,
    ) -> Option<SurfaceCommitBufferChange> {
        let prepared = self.prepare_cached_promotion()?;
        self.publish_cached_promotion(prepared)
    }

    pub(in crate::core) fn current_offset(&self) -> SurfaceBufferOffset {
        self.current.buffer_offset()
    }

    /// Drops every callback still owned by this surface manager.
    /// Committed batches already transferred to the completion coordinator
    /// are cancelled there by the registry owner.
    pub(in crate::core) fn discard_frame_callbacks(&mut self) -> usize {
        let mut removed = self.frame_callbacks.remove_client(&self.client);
        removed += self
            .current_frame_callbacks
            .iter()
            .chain(self.synchronized_cached_frame_callbacks.iter())
            .map(|batch| batch.registrations().len())
            .sum::<usize>();
        self.current_frame_callbacks.clear();
        self.synchronized_cached_frame_callbacks.clear();
        removed
    }

    pub(in crate::core) fn take_current_frame_callbacks(
        &mut self,
    ) -> (u64, Vec<FrameCallbackBatch>) {
        let generation = self.current.generation();
        (
            generation,
            std::mem::take(&mut self.current_frame_callbacks),
        )
    }

    pub(in crate::core) fn current_snapshot(&self) -> SurfaceCommitSnapshot {
        self.current.clone()
    }

    pub(in crate::core) fn current(&self) -> &SurfaceCommitSnapshot {
        &self.current
    }

    pub(in crate::core) fn cached(&self) -> Option<&SurfaceCommitSnapshot> {
        self.synchronized_cached.as_ref()
    }
}
