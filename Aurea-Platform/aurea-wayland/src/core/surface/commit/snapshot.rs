// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Immutable committed surface state visible to downstream consumers.

use std::sync::Arc;

use wayland_server::protocol::wl_buffer::WlBuffer;

use crate::core::region::{RegionOperation, RegionSnapshot};

use super::{
    SurfaceBufferOffset, SurfaceBufferScale, SurfaceBufferTransform, SurfaceDamage,
    SurfaceDamageReservation,
};

/// One committed surface generation and its protocol buffer reference.
///
/// This is an owned, point-in-time protocol-resource snapshot. A clone
/// remains readable after its originating surface is removed from the commit
/// registry; that does not make the surface live again or permit new commits.
/// It is not an imported image, backing-storage lease, renderer-use lease or
/// KMS scanout reference.
#[derive(Clone, Debug)]
pub struct SurfaceCommitSnapshot {
    generation: u64,
    attachment_generation: u64,
    buffer: Option<WlBuffer>,
    buffer_offset: SurfaceBufferOffset,
    buffer_scale: SurfaceBufferScale,
    buffer_transform: SurfaceBufferTransform,
    damage: Arc<[SurfaceDamage]>,
    _damage_reservations: Vec<Arc<SurfaceDamageReservation>>,
    opaque_region: Option<Arc<RegionSnapshot>>,
    input_region: Option<Arc<RegionSnapshot>>,
}

impl SurfaceCommitSnapshot {
    pub(crate) fn initial() -> Self {
        Self {
            generation: 0,
            attachment_generation: 0,
            buffer: None,
            buffer_offset: SurfaceBufferOffset::default(),
            buffer_scale: SurfaceBufferScale::ONE,
            buffer_transform: SurfaceBufferTransform::Normal,
            damage: Arc::from([]),
            _damage_reservations: Vec::new(),
            opaque_region: None,
            input_region: None,
        }
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Monotonic identity generation for applied buffer attachment changes.
    /// Unchanged commits preserve this value; synchronized cached transitions
    /// may advance it more than once before their final snapshot is promoted.
    /// Exact applied attachment generation, used to acquire a consumer lease.
    pub fn attachment_generation(&self) -> u64 {
        self.attachment_generation
    }

    pub fn buffer_offset(&self) -> SurfaceBufferOffset {
        self.buffer_offset
    }

    /// Scale applied when interpreting buffer pixels in surface-local units.
    pub fn buffer_scale(&self) -> SurfaceBufferScale {
        self.buffer_scale
    }

    /// Client-provided transform applied to the buffer contents.
    pub fn buffer_transform(&self) -> SurfaceBufferTransform {
        self.buffer_transform
    }

    /// Returns the logical surface size for a supported shared-memory buffer.
    ///
    /// The width and height are first transformed into surface orientation,
    /// then divided by the positive buffer scale. `None` means there is no
    /// buffer, the buffer is not a wl_shm buffer, or its dimensions violate
    /// the scale divisibility rule.
    pub fn logical_size(&self) -> Option<(u32, u32)> {
        let info = crate::shm::shm_buffer(self.buffer.as_ref()?)?.info()?;
        let (width, height) = if self.buffer_transform.swaps_axes() {
            (info.height, info.width)
        } else {
            (info.width, info.height)
        };
        let scale = self.buffer_scale.get();
        if width % scale != 0 || height % scale != 0 {
            return None;
        }
        Some((width / scale, height / scale))
    }

    pub(in crate::core) fn damage_reservations(&self) -> &[Arc<SurfaceDamageReservation>] {
        &self._damage_reservations
    }

    pub fn damage(&self) -> &[SurfaceDamage] {
        &self.damage
    }

    /// Returns the retained protocol buffer resource for this committed generation.
    ///
    /// The reference keeps the Wayland buffer resource handle alive, not its
    /// backing storage in use by a renderer or display controller. Consumers
    /// must acquire a separate use lease before accessing or presenting it.
    pub fn buffer(&self) -> Option<&WlBuffer> {
        self.buffer.as_ref()
    }

    pub fn opaque_region(&self) -> Option<&[RegionOperation]> {
        self.opaque_region
            .as_deref()
            .map(RegionSnapshot::operations)
    }

    pub fn input_region(&self) -> Option<&[RegionOperation]> {
        self.input_region.as_deref().map(RegionSnapshot::operations)
    }

    pub(in crate::core) fn opaque_region_shared(&self) -> Option<Arc<RegionSnapshot>> {
        self.opaque_region.clone()
    }

    pub(in crate::core) fn input_region_shared(&self) -> Option<Arc<RegionSnapshot>> {
        self.input_region.clone()
    }

    pub(crate) fn next(
        &self,
        attachment_generation: u64,
        buffer: Option<WlBuffer>,
        buffer_offset: SurfaceBufferOffset,
        buffer_scale: SurfaceBufferScale,
        buffer_transform: SurfaceBufferTransform,
        damage: Vec<SurfaceDamage>,
        damage_reservations: Vec<Arc<SurfaceDamageReservation>>,
        opaque_region: Option<Arc<RegionSnapshot>>,
        input_region: Option<Arc<RegionSnapshot>>,
    ) -> Option<Self> {
        Some(Self {
            generation: self.generation.checked_add(1)?,
            attachment_generation,
            buffer,
            buffer_offset,
            buffer_scale,
            buffer_transform,
            damage: Arc::from(damage),
            _damage_reservations: damage_reservations,
            opaque_region,
            input_region,
        })
    }
}
