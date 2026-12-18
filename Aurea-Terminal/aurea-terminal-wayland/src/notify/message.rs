// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal notifications
// Copyright (C) 2026 Alessandro Ceccarelli

//! Wording of the "command finished" notification.

use std::time::Duration;

use aurea_desktop_api::notifications::{NotificationRequest, NotificationUrgency};

use super::CommandReport;

/// `45s`, `3m 05s`, `1h 02m`.
pub fn format_duration(duration: Duration) -> String {
    let total = duration.as_secs();
    match total {
        0..=59 => format!("{total}s"),
        60..=3599 => format!("{}m {:02}s", total / 60, total % 60),
        _ => format!("{}h {:02}m", total / 3600, (total % 3600) / 60),
    }
}

/// The notification for `report`; failures are more urgent than successes.
pub fn command_finished_request(
    tab_title: &str,
    report: CommandReport,
) -> Option<NotificationRequest> {
    let took = format_duration(report.duration);
    let (title, body, urgency) = match report.exit_code {
        Some(0) | None => (
            "Command finished",
            format!("{tab_title} · took {took}"),
            NotificationUrgency::Low,
        ),
        Some(code) => (
            "Command failed",
            format!("{tab_title} · exit status {code} after {took}"),
            NotificationUrgency::Normal,
        ),
    };
    NotificationRequest::new(title, Some(body), urgency, Vec::new())
}

#[cfg(test)]
#[path = "../../tests/unit/notify_message_tests.rs"]
mod tests;
