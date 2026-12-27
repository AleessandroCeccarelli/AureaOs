// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Immutable committed surface state visible to downstream consumers.

use wayland_server::protocol::wl_buffer::WlBuffer;

use super::{SurfaceBufferOffset, SurfaceDamage};

/// One committed surface generation and its protocol buffer reference.
///
/// This is a protocol-resource snapshot only. It is not an imported image,
/// backing-storage lease, renderer-use lease or KMS scanout reference.
#[derive(Clone, Debug)]
pub(super) struct SurfaceCommitSnapshot {
    generation: u64,
    buffer: Option<WlBuffer>,
    buffer_offset: SurfaceBufferOffset,
    damage: Vec<SurfaceDamage>,
}

impl SurfaceCommitSnapshot {
    pub(super) fn initial() -> Self {
        Self { generation: 0, buffer: None, buffer_offset: SurfaceBufferOffset::default(), damage: Vec::new() }
    }

    pub(super) fn generation(&self) -> u64 {
        self.generation
    }

    pub(super) fn buffer_offset(&self) -> SurfaceBufferOffset {
        self.buffer_offset
    }

    pub(super) fn damage(&self) -> &[SurfaceDamage] {
        &self.damage
    }

    pub(super) fn buffer(&self) -> Option<&WlBuffer> {
        self.buffer.as_ref()
    }

    pub(super) fn next(
        &self,
        buffer: Option<WlBuffer>,
        buffer_offset: SurfaceBufferOffset,
        damage: Vec<SurfaceDamage>,
    ) -> Option<Self> {
        Some(Self {
            generation: self.generation.checked_add(1)?,
            buffer,
            buffer_offset,
            damage,
        })
    }
}
