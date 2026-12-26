// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use aurea_desktop_api::input::InputDeviceId;

fn contact(device: u64, sequence: u64) -> TouchContactId {
    TouchContactId {
        device: InputDeviceId(device),
        sequence,
    }
}

#[test]
fn short_stationary_contact_is_a_tap() {
    let mut manager = TouchContactManager::new();
    let id = contact(1, 10);
    assert!(manager.begin(id, (120.0, 80.0), 100));
    assert_eq!(manager.finish(id, 260), Some(TouchContactEnd::Tap));
    assert_eq!(manager.active_count(), 0);
}

#[test]
fn movement_beyond_slop_permanently_invalidates_tap() {
    let mut manager = TouchContactManager::new();
    let id = contact(1, 11);
    assert!(manager.begin(id, (0.0, 0.0), 100));
    assert_eq!(
        manager.update(id, (9.0, 0.0), 120),
        Some(TouchContactUpdate::Moved)
    );
    assert_eq!(
        manager.update(id, (0.0, 0.0), 140),
        Some(TouchContactUpdate::Moved)
    );
    assert_eq!(manager.finish(id, 180), Some(TouchContactEnd::Moved));
}

#[test]
fn long_stationary_contact_is_held() {
    let mut manager = TouchContactManager::new();
    let id = contact(1, 12);
    assert!(manager.begin(id, (4.0, 5.0), 100));
    assert_eq!(manager.finish(id, 601), Some(TouchContactEnd::Held));
}

#[test]
fn motion_reports_long_press_once() {
    let mut manager = TouchContactManager::new();
    let id = contact(3, 14);
    assert!(manager.begin(id, (10.0, 10.0), 100));
    assert_eq!(
        manager.update(id, (10.0, 10.0), 601),
        Some(TouchContactUpdate::LongPress)
    );
    assert_eq!(manager.update(id, (10.0, 10.0), 700), None);
}

#[test]
fn movement_prevents_long_press() {
    let mut manager = TouchContactManager::new();
    let id = contact(3, 15);
    assert!(manager.begin(id, (10.0, 10.0), 100));
    assert_eq!(
        manager.update(id, (20.0, 10.0), 700),
        Some(TouchContactUpdate::Moved)
    );
}

#[test]
fn stationary_long_press_is_reported_once_by_polling() {
    let mut manager = TouchContactManager::new();
    let id = contact(4, 20);
    assert!(manager.begin(id, (12.0, 18.0), 1_000));
    let before = Instant::now() + Duration::from_millis(400);
    let after = Instant::now() + Duration::from_millis(600);
    assert!(manager.poll_long_presses(before).is_empty());
    assert_eq!(manager.poll_long_presses(after), vec![id]);
    assert!(
        manager
            .poll_long_presses(after + Duration::from_millis(200))
            .is_empty()
    );
}

#[test]
fn moved_contact_is_not_reported_by_long_press_polling() {
    let mut manager = TouchContactManager::new();
    let id = contact(4, 21);
    assert!(manager.begin(id, (12.0, 18.0), 1_000));
    assert_eq!(
        manager.update(id, (30.0, 18.0), 1_100),
        Some(TouchContactUpdate::Moved)
    );
    assert!(
        manager
            .poll_long_presses(Instant::now() + Duration::from_secs(2))
            .is_empty()
    );
}

#[test]
fn elapsed_time_survives_event_clock_wraparound() {
    let mut manager = TouchContactManager::new();
    let id = contact(1, 13);
    assert!(manager.begin(id, (4.0, 5.0), u32::MAX - 100));
    assert_eq!(manager.finish(id, 50), Some(TouchContactEnd::Tap));
}

#[test]
fn device_cancellation_preserves_other_devices() {
    let mut manager = TouchContactManager::new();
    let first = contact(1, 1);
    let second = contact(2, 1);
    assert!(manager.begin(first, (0.0, 0.0), 0));
    assert!(manager.begin(second, (0.0, 0.0), 0));
    assert_eq!(manager.cancel_device(InputDeviceId(1)), 1);
    assert_eq!(manager.active_count(), 1);
    assert_eq!(manager.finish(second, 10), Some(TouchContactEnd::Tap));
}

#[test]
fn overlapping_contacts_on_one_device_cannot_become_independent_taps() {
    let mut manager = TouchContactManager::new();
    let first = contact(7, 1);
    let second = contact(7, 2);
    assert!(manager.begin(first, (10.0, 10.0), 100));
    assert!(manager.begin(second, (30.0, 10.0), 120));
    assert_eq!(manager.finish(first, 180), Some(TouchContactEnd::Moved));
    assert_eq!(manager.finish(second, 190), Some(TouchContactEnd::Moved));
}

#[test]
fn contacts_on_different_devices_remain_independent() {
    let mut manager = TouchContactManager::new();
    let first = contact(7, 1);
    let second = contact(8, 1);
    assert!(manager.begin(first, (10.0, 10.0), 100));
    assert!(manager.begin(second, (30.0, 10.0), 120));
    assert_eq!(manager.finish(first, 180), Some(TouchContactEnd::Tap));
    assert_eq!(manager.finish(second, 190), Some(TouchContactEnd::Tap));
}

#[test]
fn duplicate_start_does_not_replace_original_contact() {
    let mut manager = TouchContactManager::new();
    let id = contact(9, 1);
    assert!(manager.begin(id, (12.0, 14.0), 100));
    assert!(!manager.begin(id, (200.0, 200.0), 120));
    assert_eq!(manager.active_count(), 1);
    assert_eq!(manager.origin(id), Some((12.0, 14.0)));
    assert_eq!(manager.finish(id, 180), Some(TouchContactEnd::Tap));
}

#[test]
fn non_finite_start_is_rejected_without_affecting_other_contacts() {
    let mut manager = TouchContactManager::new();
    let valid = contact(9, 1);
    let invalid = contact(9, 2);
    assert!(manager.begin(valid, (12.0, 14.0), 100));
    assert!(!manager.begin(invalid, (f64::NAN, 20.0), 120));
    assert_eq!(manager.active_count(), 1);
    assert_eq!(manager.finish(valid, 180), Some(TouchContactEnd::Tap));
    assert_eq!(manager.finish(invalid, 190), None);
}
