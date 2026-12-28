// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Listening-socket policy owned by AureaOS.

use std::io;

/// Maximum number of simultaneous local Wayland clients.
pub const MAX_WAYLAND_CLIENTS: usize = 64;

/// Validates a Wayland socket basename before it reaches the runtime directory.
///
/// Linux `sockaddr_un.sun_path` is 108 bytes including the trailing NUL, so
/// the socket name itself is limited to 107 bytes. Restricting the alphabet
/// prevents path separators and control characters from escaping the runtime
/// directory namespace.
pub fn validate_socket_name(socket_name: &str) -> io::Result<()> {
    const MAX_SOCKET_NAME_BYTES: usize = 107;

    let valid = !socket_name.is_empty()
        && socket_name.len() <= MAX_SOCKET_NAME_BYTES
        && socket_name != "."
        && socket_name != ".."
        && socket_name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'));

    if valid {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Wayland socket name must be a valid basename of at most 107 ASCII bytes",
        ))
    }
}
