// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Stable identities for committed buffer uses and consumer leases.

use wayland_server::{backend::ObjectId, protocol::wl_buffer::WlBuffer};

use crate::core::surface::WaylandSurfaceId;

/// Identifies one applied attachment of one exact wl_buffer resource.
///
/// Surface snapshot generations are deliberately excluded: an Unchanged
/// commit advances snapshot state without creating a new attachment identity.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct BufferUseId {
    surface: WaylandSurfaceId,
    attachment_generation: u64,
    buffer: ObjectId,
}

impl BufferUseId {
    /// Creates an identity from an applied attachment transition.
    ///
    /// Callers must supply a non-zero, checked attachment generation and must
    /// invoke this only when the attachment becomes current, never for a
    /// pending or synchronized-cached intermediate attachment.
    pub(crate) fn new(
        surface: WaylandSurfaceId,
        attachment_generation: u64,
        buffer: &WlBuffer,
    ) -> Option<Self> {
        if attachment_generation == 0 {
            return None;
        }

        Some(Self {
            surface,
            attachment_generation,
            buffer: buffer.id(),
        })
    }

    pub(crate) fn surface(&self) -> &WaylandSurfaceId {
        &self.surface
    }

    pub(crate) fn attachment_generation(&self) -> u64 {
        self.attachment_generation
    }

    pub(crate) fn buffer_object_id(&self) -> &ObjectId {
        &self.buffer
    }
}

/// Identifies the subsystem that acquired a buffer-use lease.
///
/// Concrete renderer and output submission identifiers are intentionally
/// carried by the lease token in a later integration step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum ConsumerDomain {
    Renderer,
    Display,
}

/// Identifies one acquisition under an exact BufferUse.
///
/// The sequence is scoped to the BufferUseId; the pair is the complete lease
/// identity. It must be allocated with checked arithmetic by the registry.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ConsumerLeaseId {
    buffer_use: BufferUseId,
    sequence: u64,
}

impl ConsumerLeaseId {
    pub(crate) fn new(buffer_use: BufferUseId, sequence: u64) -> Option<Self> {
        if sequence == 0 {
            return None;
        }

        Some(Self {
            buffer_use,
            sequence,
        })
    }

    pub(crate) fn buffer_use(&self) -> &BufferUseId {
        &self.buffer_use
    }

    pub(crate) fn sequence(&self) -> u64 {
        self.sequence
    }
}
