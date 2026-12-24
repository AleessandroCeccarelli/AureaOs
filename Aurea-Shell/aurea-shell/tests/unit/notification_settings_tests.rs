// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

use std::sync::Arc;

use aurea_desktop_api::desktop_interaction::{
    NotificationSettingsController, NotificationSettingsRequest,
};
use aurea_desktop_api::notifications::{DoNotDisturbMode, NotificationCenterProvider};
use aurea_notifications::NotificationManager;
use aurea_push::{
    AppId, ConnectorToken, DeliverySink, Endpoint, PushManager, PushMessage, PushTransport,
    RegistrationStore, Subscription, TransportEvent,
};

use super::{PushView, build_snapshot, sync_notification_settings};

struct Idle;
impl Subscription for Idle {
    fn stop(&mut self) {}
}
struct NoTransport;
impl PushTransport for NoTransport {
    fn subscribe(
        &self,
        _url: String,
        _on_event: Arc<dyn Fn(TransportEvent) + Send + Sync>,
    ) -> Box<dyn Subscription> {
        Box::new(Idle)
    }
}
struct NoSink;
impl DeliverySink for NoSink {
    fn deliver(&self, _app: &AppId, _message: PushMessage) {}
    fn endpoint_ready(&self, _app: &AppId, _token: &ConnectorToken, _endpoint: &Endpoint) {}
}

fn push_manager(name: &str) -> (PushManager, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("aurea-shell-push-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let manager = PushManager::new(
        RegistrationStore::new(&dir),
        Arc::new(NoTransport),
        Arc::new(NoSink),
    );
    (manager, dir)
}

#[test]
fn snapshot_reports_do_not_disturb_and_push_availability() {
    let off = build_snapshot(Some(DoNotDisturbMode::Off), None);
    assert!(!off.do_not_disturb && !off.push_available && off.push_apps.is_empty());
    let on = build_snapshot(Some(DoNotDisturbMode::PriorityOnly), None);
    assert!(on.do_not_disturb);
    let alarms = build_snapshot(Some(DoNotDisturbMode::AlarmsOnly), None);
    assert!(alarms.do_not_disturb);
    assert!(!build_snapshot(None, None).do_not_disturb);
}

#[test]
fn unnamed_apps_are_listed_by_bus_name() {
    let view = PushView {
        server: "https://ntfy.sh".into(),
        apps: vec![("org.example.App".into(), "t".into(), "  ".into())],
    };
    let snapshot = build_snapshot(None, Some(view));
    assert!(snapshot.push_available);
    assert_eq!(snapshot.push_apps[0].description, "org.example.App");
}

#[test]
fn clicks_change_do_not_disturb_and_remove_push_apps() {
    let notifications = NotificationManager::default();
    let controller = NotificationSettingsController::default();
    let (push, dir) = push_manager("settings");
    push.register(
        AppId::new("org.example.App").unwrap(),
        ConnectorToken::new("tok").unwrap(),
        "Example",
    )
    .unwrap();

    sync_notification_settings(&controller, &notifications, Some(&push));
    let snapshot = controller.snapshot();
    assert!(snapshot.push_available);
    assert_eq!(snapshot.push_apps.len(), 1);
    assert!(!snapshot.do_not_disturb);

    controller.request(NotificationSettingsRequest::SetDoNotDisturb(true));
    controller.request(NotificationSettingsRequest::RemovePushApp {
        app: "org.example.App".into(),
        token: "tok".into(),
    });
    sync_notification_settings(&controller, &notifications, Some(&push));
    assert_eq!(
        notifications.do_not_disturb().unwrap(),
        DoNotDisturbMode::PriorityOnly
    );
    let snapshot = controller.snapshot();
    assert!(snapshot.do_not_disturb);
    assert!(snapshot.push_apps.is_empty());

    controller.request(NotificationSettingsRequest::SetDoNotDisturb(false));
    sync_notification_settings(&controller, &notifications, None);
    assert!(!controller.snapshot().do_not_disturb);
    assert!(!controller.snapshot().push_available);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn confirmed_server_address_is_validated_and_applied() {
    let notifications = NotificationManager::default();
    let controller = NotificationSettingsController::default();
    let (push, dir) = push_manager("server");

    controller.request(NotificationSettingsRequest::SetPushServer(
        "  https://push.example.org ".into(),
    ));
    sync_notification_settings(&controller, &notifications, Some(&push));
    assert_eq!(push.server().as_str(), "https://push.example.org");
    assert!(!controller.snapshot().push_server_rejected);
    assert_eq!(
        controller.snapshot().push_server,
        "https://push.example.org"
    );

    // Plain http to a remote host is refused and the old server stays.
    controller.request(NotificationSettingsRequest::SetPushServer(
        "http://push.example.org".into(),
    ));
    sync_notification_settings(&controller, &notifications, Some(&push));
    assert!(controller.snapshot().push_server_rejected);
    assert_eq!(push.server().as_str(), "https://push.example.org");

    // A valid one clears the refusal; without push service it is refused.
    controller.request(NotificationSettingsRequest::SetPushServer(
        "https://ntfy.sh".into(),
    ));
    sync_notification_settings(&controller, &notifications, Some(&push));
    assert!(!controller.snapshot().push_server_rejected);
    controller.request(NotificationSettingsRequest::SetPushServer(
        "https://ntfy.sh".into(),
    ));
    sync_notification_settings(&controller, &notifications, None);
    assert!(controller.snapshot().push_server_rejected);
    let _ = std::fs::remove_dir_all(dir);
}
