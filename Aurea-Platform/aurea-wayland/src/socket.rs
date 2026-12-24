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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_safe_socket_names() {
        assert!(validate_socket_name("wayland-0").is_ok());
        assert!(validate_socket_name("aurea.session_1").is_ok());
    }

    #[test]
    fn rejects_empty_dot_and_parent_names() {
        assert!(validate_socket_name("").is_err());
        assert!(validate_socket_name(".").is_err());
        assert!(validate_socket_name("..").is_err());
    }

    #[test]
    fn rejects_path_separators_and_control_characters() {
        assert!(validate_socket_name("../wayland-0").is_err());
        assert!(validate_socket_name("wayland/0").is_err());
        assert!(validate_socket_name("wayland\n0").is_err());
    }

    #[test]
    fn enforces_unix_socket_path_limit() {
        assert!(validate_socket_name(&"a".repeat(107)).is_ok());
        assert!(validate_socket_name(&"a".repeat(108)).is_err());
    }

    #[test]
    fn rejects_non_ascii_names() {
        assert!(validate_socket_name("wayland-é").is_err());
    }
}
