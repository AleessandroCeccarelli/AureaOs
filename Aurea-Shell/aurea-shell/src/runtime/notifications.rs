// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session ownership of the system notification service.

use super::*;
use crate::notification_bus::NotificationBusSession;
use aurea_notifications::NotificationManager;

impl ShellRuntime {
    /// Keeps the notification service and its session-bus endpoint alive.
    pub(crate) fn attach_notification_service(
        &mut self,
        manager: Arc<NotificationManager>,
        bus: Option<NotificationBusSession>,
    ) {
        self.notifications = Some(manager);
        self.notification_bus = bus;
    }

    /// The session's notification manager, for presentation and the center.
    pub fn notifications(&self) -> Option<Arc<NotificationManager>> {
        self.notifications.as_ref().map(Arc::clone)
    }

    /// Retires notifications whose on-screen time is over.
    pub(super) fn expire_notifications(&self) {
        if let Some(manager) = &self.notifications {
            manager.expire_due();
        }
    }
}
