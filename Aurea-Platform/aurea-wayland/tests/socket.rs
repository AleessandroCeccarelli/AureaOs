// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Socket-name validation tests, kept outside the source tree.

use aurea_wayland::validate_socket_name;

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
