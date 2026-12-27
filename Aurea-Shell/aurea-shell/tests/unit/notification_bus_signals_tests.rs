use std::sync::Mutex;

use aurea_desktop_api::notifications::{NotificationId, NotificationLifecycleEvent};

use super::{BusSignal, signal_for};
use crate::notification_bus::id_map::IdMap;

#[test]
fn an_activation_token_becomes_a_token_signal_for_the_numeric_id() {
    let mut map = IdMap::default();
    let id = NotificationId::new("n-1").unwrap();
    let numeric = map.assign(id.clone(), ":1.7");
    let ids = Mutex::new(map);
    let event = NotificationLifecycleEvent::ActivationToken {
        id,
        token: "tok".into(),
    };
    assert!(matches!(
        signal_for(&event, &ids),
        Some(BusSignal::Token { id, token }) if id == numeric && token == "tok"
    ));
}

#[test]
fn a_token_for_an_unknown_notification_sends_nothing() {
    let ids = Mutex::new(IdMap::default());
    let event = NotificationLifecycleEvent::ActivationToken {
        id: NotificationId::new("ghost").unwrap(),
        token: "tok".into(),
    };
    assert!(signal_for(&event, &ids).is_none());
}
