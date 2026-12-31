// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Builds a complete next snapshot from one captured commit delta.

use std::sync::Arc;

use super::{
    BufferAttachmentDelta, PendingBufferOffset, SurfaceBufferScale, SurfaceBufferTransform,
    SurfaceCommitSnapshot, SurfaceDamage, SurfaceDamageReservation, SurfaceRegionDelta,
};

/// Pending state captured for one wl_surface.commit boundary.
#[derive(Clone, Debug)]
pub(in crate::core) struct SurfaceCommitTransaction {
    buffer: BufferAttachmentDelta,
    offset: PendingBufferOffset,
    buffer_scale: Option<SurfaceBufferScale>,
    buffer_transform: Option<SurfaceBufferTransform>,
    damage: Vec<SurfaceDamage>,
    opaque_region: SurfaceRegionDelta,
    input_region: SurfaceRegionDelta,
    damage_reservations: Vec<Arc<SurfaceDamageReservation>>,
}

impl SurfaceCommitTransaction {
    pub(in crate::core) fn new(
        buffer: BufferAttachmentDelta,
        offset: PendingBufferOffset,
        buffer_scale: Option<SurfaceBufferScale>,
        buffer_transform: Option<SurfaceBufferTransform>,
        damage: Vec<SurfaceDamage>,
        damage_reservations: Vec<Arc<SurfaceDamageReservation>>,
        opaque_region: SurfaceRegionDelta,
        input_region: SurfaceRegionDelta,
    ) -> Self {
        Self {
            buffer,
            offset,
            buffer_scale,
            buffer_transform,
            damage,
            opaque_region,
            input_region,
            damage_reservations,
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
        let (next_buffer, attachment_generation) = match self.buffer {
            BufferAttachmentDelta::Unchanged => {
                (current.buffer().cloned(), current.attachment_generation())
            }
            BufferAttachmentDelta::Attach(buffer) => (
                Some(buffer),
                current.attachment_generation().checked_add(1)?,
            ),
            BufferAttachmentDelta::Detach => (None, current.attachment_generation()),
        };
        let mut offset = self.offset;
        let next_offset = offset.take_or(current.buffer_offset());
        let next_buffer_scale = self.buffer_scale.unwrap_or(current.buffer_scale());
        let next_buffer_transform = self.buffer_transform.unwrap_or(current.buffer_transform());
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
        current.next(
            attachment_generation,
            next_buffer,
            next_offset,
            next_buffer_scale,
            next_buffer_transform,
            damage,
            damage_reservations,
            opaque_region,
            input_region,
        )
    }
}
