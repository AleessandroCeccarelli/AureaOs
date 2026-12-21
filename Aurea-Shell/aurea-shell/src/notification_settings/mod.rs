// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Backing of the "Notifications" page of System Settings.
//!
//! The compositor draws the page from a shared projection and reports clicks;
//! this module keeps the two services honest:
//!
//! - `projection`: pure build of the projection from the services' state
//! - `requests`: applies the user's clicks to Do Not Disturb and push
//!
//! The Shell calls [`sync_notification_settings`] on every poll.

mod projection;
mod requests;

pub use projection::{PushView, build_snapshot};
pub use requests::apply_settings_requests;

use aurea_desktop_api::desktop_interaction::NotificationSettingsController;
use aurea_desktop_api::notifications::NotificationCenterProvider;
use aurea_notifications::NotificationManager;
use aurea_push::PushManager;

/// Applies pending clicks, then publishes the current state.
pub fn sync_notification_settings(
    controller: &NotificationSettingsController,
    notifications: &NotificationManager,
    push: Option<&PushManager>,
) {
    apply_settings_requests(controller, notifications, push);
    let do_not_disturb = notifications.do_not_disturb().ok();
    let view = push.map(PushView::from_manager);
    controller.publish(build_snapshot(do_not_disturb, view));
}

#[cfg(test)]
#[path = "../../tests/unit/notification_settings_tests.rs"]
mod tests;
