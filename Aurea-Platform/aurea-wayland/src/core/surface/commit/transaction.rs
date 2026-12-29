// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Builds a complete next snapshot from one captured commit delta.

use std::sync::Arc;

use super::{
    BufferAttachmentDelta, PendingBufferOffset, SurfaceCommitSnapshot, SurfaceDamage,
    SurfaceRegionDelta, SurfaceDamageReservation,
};
use crate::core::frame_callback::FrameCallbackBatch;

/// Pending state captured for one wl_surface.commit boundary.
#[derive(Clone, Debug)]
pub(in crate::core) struct SurfaceCommitTransaction {
    buffer: BufferAttachmentDelta,
    offset: PendingBufferOffset,
    damage: Vec<SurfaceDamage>,
    opaque_region: SurfaceRegionDelta,
    input_region: SurfaceRegionDelta,
    frame_callback_batch: Option<FrameCallbackBatch>,
    damage_reservations: Vec<Arc<SurfaceDamageReservation>>,
}

impl SurfaceCommitTransaction {
    pub(in crate::core) fn new(
        buffer: BufferAttachmentDelta,
        offset: PendingBufferOffset,
        damage: Vec<SurfaceDamage>,
        damage_reservations: Vec<Arc<SurfaceDamageReservation>>,
        opaque_region: SurfaceRegionDelta,
        input_region: SurfaceRegionDelta,
    ) -> Self {
        Self {
            buffer,
            offset,
            damage,
            opaque_region,
            input_region,
            frame_callback_batch: None,
            damage_reservations,
        }
    }

    pub(in crate::core) fn with_frame_callback_batch(
        mut self,
        batch: Option<FrameCallbackBatch>,
    ) -> Self {
        self.frame_callback_batch = batch;
        self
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
        let current_opaque = current.opaque_region_shared();
        let current_input = current.input_region_shared();
        let opaque_region = self.opaque_region.apply(&current_opaque);
        let input_region = self.input_region.apply(&current_input);
        let mut damage_reservations = if accumulate_damage {
            current.damage_reservations().to_vec()
        } else {
            Vec::new()
        };
        damage_reservations.extend(self.damage_reservations);
        let mut frame_callbacks = current.frame_callbacks().to_vec();
        if let Some(batch) = self.frame_callback_batch {
            frame_callbacks.push(batch);
        }
        current.next(
            next_buffer,
            next_offset,
            damage,
            damage_reservations,
            opaque_region,
            input_region,
            frame_callbacks,
        )
    }
}
