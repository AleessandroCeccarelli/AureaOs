use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aurea_desktop_api::notifications::{
    DoNotDisturbMode, NotificationAction, NotificationActionResult, NotificationCategory,
    NotificationCenterProvider, NotificationError, NotificationId, NotificationLifecycleEvent,
    NotificationLifetime, NotificationProvider, NotificationRequest, NotificationUrgency,
};

use super::{NotificationConfig, NotificationManager};
use crate::clock::Clock;
use crate::record::NotificationRecord;
use crate::sink::PresentationSink;
use crate::source::NotificationSource;

struct ManualClock {
    base: Instant,
    offset: Mutex<Duration>,
}

impl ManualClock {
    fn advance(&self, by: Duration) {
        *self.offset.lock().unwrap() += by;
    }
}

impl Clock for ManualClock {
    fn now(&self) -> Instant {
        self.base + *self.offset.lock().unwrap()
    }
}

#[derive(Default)]
struct RecordingSink {
    presented: Mutex<Vec<String>>,
    withdrawn: Mutex<Vec<String>>,
}

impl PresentationSink for RecordingSink {
    fn present(&self, record: &NotificationRecord) {
        self.presented
            .lock()
            .unwrap()
            .push(record.id.as_str().to_owned());
    }
    fn withdraw(&self, id: &NotificationId) {
        self.withdrawn.lock().unwrap().push(id.as_str().to_owned());
    }
}

fn setup(
    limit: usize,
) -> (
    Arc<NotificationManager>,
    Arc<RecordingSink>,
    Arc<ManualClock>,
) {
    let sink = Arc::new(RecordingSink::default());
    let clock = Arc::new(ManualClock {
        base: Instant::now(),
        offset: Mutex::new(Duration::ZERO),
    });
    let manager = Arc::new(NotificationManager::new(
        NotificationConfig {
            history_capacity: 10,
            rate_limit_max: limit,
            rate_limit_window: Duration::from_secs(10),
        },
        sink.clone(),
        clock.clone(),
    ));
    (manager, sink, clock)
}

fn request(urgency: NotificationUrgency) -> NotificationRequest {
    NotificationRequest::new("Done", Some("body".into()), urgency, vec![]).unwrap()
}

fn app(name: &str, category: NotificationCategory) -> NotificationSource {
    NotificationSource::application(name, category).unwrap()
}

#[test]
fn publish_presents_records_and_announces() {
    let (manager, sink, _) = setup(5);
    let events = manager.subscribe();
    let notifier = manager.scoped(app("org.aureaos.Terminal", NotificationCategory::General));
    let id = notifier
        .publish(request(NotificationUrgency::Normal))
        .unwrap();
    assert_eq!(*sink.presented.lock().unwrap(), [id.as_str()]);
    assert_eq!(manager.active().len(), 1);
    assert!(matches!(
        events.try_recv(),
        Ok(NotificationLifecycleEvent::Published { .. })
    ));
}

#[test]
fn do_not_disturb_keeps_general_notifications_in_the_center_only() {
    let (manager, sink, _) = setup(5);
    manager
        .set_do_not_disturb(DoNotDisturbMode::AlarmsOnly)
        .unwrap();
    let notifier = manager.scoped(app("app", NotificationCategory::General));
    notifier
        .publish(request(NotificationUrgency::Normal))
        .unwrap();
    assert!(sink.presented.lock().unwrap().is_empty());
    assert_eq!(manager.history().len(), 1);
    notifier
        .publish(request(NotificationUrgency::Critical))
        .unwrap();
    assert_eq!(sink.presented.lock().unwrap().len(), 1);
}

#[test]
fn rate_limit_applies_to_applications_but_not_the_system() {
    let (manager, _, _) = setup(1);
    let notifier = manager.scoped(app("app", NotificationCategory::General));
    notifier
        .publish(request(NotificationUrgency::Normal))
        .unwrap();
    assert_eq!(
        notifier.publish(request(NotificationUrgency::Normal)),
        Err(NotificationError::RateLimited)
    );
    assert!(
        manager
            .publish(request(NotificationUrgency::Normal))
            .is_ok()
    );
    assert!(
        manager
            .publish(request(NotificationUrgency::Normal))
            .is_ok()
    );
}

#[test]
fn only_the_producer_or_the_system_can_dismiss() {
    let (manager, sink, _) = setup(5);
    let owner = manager.scoped(app("a", NotificationCategory::General));
    let other = manager.scoped(app("b", NotificationCategory::General));
    let id = owner.publish(request(NotificationUrgency::Normal)).unwrap();
    assert_eq!(other.dismiss(&id), Err(NotificationError::AccessDenied));
    owner.dismiss(&id).unwrap();
    assert_eq!(*sink.withdrawn.lock().unwrap(), [id.as_str()]);
    assert_eq!(owner.dismiss(&id), Err(NotificationError::NotFound));
    let second = owner.publish(request(NotificationUrgency::Normal)).unwrap();
    manager.dismiss(&second).unwrap();
}

#[test]
fn presented_notifications_expire_but_critical_ones_do_not() {
    let (manager, sink, clock) = setup(5);
    let notifier = manager.scoped(app("a", NotificationCategory::General));
    notifier
        .publish_with(
            request(NotificationUrgency::Normal),
            NotificationLifetime::Short,
        )
        .unwrap();
    notifier
        .publish(request(NotificationUrgency::Critical))
        .unwrap();
    assert_eq!(manager.expire_due(), 0);
    clock.advance(Duration::from_secs(60));
    assert_eq!(manager.expire_due(), 1);
    assert_eq!(sink.withdrawn.lock().unwrap().len(), 1);
    assert_eq!(manager.active().len(), 1);
}

#[test]
fn actions_are_validated_against_the_original_notification() {
    let (manager, _, _) = setup(5);
    let action = NotificationAction::new("open", "Open").unwrap();
    let with_action =
        NotificationRequest::new("t", None, NotificationUrgency::Normal, vec![action]).unwrap();
    let id = manager
        .scoped(app("a", NotificationCategory::General))
        .publish(with_action)
        .unwrap();
    assert_eq!(
        manager.invoke_action(&id, "rm -rf"),
        NotificationActionResult::Rejected
    );
    assert_eq!(
        manager.invoke_action(&id, "open"),
        NotificationActionResult::Accepted
    );
    assert_eq!(
        manager.invoke_action(&id, "open"),
        NotificationActionResult::Rejected
    );
    let ghost = NotificationId::new("nope").unwrap();
    assert_eq!(
        manager.invoke_action(&ghost, "open"),
        NotificationActionResult::Unavailable
    );
}

#[test]
fn clearing_history_withdraws_what_is_shown() {
    let (manager, sink, _) = setup(5);
    manager
        .publish(request(NotificationUrgency::Normal))
        .unwrap();
    manager.clear_history().unwrap();
    assert!(manager.history().is_empty());
    assert_eq!(sink.withdrawn.lock().unwrap().len(), 1);
}

#[test]
fn center_lists_notifications_and_removal_works_once() {
    let manager = NotificationManager::default();
    let request =
        NotificationRequest::new("Kept", None, NotificationUrgency::Normal, Vec::new()).unwrap();
    let kept = manager.publish(request).unwrap();
    assert_eq!(manager.center_entries().len(), 1);
    manager.remove_from_center(&kept).unwrap();
    assert!(manager.center_entries().is_empty());
    assert!(manager.remove_from_center(&kept).is_err());
}

#[test]
fn an_activation_token_reaches_subscribers_before_the_action_and_only_while_active() {
    let (manager, _, _) = setup(5);
    let events = manager.subscribe();
    let action = NotificationAction::new("default", "Show").unwrap();
    let request =
        NotificationRequest::new("t", None, NotificationUrgency::Normal, vec![action]).unwrap();
    let id = manager
        .scoped(app("a", NotificationCategory::General))
        .publish(request)
        .unwrap();

    assert_eq!(
        manager.provide_activation_token(&id, ""),
        NotificationActionResult::Rejected
    );
    assert_eq!(
        manager.provide_activation_token(&id, "tok"),
        NotificationActionResult::Accepted
    );
    assert_eq!(
        manager.invoke_action(&id, "default"),
        NotificationActionResult::Accepted
    );
    // A token after the action is too late.
    assert_eq!(
        manager.provide_activation_token(&id, "late"),
        NotificationActionResult::Rejected
    );
    let ghost = NotificationId::new("nope").unwrap();
    assert_eq!(
        manager.provide_activation_token(&ghost, "tok"),
        NotificationActionResult::Unavailable
    );

    let seen: Vec<_> = events.try_iter().collect();
    let token_at = seen
        .iter()
        .position(|event| matches!(event, NotificationLifecycleEvent::ActivationToken { token, .. } if token == "tok"))
        .expect("token event");
    let action_at = seen
        .iter()
        .position(|event| matches!(event, NotificationLifecycleEvent::ActionInvoked { .. }))
        .expect("action event");
    assert!(token_at < action_at);
    assert_eq!(
        seen.iter()
            .filter(|event| matches!(event, NotificationLifecycleEvent::ActivationToken { .. }))
            .count(),
        1
    );
}

#[test]
fn a_muted_app_goes_to_the_center_without_a_banner_except_when_critical() {
    let (manager, sink, _) = setup(10);
    let source = || app("chat", NotificationCategory::Communication);
    assert!(!manager.is_app_muted("chat"));
    manager.set_app_muted("chat", true).unwrap();
    assert!(manager.is_app_muted("chat"));
    assert_eq!(manager.muted_apps(), vec!["chat".to_string()]);

    let quiet = manager
        .scoped(source())
        .publish(request(NotificationUrgency::Normal))
        .unwrap();
    assert!(sink.presented.lock().unwrap().is_empty());
    assert!(
        manager
            .center_entries()
            .iter()
            .any(|entry| entry.id == quiet),
        "a muted notification must still be in the center"
    );

    // Critical still interrupts, and so does another application.
    manager
        .scoped(source())
        .publish(request(NotificationUrgency::Critical))
        .unwrap();
    manager
        .scoped(app("mail", NotificationCategory::Communication))
        .publish(request(NotificationUrgency::Normal))
        .unwrap();
    assert_eq!(sink.presented.lock().unwrap().len(), 2);

    manager.set_app_muted("chat", false).unwrap();
    manager
        .scoped(source())
        .publish(request(NotificationUrgency::Normal))
        .unwrap();
    assert_eq!(sink.presented.lock().unwrap().len(), 3);
}

#[test]
fn the_system_cannot_be_muted_and_blank_ids_are_refused() {
    let (manager, _, _) = setup(5);
    assert_eq!(
        manager.set_app_muted("org.aureaos.System", true),
        Err(NotificationError::InvalidRequest)
    );
    assert_eq!(
        manager.set_app_muted("  ", true),
        Err(NotificationError::InvalidRequest)
    );
    assert!(manager.muted_apps().is_empty());
}
