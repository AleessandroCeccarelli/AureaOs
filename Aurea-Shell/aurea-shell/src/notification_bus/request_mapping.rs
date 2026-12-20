// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Translates one `org.freedesktop.Notifications.Notify` call into an AureaOS
//! notification request. Pure: no D-Bus types, so every rule is unit-tested.
//!
//! Rules:
//! - markup in the body (`<b>`, `<i>`, `<a href>` ...) is reduced to plain text;
//! - title and body are length-bounded;
//! - `actions` pairs become actions, at most four; an action without a label
//!   (the freedesktop `default` click action) is skipped;
//! - `urgency` hint 0/1 map to Low/Normal; **2 (critical) is downgraded to
//!   Normal**, because critical notifications bypass Do Not Disturb and that
//!   privilege belongs to the system, not to an application's own claim;
//! - the `category` hint selects a user-facing category, but applications can
//!   never claim the Alarm, Security or System categories.

use aurea_desktop_api::notifications::{
    MAX_NOTIFICATION_ACTIONS, NotificationAction, NotificationCategory, NotificationLifetime,
    NotificationRequest, NotificationUrgency,
};

const MAX_TITLE_CHARS: usize = 256;
const MAX_BODY_CHARS: usize = 2048;
const MAX_ACTION_ID_CHARS: usize = 64;
const MAX_ACTION_LABEL_CHARS: usize = 64;
/// Timeouts up to this many milliseconds count as a short lifetime.
const SHORT_TIMEOUT_MILLIS: i32 = 7000;

/// The hints the service understands, already extracted from the D-Bus map.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NotifyHints {
    pub urgency: Option<u8>,
    pub category: Option<String>,
}

/// An application notification ready for the manager.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappedNotification {
    pub request: NotificationRequest,
    pub lifetime: NotificationLifetime,
    pub category: NotificationCategory,
}

/// Maps the call; `None` when there is nothing displayable (empty summary).
pub fn map_notify(
    summary: &str,
    body: &str,
    actions: &[String],
    hints: &NotifyHints,
    expire_timeout: i32,
) -> Option<MappedNotification> {
    let title = bounded(&plain_text(summary), MAX_TITLE_CHARS);
    let body = bounded(&plain_text(body), MAX_BODY_CHARS);
    let request = NotificationRequest::new(
        title,
        Some(body),
        urgency(hints.urgency),
        map_actions(actions),
    )?;
    Some(MappedNotification {
        request,
        lifetime: lifetime(expire_timeout),
        category: category(hints.category.as_deref()),
    })
}

fn urgency(hint: Option<u8>) -> NotificationUrgency {
    match hint {
        Some(0) => NotificationUrgency::Low,
        _ => NotificationUrgency::Normal,
    }
}

fn lifetime(expire_timeout: i32) -> NotificationLifetime {
    match expire_timeout {
        i32::MIN..=-1 => NotificationLifetime::SystemDefault,
        // 0 means "never expire"; producers cannot force that, so use the long lifetime.
        0 => NotificationLifetime::Long,
        1..=SHORT_TIMEOUT_MILLIS => NotificationLifetime::Short,
        _ => NotificationLifetime::Long,
    }
}

fn category(hint: Option<&str>) -> NotificationCategory {
    let Some(hint) = hint else {
        return NotificationCategory::General;
    };
    let class = hint.split('.').next().unwrap_or_default();
    match class {
        "email" | "im" => NotificationCategory::Communication,
        "transfer" => NotificationCategory::Download,
        // Everything else, including `device`, `network` and unknown classes,
        // is general. Alarm/Security/System are never granted to applications.
        _ => NotificationCategory::General,
    }
}

fn map_actions(actions: &[String]) -> Vec<NotificationAction> {
    let mut mapped: Vec<NotificationAction> = Vec::new();
    let (pairs, _) = actions.as_chunks::<2>();
    for pair in pairs {
        if mapped.len() >= MAX_NOTIFICATION_ACTIONS {
            break;
        }
        let id = bounded(pair[0].trim(), MAX_ACTION_ID_CHARS);
        let label = bounded(&plain_text(&pair[1]), MAX_ACTION_LABEL_CHARS);
        if mapped.iter().any(|action| action.id() == id) {
            continue;
        }
        if let Some(action) = NotificationAction::new(id, label) {
            mapped.push(action);
        }
    }
    mapped
}

fn bounded(text: &str, max_chars: usize) -> String {
    text.chars()
        .take(max_chars)
        .collect::<String>()
        .trim()
        .to_owned()
}

/// Strips markup tags and decodes the five XML entities.
fn plain_text(markup: &str) -> String {
    let mut out = String::with_capacity(markup.len());
    let mut in_tag = false;
    for character in markup.chars() {
        match character {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if in_tag => {}
            c if c.is_control() && c != '\n' && c != '\t' => {}
            c => out.push(c),
        }
    }
    out.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

#[cfg(test)]
#[path = "../../tests/unit/notification_request_mapping_tests.rs"]
mod tests;
