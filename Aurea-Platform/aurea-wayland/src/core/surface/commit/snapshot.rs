// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Immutable committed surface state visible to downstream consumers.

use wayland_server::protocol::wl_buffer::WlBuffer;

use crate::core::RegionOperation;

use super::{SurfaceBufferOffset, SurfaceDamage};
use crate::core::frame_callback::FrameCallbackBatch;

/// One committed surface generation and its protocol buffer reference.
///
/// This is a protocol-resource snapshot only. It is not an imported image,
/// backing-storage lease, renderer-use lease or KMS scanout reference.
#[derive(Clone, Debug)]
pub(in crate::core) struct SurfaceCommitSnapshot {
    generation: u64,
    buffer: Option<WlBuffer>,
    buffer_offset: SurfaceBufferOffset,
    damage: Vec<SurfaceDamage>,
    opaque_region: Option<Vec<RegionOperation>>,
    input_region: Option<Vec<RegionOperation>>,
    frame_callbacks: Vec<FrameCallbackBatch>,
}

impl SurfaceCommitSnapshot {
    pub(in crate::core) fn initial() -> Self {
        Self {
            generation: 0,
            buffer: None,
            buffer_offset: SurfaceBufferOffset::default(),
            damage: Vec::new(),
            opaque_region: None,
            input_region: None,
            frame_callbacks: Vec::new(),
        }
    }

    pub(in crate::core) fn generation(&self) -> u64 {
        self.generation
    }

    pub(in crate::core) fn buffer_offset(&self) -> SurfaceBufferOffset {
        self.buffer_offset
    }

    pub(in crate::core) fn damage(&self) -> &[SurfaceDamage] {
        &self.damage
    }

    pub(in crate::core) fn buffer(&self) -> Option<&WlBuffer> {
        self.buffer.as_ref()
    }

    pub(in crate::core) fn opaque_region(&self) -> Option<&[RegionOperation]> {
        self.opaque_region.as_deref()
    }

    pub(in crate::core) fn input_region(&self) -> Option<&[RegionOperation]> {
        self.input_region.as_deref()
    }

    pub(in crate::core) fn frame_callbacks(&self) -> &[FrameCallbackBatch] {
        &self.frame_callbacks
    }

    pub(in crate::core) fn take_frame_callbacks(&mut self) -> Vec<FrameCallbackBatch> {
        std::mem::take(&mut self.frame_callbacks)
    }

    pub(in crate::core) fn next(
        &self,
        buffer: Option<WlBuffer>,
        buffer_offset: SurfaceBufferOffset,
        damage: Vec<SurfaceDamage>,
        opaque_region: Option<Vec<RegionOperation>>,
        input_region: Option<Vec<RegionOperation>>,
        frame_callbacks: Vec<FrameCallbackBatch>,
    ) -> Option<Self> {
        Some(Self {
            generation: self.generation.checked_add(1)?,
            buffer,
            buffer_offset,
            damage,
            opaque_region,
            input_region,
            frame_callbacks,
        })
    }
}
