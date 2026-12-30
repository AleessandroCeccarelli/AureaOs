// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Stable identity for one resource-level buffer release cycle.

use wayland_server::{Resource, backend::ObjectId, protocol::wl_buffer::WlBuffer};

use crate::core::buffer_use::BufferUseId;

/// Identifies one exact release cycle of one protocol buffer resource.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct BufferReleaseCycleId {
    resource: ObjectId,
    sequence: u64,
}

impl BufferReleaseCycleId {
    pub(crate) fn new(buffer: &WlBuffer, sequence: u64) -> Option<Self> {
        (sequence != 0).then(|| Self {
            resource: buffer.id(),
            sequence,
        })
    }

    pub(crate) fn resource(&self) -> &ObjectId {
        &self.resource
    }

    pub(crate) fn sequence(&self) -> u64 {
        self.sequence
    }
}

/// Reservation token created before the corresponding surface snapshot publishes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PreparedResourceUse {
    cycle: BufferReleaseCycleId,
    buffer_use: BufferUseId,
}

impl PreparedResourceUse {
    pub(super) fn new(cycle: BufferReleaseCycleId, buffer_use: BufferUseId) -> Self {
        Self { cycle, buffer_use }
    }

    pub(crate) fn cycle(&self) -> &BufferReleaseCycleId {
        &self.cycle
    }

    pub(crate) fn buffer_use(&self) -> &BufferUseId {
        &self.buffer_use
    }
}
