// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Strict decoder for authoritative D-Bus unique-name owner-loss signals.

use zbus::Message;

const DBUS_DAEMON: &str = "org.freedesktop.DBus";
const DBUS_PATH: &str = "/org/freedesktop/DBus";
const DBUS_INTERFACE: &str = "org.freedesktop.DBus";
const NAME_OWNER_CHANGED: &str = "NameOwnerChanged";

/// Returns the unique name whose ownership has ended, and ignores every
/// unrelated, malformed, replacement or non-authoritative signal.
///
/// The signal body is the standard `(name, old_owner, new_owner)` tuple.
/// Only a transition from a non-empty old owner to an empty new owner
/// invalidates a unique-name registration.
pub fn lost_unique_sender(message: &Message) -> Option<String> {
    let header = message.header();

    if header.sender()?.to_string() != DBUS_DAEMON
        || header.path()?.to_string() != DBUS_PATH
        || header.interface()?.to_string() != DBUS_INTERFACE
        || header.member()?.to_string() != NAME_OWNER_CHANGED
    {
        return None;
    }

    let (name, old_owner, new_owner) = message
        .body()
        .deserialize::<(String, String, String)>()
        .ok()?;

    if name != old_owner || !new_owner.is_empty() || !is_unique_sender(&name) {
        return None;
    }

    Some(name)
}

fn is_unique_sender(sender: &str) -> bool {
    sender.len() <= 255
        && sender.starts_with(':')
        && sender.len() > 1
        && sender[1..].split('.').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
        })
}
