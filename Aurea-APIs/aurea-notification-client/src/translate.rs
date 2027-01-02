// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Notification Client
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pure translation between the Aurea contract and the freedesktop wire form.

use aurea_desktop_api::notifications::{
    NotificationError, NotificationRequest, NotificationUrgency,
};

/// Flat `[id, label, id, label, …]` list required by the specification.
pub(crate) fn flatten_actions(request: &NotificationRequest) -> Vec<String> {
    request
        .actions()
        .iter()
        .flat_map(|action| [action.id().to_owned(), action.label().to_owned()])
        .collect()
}

/// Value of the `urgency` hint.
pub(crate) const fn urgency_byte(urgency: NotificationUrgency) -> u8 {
    match urgency {
        NotificationUrgency::Low => 0,
        NotificationUrgency::Normal => 1,
        NotificationUrgency::Critical => 2,
    }
}

/// Maps a D-Bus error name to the contract's error.
pub(crate) fn error_for_name(name: &str) -> NotificationError {
    match name {
        "org.freedesktop.DBus.Error.AccessDenied" => NotificationError::AccessDenied,
        "org.freedesktop.DBus.Error.InvalidArgs" => NotificationError::InvalidRequest,
        "org.freedesktop.DBus.Error.LimitsExceeded" => NotificationError::RateLimited,
        "org.freedesktop.DBus.Error.AccessDenied" => NotificationError::AccessDenied,
        _ => NotificationError::Unavailable,
    }
}
