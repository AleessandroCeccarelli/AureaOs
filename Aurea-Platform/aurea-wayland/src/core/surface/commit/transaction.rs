// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Builds a complete next snapshot from one captured commit delta.

use super::{BufferAttachmentDelta, PendingBufferOffset, SurfaceCommitSnapshot, SurfaceDamage};

/// Pending state captured for one wl_surface.commit boundary.
#[derive(Clone, Debug)]
pub(in crate::core) struct SurfaceCommitTransaction {
    buffer: BufferAttachmentDelta,
    offset: PendingBufferOffset,
    damage: Vec<SurfaceDamage>,
}

impl SurfaceCommitTransaction {
    pub(in crate::core) fn new(
        buffer: BufferAttachmentDelta,
        offset: PendingBufferOffset,
        damage: Vec<SurfaceDamage>,
    ) -> Self {
        Self {
            buffer,
            offset,
            damage,
        }
    }

    /// Produces the next immutable snapshot without mutating the current one.
    ///
    /// None means the monotonically increasing generation was exhausted.
    pub(in crate::core) fn build_next(
        self,
        current: &SurfaceCommitSnapshot,
        accumulate_damage: bool,
    ) -> Option<SurfaceCommitSnapshot> {
        let next_buffer = match self.buffer {
            BufferAttachmentDelta::Unchanged => current.buffer().cloned(),
            BufferAttachmentDelta::Attach(buffer) => Some(buffer),
            BufferAttachmentDelta::Detach => None,
        };
        let mut offset = self.offset;
        let next_offset = offset.take_or(current.buffer_offset());
        let mut damage = if accumulate_damage {
            current.damage().to_vec()
        } else {
            Vec::new()
        };
        damage.extend(self.damage);
        current.next(next_buffer, next_offset, damage)
    }
}
