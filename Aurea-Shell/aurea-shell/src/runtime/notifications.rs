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

    /// Publishes one system notification for each confirmed Shield posture transition.
    ///
    /// The revision is consumed exactly once, including when notification
    /// delivery fails, so a transient notification backend outage cannot turn
    /// into a repeated alert storm on every Shell poll.
    pub(super) fn poll_shield_protection_status(&mut self) {
        let Some(snapshot) = self
            .shield_status
            .as_ref()
            .map(|controller| controller.snapshot())
        else {
            return;
        };
        let previous = self.last_shield_status.replace(snapshot);
        let Some(previous) = previous else {
            return;
        };
        if previous.revision == snapshot.revision {
            return;
        }

        let notification = shield_status_notification(previous.state, snapshot.state);

        let (Some(manager), Some((title, body, urgency))) =
            (self.notifications.as_ref(), notification)
        else {
            return;
        };
        let Some(request) = aurea_desktop_api::notifications::NotificationRequest::new(
            title,
            Some(body),
            urgency,
            Vec::new(),
        ) else {
            return;
        };
        if let Err(error) =
            aurea_desktop_api::notifications::NotificationProvider::publish(manager.as_ref(), request)
        {
            eprintln!("AureaOS: could not publish Shield status notification: {error:?}");
        }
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


fn shield_status_notification(
    previous: aurea_desktop_api::security::ShieldProtectionState,
    current: aurea_desktop_api::security::ShieldProtectionState,
) -> Option<(
    &'static str,
    String,
    aurea_desktop_api::notifications::NotificationUrgency,
)> {
    use aurea_desktop_api::security::ShieldProtectionState;

    match (previous, current) {
        (_, ShieldProtectionState::Degraded(reason)) => Some((
            "Aurea Shield protection degraded",
            format!(
                "Shield cannot currently provide its full protection posture ({reason:?}). The service is restricting scan admission where required."
            ),
            aurea_desktop_api::notifications::NotificationUrgency::Critical,
        )),
        (ShieldProtectionState::Degraded(_), ShieldProtectionState::Active) => Some((
            "Aurea Shield protection restored",
            "Shield dependencies are healthy again and the full protection posture has been verified."
                .to_owned(),
            aurea_desktop_api::notifications::NotificationUrgency::Normal,
        )),
        _ => None,
    }
}

#[cfg(test)]
mod shield_status_notification_tests {
    use super::*;
    use aurea_desktop_api::security::{ShieldProtectionDegradation, ShieldProtectionState};

    #[test]
    fn degradation_produces_a_critical_security_notification() {
        let notification = shield_status_notification(
            ShieldProtectionState::Active,
            ShieldProtectionState::Degraded(
                ShieldProtectionDegradation::ScannerUnavailable,
            ),
        )
        .expect("degradation must be announced");
        assert_eq!(notification.0, "Aurea Shield protection degraded");
        assert_eq!(
            notification.2,
            aurea_desktop_api::notifications::NotificationUrgency::Critical
        );
    }

    #[test]
    fn recovery_produces_one_normal_notification() {
        let notification = shield_status_notification(
            ShieldProtectionState::Degraded(
                ShieldProtectionDegradation::ThreatDatabaseStale,
            ),
            ShieldProtectionState::Active,
        )
        .expect("verified recovery must be announced");
        assert_eq!(notification.0, "Aurea Shield protection restored");
        assert_eq!(
            notification.2,
            aurea_desktop_api::notifications::NotificationUrgency::Normal
        );
    }

    #[test]
    fn ordinary_startup_and_shutdown_transitions_are_silent() {
        assert!(
            shield_status_notification(
                ShieldProtectionState::Starting,
                ShieldProtectionState::Active,
            )
            .is_none()
        );
        assert!(
            shield_status_notification(
                ShieldProtectionState::Active,
                ShieldProtectionState::Disabled,
            )
            .is_none()
        );
    }
}
