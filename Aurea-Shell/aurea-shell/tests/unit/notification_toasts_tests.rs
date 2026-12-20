// SPDX-License-Identifier: GPL-3.0-or-later
use std::sync::Arc;

use aurea_desktop_api::desktop::{DesktopApplication, DesktopApplicationsController};
use aurea_desktop_api::desktop_interaction::{NotificationToastController, ToastRequest};
use aurea_desktop_api::notifications::{
    NotificationAction, NotificationCategory, NotificationProvider, NotificationRequest,
    NotificationUrgency,
};
use aurea_notifications::{
    NotificationConfig, NotificationManager, NotificationSource, SystemClock,
};

use super::{CatalogApplicationNames, ToastSink, apply_toast_requests};

struct Fixture {
    toasts: NotificationToastController,
    manager: Arc<NotificationManager>,
}

fn fixture() -> Fixture {
    let applications = DesktopApplicationsController::default();
    applications.publish([DesktopApplication {
        desktop_entry_id: "org.example.Mail.desktop".into(),
        name: "Mail".into(),
        icon: None,
        comment: None,
        categories: Vec::new(),
        keywords: Vec::new(),
    }]);
    let toasts = NotificationToastController::default();
    let sink = Arc::new(ToastSink::new(
        toasts.clone(),
        Arc::new(CatalogApplicationNames::new(applications)),
    ));
    let manager = Arc::new(NotificationManager::new(
        NotificationConfig::default(),
        sink,
        Arc::new(SystemClock),
    ));
    Fixture { toasts, manager }
}

fn app(id: &str) -> NotificationSource {
    NotificationSource::application(id, NotificationCategory::Communication).unwrap()
}

fn request(title: &str, actions: &[&str]) -> NotificationRequest {
    NotificationRequest::new(
        title,
        Some("body".into()),
        NotificationUrgency::Normal,
        actions
            .iter()
            .map(|id| NotificationAction::new(*id, *id).unwrap())
            .collect(),
    )
    .unwrap()
}

#[test]
fn a_published_notification_becomes_a_toast_with_the_applications_name() {
    let f = fixture();
    f.manager
        .scoped(app("org.example.Mail"))
        .publish(request("New message", &["reply"]))
        .unwrap();
    let shown = f.toasts.snapshot().entries;
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].app_name.as_deref(), Some("Mail"));
    assert_eq!(shown[0].title, "New message");
    assert_eq!(shown[0].actions.len(), 1);
}

#[test]
fn an_unknown_sender_has_no_name_and_the_system_is_called_aureaos() {
    let f = fixture();
    f.manager
        .scoped(app("org.example.Unknown"))
        .publish(request("hello", &[]))
        .unwrap();
    f.manager
        .scoped(NotificationSource::system())
        .publish(request("Update ready", &[]))
        .unwrap();
    let shown = f.toasts.snapshot().entries;
    assert_eq!(shown[0].app_name.as_deref(), Some("AureaOS"));
    assert_eq!(shown[1].app_name, None);
}

#[test]
fn the_newest_notification_comes_first() {
    let f = fixture();
    let mail = f.manager.scoped(app("org.example.Mail"));
    mail.publish(request("first", &[])).unwrap();
    mail.publish(request("second", &[])).unwrap();
    let titles: Vec<_> = f
        .toasts
        .snapshot()
        .entries
        .into_iter()
        .map(|entry| entry.title)
        .collect();
    assert_eq!(titles, ["second", "first"]);
}

#[test]
fn closing_one_toast_dismisses_only_that_notification() {
    let f = fixture();
    let mail = f.manager.scoped(app("org.example.Mail"));
    let first = mail.publish(request("first", &[])).unwrap();
    mail.publish(request("second", &[])).unwrap();
    f.toasts.request(ToastRequest::Dismiss(first));
    apply_toast_requests(&f.toasts, &f.manager);
    let titles: Vec<_> = f
        .toasts
        .snapshot()
        .entries
        .into_iter()
        .map(|entry| entry.title)
        .collect();
    assert_eq!(titles, ["second"]);
}

#[test]
fn close_all_clears_every_toast_and_the_center_marks_them_dismissed() {
    let f = fixture();
    let mail = f.manager.scoped(app("org.example.Mail"));
    mail.publish(request("a", &[])).unwrap();
    mail.publish(request("b", &[])).unwrap();
    f.toasts.request(ToastRequest::DismissAll);
    apply_toast_requests(&f.toasts, &f.manager);
    assert!(f.toasts.snapshot().entries.is_empty());
    assert!(f.manager.active().is_empty());
}

#[test]
fn pressing_an_action_reaches_the_service_and_removes_the_toast() {
    let f = fixture();
    let events = f.manager.subscribe();
    let id = f
        .manager
        .scoped(app("org.example.Mail"))
        .publish(request("New message", &["reply"]))
        .unwrap();
    f.toasts.request(ToastRequest::Invoke {
        id: id.clone(),
        action_id: "reply".into(),
    });
    apply_toast_requests(&f.toasts, &f.manager);
    assert!(f.toasts.snapshot().entries.is_empty());
    let invoked = events.try_iter().any(|event| {
        matches!(
            event,
            aurea_desktop_api::notifications::NotificationLifecycleEvent::ActionInvoked { .. }
        )
    });
    assert!(invoked);
}

#[test]
fn an_action_the_notification_does_not_offer_is_rejected() {
    let f = fixture();
    let id = f
        .manager
        .scoped(app("org.example.Mail"))
        .publish(request("New message", &["reply"]))
        .unwrap();
    f.toasts.request(ToastRequest::Invoke {
        id,
        action_id: "delete-everything".into(),
    });
    apply_toast_requests(&f.toasts, &f.manager);
    assert_eq!(f.toasts.snapshot().entries.len(), 1);
}
