// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Buffer attachment delta captured from wl_surface requests.

use wayland_server::protocol::wl_buffer::WlBuffer;

/// Distinguishes no attachment request from an explicit null-buffer detach.
#[derive(Clone, Debug)]
pub(in crate::core) enum BufferAttachmentDelta {
    Unchanged,
    Attach(WlBuffer),
    Detach,
}
