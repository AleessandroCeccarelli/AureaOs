// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal notifications
// Copyright (C) 2026 Alessandro Ceccarelli

//! Wording of the "command finished" notification.

use std::time::Duration;

use aurea_desktop_api::notifications::{
    NotificationAction, NotificationRequest, NotificationUrgency,
};
use aurea_human_interfaces::localization::TerminalText as T;

use super::CommandReport;
use crate::labels::text;

/// `45s`, `3m 05s`, `1h 02m`.
pub fn format_duration(duration: Duration) -> String {
    let total = duration.as_secs();
    match total {
        0..=59 => format!("{total}s"),
        60..=3599 => format!("{}m {:02}s", total / 60, total % 60),
        _ => format!("{}h {:02}m", total / 3600, (total % 3600) / 60),
    }
}

/// Fills a catalog template; the tab title is user data and goes in last so
/// a title containing `{time}` is never expanded.
fn fill(template: &str, tab: &str, time: &str, code: Option<i32>) -> String {
    let mut out = template.replace("{time}", time);
    if let Some(code) = code {
        out = out.replace("{code}", &code.to_string());
    }
    out.replace("{tab}", tab)
}

/// Action id the service reports when the user clicks the notification.
pub const SHOW_ACTION: &str = "default";

/// The notification for `report`; failures are more urgent than successes.
pub fn command_finished_request(
    tab_title: &str,
    report: CommandReport,
) -> Option<NotificationRequest> {
    let took = format_duration(report.duration);
    let (title, body, urgency) = match report.exit_code {
        Some(0) | None => (
            text(T::CommandFinished),
            fill(text(T::FinishedBody), tab_title, &took, None),
            NotificationUrgency::Low,
        ),
        Some(code) => (
            text(T::CommandFailed),
            fill(text(T::FailedBody), tab_title, &took, Some(code)),
            NotificationUrgency::Normal,
        ),
    };
    // The "default" action is what a click on the notification body invokes
    // (Desktop Notifications spec); it brings the tab to the front.
    let show = NotificationAction::new(SHOW_ACTION, text(T::ShowTab))?;
    NotificationRequest::new(title, Some(body), urgency, vec![show])
}

#[cfg(test)]
#[path = "../../tests/unit/notify_message_tests.rs"]
mod tests;
