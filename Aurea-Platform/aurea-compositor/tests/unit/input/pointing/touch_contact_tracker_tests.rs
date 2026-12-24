// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use crate::input::coordinator::InteractionKey;

fn key(device: u64, sequence: u64) -> InteractionKey {
    InteractionKey {
        device: InputDeviceId(device),
        sequence,
    }
}

#[test]
fn short_stationary_contact_is_a_tap() {
    let mut tracker = TouchContactTracker::new();
    let contact = key(1, 10);

    assert!(tracker.begin(contact, (120.0, 80.0), 100));
    assert_eq!(tracker.finish(contact, 260), Some(TouchContactEnd::Tap));
    assert_eq!(tracker.active_count(), 0);
}

#[test]
fn movement_beyond_touch_slop_permanently_becomes_drag() {
    let mut tracker = TouchContactTracker::new();
    let contact = key(1, 11);

    assert!(tracker.begin(contact, (0.0, 0.0), 100));
    assert_eq!(
        tracker.update(contact, (9.0, 0.0), 120),
        Some(TouchContactUpdate::Moved)
    );
    assert_eq!(
        tracker.update(contact, (0.0, 0.0), 140),
        Some(TouchContactUpdate::Moved)
    );
    assert_eq!(tracker.finish(contact, 180), Some(TouchContactEnd::Moved));
}

#[test]
fn long_stationary_press_is_classified_as_held_contact() {
    let mut tracker = TouchContactTracker::new();
    let contact = key(1, 12);

    assert!(tracker.begin(contact, (4.0, 5.0), 100));
    assert_eq!(tracker.finish(contact, 601), Some(TouchContactEnd::Held));
}

#[test]
fn long_press_is_reported_once_after_threshold_on_motion_sample() {
    let mut tracker = TouchContactTracker::new();
    let contact = key(3, 14);

    assert!(tracker.begin(contact, (10.0, 10.0), 100));
    assert_eq!(
        tracker.update(contact, (10.0, 10.0), 601),
        Some(TouchContactUpdate::LongPress)
    );
    assert_eq!(tracker.update(contact, (10.0, 10.0), 700), None);
    assert_eq!(tracker.finish(contact, 720), Some(TouchContactEnd::Held));
}

#[test]
fn movement_prevents_long_press_recognition() {
    let mut tracker = TouchContactTracker::new();
    let contact = key(3, 15);

    assert!(tracker.begin(contact, (10.0, 10.0), 100));
    assert_eq!(
        tracker.update(contact, (20.0, 10.0), 700),
        Some(TouchContactUpdate::Moved)
    );
}

#[test]
fn stationary_long_press_deadline_is_reported_once_by_polling() {
    let mut tracker = TouchContactTracker::new();
    let contact = key(4, 20);

    assert!(tracker.begin(contact, (12.0, 18.0), 1_000));
    let before_deadline = std::time::Instant::now() + std::time::Duration::from_millis(400);
    let after_deadline = std::time::Instant::now() + std::time::Duration::from_millis(600);
    assert!(tracker.poll_long_presses(before_deadline).is_empty());
    assert_eq!(tracker.poll_long_presses(after_deadline), vec![contact]);
    assert!(
        tracker
            .poll_long_presses(after_deadline + std::time::Duration::from_millis(200))
            .is_empty()
    );
}

#[test]
fn moved_contact_is_not_reported_by_long_press_polling() {
    let mut tracker = TouchContactTracker::new();
    let contact = key(4, 21);

    assert!(tracker.begin(contact, (12.0, 18.0), 1_000));
    assert_eq!(
        tracker.update(contact, (30.0, 18.0), 1_100),
        Some(TouchContactUpdate::Moved)
    );
    assert!(
        tracker
            .poll_long_presses(std::time::Instant::now() + std::time::Duration::from_secs(2))
            .is_empty()
    );
}

#[test]
fn elapsed_time_survives_wayland_clock_wraparound() {
    let mut tracker = TouchContactTracker::new();
    let contact = key(1, 13);

    assert!(tracker.begin(contact, (4.0, 5.0), u32::MAX - 100));
    assert_eq!(tracker.finish(contact, 50), Some(TouchContactEnd::Tap));
}

#[test]
fn device_cancellation_preserves_other_contacts() {
    let mut tracker = TouchContactTracker::new();
    let first = key(1, 1);
    let second = key(2, 1);

    assert!(tracker.begin(first, (0.0, 0.0), 0));
    assert!(tracker.begin(second, (0.0, 0.0), 0));
    assert_eq!(tracker.cancel_device(InputDeviceId(1)), 1);
    assert_eq!(tracker.active_count(), 1);
    assert_eq!(tracker.finish(second, 10), Some(TouchContactEnd::Tap));
}

#[test]
fn overlapping_contacts_on_same_touchscreen_cannot_become_independent_taps() {
    let mut tracker = TouchContactTracker::new();
    let first = key(7, 1);
    let second = key(7, 2);

    assert!(tracker.begin(first, (10.0, 10.0), 100));
    assert!(tracker.begin(second, (30.0, 10.0), 120));

    // Releasing either finger first must not synthesize a desktop click.
    assert_eq!(tracker.finish(first, 180), Some(TouchContactEnd::Moved));
    assert_eq!(tracker.finish(second, 190), Some(TouchContactEnd::Moved));
}

#[test]
fn simultaneous_contacts_on_different_touchscreens_remain_independent_taps() {
    let mut tracker = TouchContactTracker::new();
    let first = key(7, 1);
    let second = key(8, 1);

    assert!(tracker.begin(first, (10.0, 10.0), 100));
    assert!(tracker.begin(second, (30.0, 10.0), 120));

    assert_eq!(tracker.finish(first, 180), Some(TouchContactEnd::Tap));
    assert_eq!(tracker.finish(second, 190), Some(TouchContactEnd::Tap));
}

#[test]
fn second_contact_only_invalidates_contacts_from_its_own_device() {
    let mut tracker = TouchContactTracker::new();
    let first_device_a = key(7, 1);
    let second_device_a = key(7, 2);
    let first_device_b = key(8, 1);

    assert!(tracker.begin(first_device_a, (10.0, 10.0), 100));
    assert!(tracker.begin(first_device_b, (30.0, 10.0), 110));
    assert!(tracker.begin(second_device_a, (50.0, 10.0), 120));

    assert_eq!(
        tracker.finish(first_device_a, 180),
        Some(TouchContactEnd::Moved)
    );
    assert_eq!(
        tracker.finish(second_device_a, 190),
        Some(TouchContactEnd::Moved)
    );
    assert_eq!(
        tracker.finish(first_device_b, 200),
        Some(TouchContactEnd::Tap)
    );
}

#[test]
fn duplicate_contact_start_does_not_replace_or_invalidate_original_contact() {
    let mut tracker = TouchContactTracker::new();
    let contact = key(9, 1);

    assert!(tracker.begin(contact, (12.0, 14.0), 100));
    assert!(!tracker.begin(contact, (200.0, 200.0), 120));

    assert_eq!(tracker.active_count(), 1);
    assert_eq!(tracker.origin(contact), Some((12.0, 14.0)));
    assert_eq!(tracker.finish(contact, 180), Some(TouchContactEnd::Tap));
}

#[test]
fn non_finite_contact_start_is_rejected_without_affecting_active_contacts() {
    let mut tracker = TouchContactTracker::new();
    let valid = key(9, 1);
    let invalid = key(9, 2);

    assert!(tracker.begin(valid, (12.0, 14.0), 100));
    assert!(!tracker.begin(invalid, (f64::NAN, 20.0), 120));
    assert_eq!(tracker.active_count(), 1);
    assert_eq!(tracker.finish(valid, 180), Some(TouchContactEnd::Tap));
    assert_eq!(tracker.finish(invalid, 190), None);
}
