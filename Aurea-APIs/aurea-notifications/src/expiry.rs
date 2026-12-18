// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Notification Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! How long a presented notification stays on screen.

use std::time::Duration;

use aurea_desktop_api::notifications::{NotificationLifetime, NotificationUrgency};

/// On-screen time; `None` means it stays until the user dismisses it.
/// Producers never get an indefinite lifetime except through urgency policy.
pub const fn on_screen_time(
    urgency: NotificationUrgency,
    lifetime: NotificationLifetime,
) -> Option<Duration> {
    let seconds = match (urgency, lifetime) {
        (NotificationUrgency::Critical, _) => return None,
        (NotificationUrgency::Low, NotificationLifetime::Short) => 3,
        (NotificationUrgency::Low, _) => 5,
        (NotificationUrgency::Normal, NotificationLifetime::Short) => 5,
        (NotificationUrgency::Normal, NotificationLifetime::SystemDefault) => 8,
        (NotificationUrgency::Normal, NotificationLifetime::Long) => 15,
    };
    Some(Duration::from_secs(seconds))
}

#[cfg(test)]
#[path = "../tests/unit/expiry_tests.rs"]
mod tests;
