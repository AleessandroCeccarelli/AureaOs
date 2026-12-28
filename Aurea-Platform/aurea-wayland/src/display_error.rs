// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Fatal `wl_display` protocol errors raised by AureaOS limits.
//!
//! `wayland-server` does not generate the `wl_display` interface (the backend
//! owns it), so its error codes are named here once instead of being repeated
//! at every call site.

use wayland_server::backend::protocol::ProtocolError;

/// `wl_display.error.no_memory` from the core protocol.
const WL_DISPLAY_ERROR_NO_MEMORY: u32 = 2;

/// The error that ends a connection which exceeded an AureaOS resource limit.
pub(crate) fn no_memory(message: &str) -> ProtocolError {
    ProtocolError {
        code: WL_DISPLAY_ERROR_NO_MEMORY,
        object_id: 1,
        object_interface: "wl_display".to_owned(),
        message: message.to_owned(),
    }
}
