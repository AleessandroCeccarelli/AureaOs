// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owns pending, current and synchronized-cached commit snapshots.

use super::{
    BufferAttachmentDelta, PendingBufferOffset, PendingSurfaceDamage, SurfaceBufferOffset,
    SurfaceCommitSnapshot, SurfaceCommitTransaction,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::core) enum SurfaceCommitBufferChange {
    Attached,
    Detached,
    Unchanged,
}

/// Per-surface commit state. All transitions are serialized by the Wayland
/// owner thread; the mutex only protects shared resource user-data access.
#[derive(Clone, Debug)]
pub(in crate::core) struct SurfaceCommitManager {
    pending_buffer: BufferAttachmentDelta,
    pending_offset: PendingBufferOffset,
    pending_damage: PendingSurfaceDamage,
    current: SurfaceCommitSnapshot,
    synchronized_cached: Option<SurfaceCommitSnapshot>,
}

impl Default for SurfaceCommitManager {
    fn default() -> Self {
        Self {
            pending_buffer: BufferAttachmentDelta::Unchanged,
            pending_offset: PendingBufferOffset::default(),
            pending_damage: PendingSurfaceDamage::default(),
            current: SurfaceCommitSnapshot::initial(),
            synchronized_cached: None,
        }
    }
}

impl SurfaceCommitManager {
    /// Replaces the pending attachment delta. A later attach supersedes an
    /// earlier pending attach without changing the current committed buffer.
    pub(in crate::core) fn stage_attachment(&mut self, attachment: BufferAttachmentDelta) {
        self.pending_buffer = attachment;
    }

    /// Stages a double-buffered surface-content offset.
    pub(in crate::core) fn stage_offset(&mut self, x: i32, y: i32) {
        self.pending_offset.set(x, y);
    }

    /// Stages damage in surface-local coordinates.
    pub(in crate::core) fn stage_surface_damage(
        &mut self,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) {
        self.pending_damage.add_surface(x, y, width, height);
    }

    /// Stages damage in buffer-pixel coordinates.
    pub(in crate::core) fn stage_buffer_damage(&mut self, x: i32, y: i32, width: i32, height: i32) {
        self.pending_damage.add_buffer(x, y, width, height);
    }

    /// Commits the captured delta. Synchronized commits advance only the
    /// private cached snapshot; independently applicable commits advance current.
    pub(in crate::core) fn commit(
        &mut self,
        synchronized: bool,
    ) -> Option<SurfaceCommitBufferChange> {
        let change = match &self.pending_buffer {
            BufferAttachmentDelta::Unchanged => SurfaceCommitBufferChange::Unchanged,
            BufferAttachmentDelta::Attach(_) => SurfaceCommitBufferChange::Attached,
            BufferAttachmentDelta::Detach => SurfaceCommitBufferChange::Detached,
        };
        let transaction = SurfaceCommitTransaction::new(
            self.pending_buffer.clone(),
            self.pending_offset,
            self.pending_damage.clone().take(),
        );
        let base = self.synchronized_cached.as_ref().unwrap_or(&self.current);
        let accumulate_damage = synchronized && self.synchronized_cached.is_some();
        let Some(next) = transaction.build_next(base, accumulate_damage) else {
            // Preserve pending state rather than silently losing it on
            // generation exhaustion.
            return None;
        };

        self.pending_buffer = BufferAttachmentDelta::Unchanged;
        self.pending_offset = PendingBufferOffset::default();
        self.pending_damage = PendingSurfaceDamage::default();
        if synchronized {
            self.synchronized_cached = Some(next);
        } else {
            self.current = next;
            self.synchronized_cached = None;
        }
        Some(change)
    }

    /// Releases the latest synchronized snapshot at its parent commit boundary.
    pub(in crate::core) fn apply_synchronized_cached(
        &mut self,
    ) -> Option<SurfaceCommitBufferChange> {
        let cached = self.synchronized_cached.take()?;
        let change = match (self.current.buffer().is_some(), cached.buffer().is_some()) {
            (false, true) => SurfaceCommitBufferChange::Attached,
            (true, false) => SurfaceCommitBufferChange::Detached,
            _ => SurfaceCommitBufferChange::Unchanged,
        };
        self.current = cached;
        Some(change)
    }

    pub(in crate::core) fn current_offset(&self) -> SurfaceBufferOffset {
        self.current.buffer_offset()
    }

    pub(in crate::core) fn current(&self) -> &SurfaceCommitSnapshot {
        &self.current
    }

    pub(in crate::core) fn cached(&self) -> Option<&SurfaceCommitSnapshot> {
        self.synchronized_cached.as_ref()
    }
}
