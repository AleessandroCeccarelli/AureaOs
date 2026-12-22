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
        toasts: aurea_desktop_api::desktop_interaction::NotificationToastController,
        bus: Option<NotificationBusSession>,
    ) {
        self.notifications = Some(manager);
        self.notification_toasts = Some(toasts);
        self.notification_bus = bus;
    }

    /// Connects the "Notifications" settings page to the services it controls.
    pub(crate) fn attach_notification_settings(
        &mut self,
        controller: aurea_desktop_api::desktop_interaction::NotificationSettingsController,
    ) {
        self.notification_settings = Some(controller);
    }

    /// Connects the notification center (Win+N) to the service.
    pub(crate) fn attach_notification_center(
        &mut self,
        controller: aurea_desktop_api::desktop_interaction::NotificationCenterController,
        names: Arc<dyn crate::notification_toasts::ApplicationNames>,
    ) {
        self.notification_center = Some((controller, names));
    }

    /// Connects the Quick Settings toggle tiles to the services they control.
    pub(crate) fn attach_quick_tiles(
        &mut self,
        controller: aurea_desktop_api::desktop_interaction::QuickTilesController,
    ) {
        self.quick_tiles = Some(std::sync::Mutex::new(
            crate::quick_tiles::QuickTilesService::new(
                controller,
                Arc::new(crate::quick_tiles::RfkillSwitch),
            ),
        ));
    }

    /// The session's notification manager, for presentation and the center.
    pub fn notifications(&self) -> Option<Arc<NotificationManager>> {
        self.notifications.as_ref().map(Arc::clone)
    }

    /// Retires notifications whose on-screen time is over.
    pub(super) fn expire_notifications(&self) {
        self.sync_hardware_keys();
        self.sync_quick_sliders();
        let Some(manager) = &self.notifications else {
            return;
        };
        manager.expire_due();
        if let Some(toasts) = &self.notification_toasts {
            crate::notification_toasts::apply_toast_requests(toasts, manager);
        }
        if let Some((center, names)) = &self.notification_center {
            crate::notification_center::sync_notification_center(center, manager, names.as_ref());
        }
        if let Some(tiles) = &self.quick_tiles {
            tiles
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .sync(manager, std::time::Instant::now());
        }
        if let Some(settings) = &self.notification_settings {
            let push = self.push_bus.as_ref().map(|session| session.manager());
            crate::notification_settings::sync_notification_settings(
                settings,
                manager,
                push.map(|manager| manager.as_ref()),
            );
        }
    }
}
