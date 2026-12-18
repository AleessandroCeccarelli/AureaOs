use std::time::Instant;

use aurea_desktop_api::notifications::{
    NotificationCategory, NotificationDeliveryDecision, NotificationId, NotificationRequest,
    NotificationUrgency,
};

use super::History;
use crate::record::{NotificationRecord, NotificationState};
use crate::source::NotificationSource;

fn record(id: &str) -> NotificationRecord {
    NotificationRecord {
        id: NotificationId::new(id).unwrap(),
        source: NotificationSource::application("app", NotificationCategory::General).unwrap(),
        request: NotificationRequest::new("t", None, NotificationUrgency::Normal, vec![]).unwrap(),
        delivery: NotificationDeliveryDecision::Present,
        created: Instant::now(),
        expires_at: None,
        state: NotificationState::Active,
    }
}

#[test]
fn oldest_record_is_dropped_when_full() {
    let mut history = History::new(2);
    history.push(record("a"));
    history.push(record("b"));
    history.push(record("c"));
    let ids: Vec<_> = history.iter().map(|r| r.id.as_str().to_owned()).collect();
    assert_eq!(ids, ["b", "c"]);
    assert!(
        history
            .get_mut(&NotificationId::new("a").unwrap())
            .is_none()
    );
    history.clear();
    assert!(history.is_empty());
}
