// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Push
// Copyright (C) 2026 Alessandro Ceccarelli

//! Topics: the secret part of an endpoint.
//!
//! Anyone who knows a topic can push to it, so topics are random and long.

use std::io::Read;

const PREFIX: &str = "aurea-";
const RANDOM_BYTES: usize = 16;

/// A fresh topic from the operating system's random source.
pub fn new_topic() -> std::io::Result<String> {
    let mut bytes = [0_u8; RANDOM_BYTES];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(topic_from_bytes(&bytes))
}

pub(crate) fn topic_from_bytes(bytes: &[u8; RANDOM_BYTES]) -> String {
    let mut topic = String::from(PREFIX);
    for byte in bytes {
        topic.push_str(&format!("{byte:02x}"));
    }
    topic
}

/// Whether `value` has the shape of a topic made by [`new_topic`].
pub fn is_valid_topic(value: &str) -> bool {
    value.strip_prefix(PREFIX).is_some_and(|rest| {
        rest.len() == RANDOM_BYTES * 2 && rest.bytes().all(|b| b.is_ascii_hexdigit())
    })
}
