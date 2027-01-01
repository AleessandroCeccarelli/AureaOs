// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Safe owned pixel copies from leased shared-memory surface buffers.

use aurea_wayland::{ShmPixels, ShmReadError, shm_buffer};

use super::RendererSurfaceFrame;

/// Failure while copying a committed surface's shared-memory pixels.
#[derive(Debug)]
pub enum RendererSurfaceReadError {
    /// The commit has no attached buffer.
    MissingBuffer,
    /// The attached buffer was not created by the supported `wl_shm` path.
    UnsupportedBuffer,
    /// The `wl_shm` resource exists but its contents were refused or unavailable.
    UnavailableSharedMemory,
    /// Reading the client-owned pool failed or found a truncated pool.
    Read(ShmReadError),
}

pub(super) fn copy_pixels(
    frame: &RendererSurfaceFrame,
) -> Result<ShmPixels, RendererSurfaceReadError> {
    let buffer = frame
        .content()
        .buffer()
        .ok_or(RendererSurfaceReadError::MissingBuffer)?;
    let shared_memory = shm_buffer(buffer).ok_or(RendererSurfaceReadError::UnsupportedBuffer)?;
    shared_memory
        .read_pixels()
        .ok_or(RendererSurfaceReadError::UnavailableSharedMemory)?
        .map_err(RendererSurfaceReadError::Read)
}
