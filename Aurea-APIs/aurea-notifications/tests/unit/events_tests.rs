use aurea_desktop_api::notifications::NotificationLifecycleEvent;

use super::EventBus;

#[test]
fn every_subscriber_gets_the_event_and_closed_ones_are_dropped() {
    let bus = EventBus::default();
    let first = bus.subscribe();
    let second = bus.subscribe();
    drop(second);
    bus.emit(&NotificationLifecycleEvent::HistoryCleared);
    assert_eq!(
        first.try_recv(),
        Ok(NotificationLifecycleEvent::HistoryCleared)
    );
    bus.emit(&NotificationLifecycleEvent::HistoryCleared);
    assert!(first.try_recv().is_ok());
}
