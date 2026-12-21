// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Push
// Copyright (C) 2026 Alessandro Ceccarelli

//! The ntfy JSON event stream, one JSON object per line.

use crate::base64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NtfyEvent {
    /// Subscription established or still alive; nothing to deliver.
    Quiet,
    Message {
        id: String,
        payload: Vec<u8>,
    },
}

/// Parses one line. Unknown or malformed lines are `Quiet`, never an error,
/// so a server extension cannot break delivery.
pub fn parse_event(line: &str) -> NtfyEvent {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(line) else {
        return NtfyEvent::Quiet;
    };
    if value.get("event").and_then(|e| e.as_str()) != Some("message") {
        return NtfyEvent::Quiet;
    }
    let (Some(id), Some(message)) = (
        value.get("id").and_then(|v| v.as_str()),
        value.get("message").and_then(|v| v.as_str()),
    ) else {
        return NtfyEvent::Quiet;
    };
    let payload = if value.get("encoding").and_then(|v| v.as_str()) == Some("base64") {
        match base64::decode(message) {
            Some(bytes) => bytes,
            None => return NtfyEvent::Quiet,
        }
    } else {
        message.as_bytes().to_vec()
    };
    NtfyEvent::Message {
        id: id.to_owned(),
        payload,
    }
}
