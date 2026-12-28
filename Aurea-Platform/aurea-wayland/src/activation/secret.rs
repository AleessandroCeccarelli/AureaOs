// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Unguessable token strings.

use std::{fs::File, io::Read};

/// Bytes of randomness in a token (128 bits).
const SECRET_BYTES: usize = 16;

/// A fresh random token as 32 lowercase hexadecimal characters, or `None`
/// when the system's random source cannot be read. A token is never derived
/// from a counter or the clock: anyone who could guess one could steal focus.
pub fn generate_token_secret() -> Option<String> {
    let mut bytes = [0_u8; SECRET_BYTES];
    File::open("/dev/urandom")
        .and_then(|mut source| source.read_exact(&mut bytes))
        .ok()?;
    let mut text = String::with_capacity(SECRET_BYTES * 2);
    for byte in bytes {
        text.push(char::from_digit(u32::from(byte >> 4), 16)?);
        text.push(char::from_digit(u32::from(byte & 0xf), 16)?);
    }
    Some(text)
}
