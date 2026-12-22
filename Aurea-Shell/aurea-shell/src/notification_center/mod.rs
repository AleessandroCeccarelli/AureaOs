// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Backing of the notification center (Win+N).
//!
//! - `projection`: the service's center entries as the compositor's projection
//! - `requests`: applies removing one entry or clearing all
//!
//! The Shell calls [`sync_notification_center`] on every poll.

mod projection;
mod requests;

pub use projection::center_entries;
pub use requests::apply_center_requests;

use aurea_desktop_api::desktop_interaction::NotificationCenterController;
use aurea_notifications::NotificationManager;

use crate::notification_toasts::ApplicationNames;

/// Applies pending clicks, then publishes what the center remembers.
pub fn sync_notification_center(
    controller: &NotificationCenterController,
    manager: &NotificationManager,
    names: &dyn ApplicationNames,
) {
    apply_center_requests(controller, manager);
    controller.publish(center_entries(manager, names));
}

#[cfg(test)]
#[path = "../../tests/unit/notification_center_tests.rs"]
mod tests;
