use aurea_desktop_api::notifications::NotificationId;
use aurea_notification_client::{CloseReason, NotificationEvent};

use super::{Activation, MAX_TRACKED, NotificationLinks};

fn id(number: u32) -> NotificationId {
    NotificationId::new(number.to_string()).unwrap()
}

fn action(number: u32, action_id: &str) -> NotificationEvent {
    NotificationEvent::ActionInvoked {
        id: id(number),
        action_id: action_id.into(),
    }
}

fn token(number: u32, value: &str) -> NotificationEvent {
    NotificationEvent::ActivationToken {
        id: id(number),
        token: value.into(),
    }
}

#[test]
fn a_click_brings_its_tab_forward_with_the_token_that_came_first() {
    let mut links = NotificationLinks::<u8>::default();
    links.remember(id(1), 7);
    assert_eq!(links.handle(token(1, "tok")), None);
    assert_eq!(
        links.handle(action(1, "default")),
        Some(Activation {
            tab: 7,
            token: Some("tok".into())
        })
    );
    // It is a single click: the link and the token are gone.
    assert!(links.is_empty());
    assert_eq!(links.handle(action(1, "default")), None);
}

#[test]
fn without_a_token_only_the_tab_is_named() {
    let mut links = NotificationLinks::<u8>::default();
    links.remember(id(2), 3);
    assert_eq!(
        links.handle(action(2, "default")),
        Some(Activation {
            tab: 3,
            token: None
        })
    );
}

#[test]
fn other_actions_and_foreign_notifications_do_nothing() {
    let mut links = NotificationLinks::<u8>::default();
    links.remember(id(1), 1);
    assert_eq!(links.handle(action(1, "something-else")), None);
    assert_eq!(links.handle(action(9, "default")), None);
    // A token for a notification that is not ours is not kept.
    assert_eq!(links.handle(token(9, "x")), None);
    links.remember(id(9), 4);
    assert_eq!(
        links.handle(action(9, "default")),
        Some(Activation {
            tab: 4,
            token: None
        })
    );
}

#[test]
fn closing_a_notification_or_a_tab_forgets_it() {
    let mut links = NotificationLinks::<u8>::default();
    links.remember(id(1), 1);
    links.remember(id(2), 2);
    links.remember(id(3), 2);
    assert_eq!(
        links.handle(NotificationEvent::Closed {
            id: id(1),
            reason: CloseReason::Expired
        }),
        None
    );
    assert_eq!(links.len(), 2);
    links.forget_tab(2);
    assert!(links.is_empty());
}

#[test]
fn only_the_most_recent_notifications_are_remembered() {
    let mut links = NotificationLinks::<u32>::default();
    for number in 0..(MAX_TRACKED as u32 + 5) {
        links.remember(id(number), number);
    }
    assert_eq!(links.len(), MAX_TRACKED);
    assert_eq!(links.handle(action(0, "default")), None);
    assert!(links.handle(action(68, "default")).is_some());
}
