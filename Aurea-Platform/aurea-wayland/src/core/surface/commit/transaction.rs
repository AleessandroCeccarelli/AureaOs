// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Builds a complete next snapshot from one captured commit delta.

use super::{BufferAttachmentDelta, PendingBufferOffset, SurfaceCommitSnapshot};

/// Pending state captured for one wl_surface.commit boundary.
#[derive(Clone, Debug)]
pub(super) struct SurfaceCommitTransaction {
    buffer: BufferAttachmentDelta,
    offset: PendingBufferOffset,
}

impl SurfaceCommitTransaction {
    pub(super) fn new(buffer: BufferAttachmentDelta, offset: PendingBufferOffset) -> Self {
        Self { buffer, offset }
    }

    /// Produces the next immutable snapshot without mutating the current one.
    ///
    /// None means the monotonically increasing generation was exhausted.
    pub(super) fn build_next(
        self,
        current: &SurfaceCommitSnapshot,
    ) -> Option<SurfaceCommitSnapshot> {
        let next_buffer = match self.buffer {
            BufferAttachmentDelta::Unchanged => current.buffer().cloned(),
            BufferAttachmentDelta::Attach(buffer) => Some(buffer),
            BufferAttachmentDelta::Detach => None,
        };
        let mut offset = self.offset;
        let next_offset = offset.take_or(current.buffer_offset());
        current.next(next_buffer, next_offset)
    }
}
