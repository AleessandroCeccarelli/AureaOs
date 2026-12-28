// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_wayland::generate_token_secret;

#[test]
fn secrets_are_32_lowercase_hex_characters() {
    let secret = generate_token_secret().unwrap();
    assert_eq!(secret.len(), 32);
    assert!(
        secret
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    );
}

#[test]
fn secrets_do_not_repeat() {
    let secrets: std::collections::HashSet<_> =
        (0..200).map(|_| generate_token_secret().unwrap()).collect();
    assert_eq!(secrets.len(), 200);
}
