// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Failures while capturing an exact scene surface for rendering.

use aurea_wayland::BufferUseLeaseError;

#[derive(Debug)]
pub enum RendererInputError {
    /// The current committed surface no longer matches the scene node.
    StaleCommit,
    /// A scene node has no attached buffer to render.
    MissingBuffer,
    /// The Wayland buffer-use registry rejected or could not account for a lease.
    Lease(BufferUseLeaseError),
}

impl From<BufferUseLeaseError> for RendererInputError {
    fn from(error: BufferUseLeaseError) -> Self {
        Self::Lease(error)
    }
}
