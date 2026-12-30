// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Stable identities for committed buffer uses and consumer leases.

use wayland_server::{Resource, backend::ObjectId, protocol::wl_buffer::WlBuffer};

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
pub enum BufferUseConsumer {
    Renderer,
    Display,
}

pub(crate) type ConsumerDomain = BufferUseConsumer;


/// Opaque, single-owner token for one consumer's access to an applied buffer use.
///
/// The token is intentionally not Clone. Completion consumes it, preventing
/// ordinary callers from accidentally reporting the same lease twice.
#[derive(Debug)]
pub struct BufferUseLease {
    pub(crate) id: ConsumerLeaseId,
    pub(crate) consumer: BufferUseConsumer,
}

impl BufferUseLease {
    pub(crate) fn new(id: ConsumerLeaseId, consumer: BufferUseConsumer) -> Self {
        Self { id, consumer }
    }

    /// Exact surface whose committed attachment was leased.
    pub fn surface(&self) -> &WaylandSurfaceId {
        self.id.buffer_use().surface()
    }

    /// Attachment generation captured by this lease.
    pub fn attachment_generation(&self) -> u64 {
        self.id.buffer_use().attachment_generation()
    }

    /// Monotonic lease sequence scoped to this attachment.
    pub fn sequence(&self) -> u64 {
        self.id.sequence()
    }

    /// Consumer domain that owns this lease.
    pub fn consumer(&self) -> BufferUseConsumer {
        self.consumer
    }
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
