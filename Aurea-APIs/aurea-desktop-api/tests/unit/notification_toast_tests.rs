// SPDX-License-Identifier: GPL-3.0-or-later
use super::notification_toast_layout::{
    CARD_GAP, CARD_HEIGHT, CARD_HEIGHT_WITH_ACTIONS, CARD_WIDTH, EDGE_MARGIN, MAX_VISIBLE_CARDS,
    StackLayout, ToastHit, hit_test, stack_layout,
};
use super::*;
use crate::notifications::{NotificationAction, NotificationId, NotificationUrgency};

fn entry(id: &str, title: &str, actions: usize) -> ToastEntry {
    ToastEntry {
        id: NotificationId::new(id).unwrap(),
        app_name: Some("Aurea Terminal".into()),
        title: title.into(),
        body: Some("body".into()),
        urgency: NotificationUrgency::Normal,
        actions: (0..actions)
            .map(|index| {
                NotificationAction::new(format!("a{index}"), format!("Action {index}")).unwrap()
            })
            .collect(),
    }
}

#[test]
fn text_is_flattened_and_bounded_when_published() {
    let controller = NotificationToastController::default();
    let long = "x".repeat(TOAST_TITLE_CHARS + 50);
    let mut first = entry("1", &format!("line one\nline  two\u{7}{long}"), 0);
    first.body = Some("   \n ".into());
    controller.publish([first]);
    let snapshot = controller.snapshot();
    let shown = &snapshot.entries[0];
    assert!(shown.title.starts_with("line one line two "));
    assert!(shown.title.chars().count() <= TOAST_TITLE_CHARS);
    assert!(!shown.title.contains('\n'));
    assert_eq!(shown.body, None);
}

#[test]
fn only_a_bounded_number_of_toasts_is_kept() {
    let controller = NotificationToastController::default();
    controller.publish((0..30).map(|index| entry(&index.to_string(), "t", 0)));
    assert_eq!(controller.snapshot().entries.len(), TOAST_MAX_ENTRIES);
}

#[test]
fn revision_moves_only_when_something_changed() {
    let controller = NotificationToastController::default();
    let start = controller.revision();
    controller.publish([entry("1", "a", 0)]);
    let after_publish = controller.revision();
    assert_ne!(start, after_publish);
    controller.publish([entry("1", "a", 0)]);
    assert_eq!(controller.revision(), after_publish);
    assert!(controller.set_hover(Some(ToastHover::Close(0))));
    assert!(!controller.set_hover(Some(ToastHover::Close(0))));
    assert_ne!(controller.revision(), after_publish);
}

#[test]
fn hover_on_a_control_that_does_not_exist_is_dropped() {
    let controller = NotificationToastController::default();
    controller.publish([entry("1", "a", 1)]);
    assert!(!controller.set_hover(Some(ToastHover::Close(3))));
    assert!(!controller.set_hover(Some(ToastHover::Action(0, 5))));
    assert!(
        !controller.set_hover(Some(ToastHover::ClearAll)),
        "one toast has no clear-all"
    );
    assert!(controller.set_hover(Some(ToastHover::Action(0, 0))));
    controller.publish([]);
    assert_eq!(controller.snapshot().hover, None);
}

#[test]
fn requests_are_drained_in_order_and_bounded() {
    let controller = NotificationToastController::default();
    let id = NotificationId::new("1").unwrap();
    controller.request(ToastRequest::Dismiss(id.clone()));
    controller.request(ToastRequest::DismissAll);
    assert_eq!(
        controller.take_requests(),
        vec![ToastRequest::Dismiss(id), ToastRequest::DismissAll]
    );
    assert!(controller.take_requests().is_empty());
    for _ in 0..100 {
        controller.request(ToastRequest::DismissAll);
    }
    assert!(controller.take_requests().len() <= 32);
}

const OUTPUT: (f32, f32) = (1920.0, 1080.0);

#[test]
fn cards_stack_down_the_right_edge_newest_first() {
    let layout = stack_layout(OUTPUT, &[0, 1, 0]);
    assert_eq!(layout.cards.len(), 3);
    let first = layout.cards[0].card;
    assert_eq!(first.x, OUTPUT.0 - EDGE_MARGIN - CARD_WIDTH);
    assert_eq!(first.height, CARD_HEIGHT);
    let second = layout.cards[1].card;
    assert_eq!(second.y, first.y + first.height + CARD_GAP);
    assert_eq!(second.height, CARD_HEIGHT_WITH_ACTIONS);
    assert!(layout.cards[2].card.y > second.y);
}

#[test]
fn clear_all_sits_below_the_stack_only_with_two_or_more_cards() {
    assert!(stack_layout(OUTPUT, &[0]).clear_all.is_none());
    let layout = stack_layout(OUTPUT, &[0, 0]);
    let clear = layout.clear_all.expect("clear all");
    let last = layout.cards.last().unwrap().card;
    assert!(clear.y >= last.y + last.height);
    assert_eq!(clear.x + clear.width, last.x + last.width);
}

#[test]
fn the_stack_never_leaves_the_output_or_exceeds_the_visible_limit() {
    let many = vec![0; 20];
    assert_eq!(stack_layout(OUTPUT, &many).cards.len(), MAX_VISIBLE_CARDS);
    let short = stack_layout((1280.0, 300.0), &many);
    for card in &short.cards {
        assert!(card.card.y + card.card.height <= 300.0);
    }
    if let Some(clear) = short.clear_all {
        assert!(clear.y + clear.height <= 300.0);
    }
    assert_eq!(stack_layout((200.0, 800.0), &[0]), StackLayout::default());
    assert_eq!(
        stack_layout((f32::NAN, 800.0), &[0]),
        StackLayout::default()
    );
}

#[test]
fn hit_testing_finds_close_actions_clear_all_and_the_card_body() {
    let layout = stack_layout(OUTPUT, &[0, 2]);
    let close = layout.cards[0].close;
    assert_eq!(
        hit_test(&layout, (close.x + 2.0, close.y + 2.0)),
        Some(ToastHit::Close(0))
    );
    let action = layout.cards[1].actions[1];
    assert_eq!(
        hit_test(&layout, (action.x + 2.0, action.y + 2.0)),
        Some(ToastHit::Action(1, 1))
    );
    let clear = layout.clear_all.unwrap();
    assert_eq!(
        hit_test(&layout, (clear.x + 2.0, clear.y + 2.0)),
        Some(ToastHit::ClearAll)
    );
    let body = layout.cards[0].card;
    assert_eq!(
        hit_test(&layout, (body.x + 20.0, body.y + 40.0)),
        Some(ToastHit::Card(0))
    );
    assert_eq!(hit_test(&layout, (10.0, 10.0)), None);
}

#[test]
fn at_most_two_actions_are_drawn_per_card() {
    let layout = stack_layout(OUTPUT, &[4]);
    assert_eq!(layout.cards[0].actions.len(), 2);
}

#[test]
fn a_new_toast_starts_arriving_while_known_ones_stay_settled() {
    let toasts = NotificationToastController::default();
    toasts.publish([entry("a", "first", 0)]);
    assert!(toasts.is_animating());
    assert!(toasts.snapshot().appear[0] < 1.0);

    std::thread::sleep(super::notification_toast_motion::TOAST_APPEAR_FOR);
    assert!(!toasts.is_animating());
    assert_eq!(toasts.snapshot().appear, [1.0]);

    // A newer toast arrives on top; the earlier one is not replayed.
    toasts.publish([entry("b", "second", 0), entry("a", "first", 0)]);
    let appear = toasts.snapshot().appear;
    assert!(appear[0] < 1.0);
    assert_eq!(appear[1], 1.0);
}

#[test]
fn a_dismissed_and_returning_id_arrives_again() {
    let toasts = NotificationToastController::default();
    toasts.publish([entry("a", "first", 0)]);
    std::thread::sleep(super::notification_toast_motion::TOAST_APPEAR_FOR);
    toasts.publish([]);
    toasts.publish([entry("a", "first", 0)]);
    assert!(toasts.snapshot().appear[0] < 1.0);
}
