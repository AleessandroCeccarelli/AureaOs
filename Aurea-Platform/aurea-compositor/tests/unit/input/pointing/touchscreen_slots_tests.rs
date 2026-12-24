// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/input/pointing/touchscreen_slots.rs.
use super::*;

fn slot(id: u32) -> u32 {
    id
}

#[test]
fn identical_physical_slots_from_different_devices_are_distinct() {
    let mut slots = TouchscreenSlotMap::new();

    let first = slots.acquire(InputDeviceId(1), slot(0)).unwrap();
    let second = slots.acquire(InputDeviceId(2), slot(0)).unwrap();

    assert_ne!(first as i32, second as i32);
    assert_eq!(slots.active_count(), 2);
}

#[test]
fn duplicate_acquisition_is_rejected_without_changing_the_active_slot() {
    let mut slots = TouchscreenSlotMap::new();
    let device = InputDeviceId(1);
    let physical = slot(4);

    let first = slots.acquire(device, physical).unwrap();

    assert_eq!(slots.acquire(device, physical), None);
    assert_eq!(slots.get(device, physical), Some(first));
    assert_eq!(slots.active_count(), 1);
}

#[test]
fn released_seat_slots_are_reused() {
    let mut slots = TouchscreenSlotMap::new();
    let device = InputDeviceId(1);

    let first = slots.acquire(device, slot(0)).unwrap();
    let first_sequence = slots.sequence(device, slot(0)).unwrap();
    assert_eq!(slots.release(device, slot(0)), Some(first));

    let second = slots.acquire(device, slot(1)).unwrap();
    let second_sequence = slots.sequence(device, slot(1)).unwrap();
    assert_eq!(first, second, "Wayland slot should be recycled");
    assert_ne!(
        first_sequence, second_sequence,
        "A new physical contact must receive a fresh AureaOS identity"
    );
    assert_eq!(slots.active_count(), 1);
}

#[test]
fn release_allows_a_new_touch_to_receive_a_fresh_slot_when_not_recycled() {
    let mut slots = TouchscreenSlotMap::new();
    let device = InputDeviceId(1);

    let first = slots.acquire(device, slot(0)).unwrap();
    let second = slots.acquire(device, slot(1)).unwrap();
    assert_eq!(slots.release(device, slot(0)), Some(first));

    let third = slots.acquire(device, slot(2)).unwrap();
    assert_eq!(third, first);
    assert_ne!(third, second);
}

#[test]
fn removing_a_device_releases_only_its_touch_points() {
    let mut slots = TouchscreenSlotMap::new();
    slots.acquire(InputDeviceId(1), slot(0)).unwrap();
    slots.acquire(InputDeviceId(1), slot(1)).unwrap();
    let other = slots.acquire(InputDeviceId(2), slot(0)).unwrap();

    assert_eq!(slots.remove_device(InputDeviceId(1)).len(), 2);
    assert_eq!(slots.active_count(), 1);
    assert_eq!(slots.get(InputDeviceId(2), slot(0)), Some(other));

    let recycled = slots.acquire(InputDeviceId(2), slot(1)).unwrap();
    assert_ne!(recycled, other);
    assert_eq!(slots.active_count(), 2);
}

#[test]
fn seat_wide_cancel_clears_contacts_and_recycles_their_slots() {
    let mut slots = TouchscreenSlotMap::new();
    let first = slots.acquire(InputDeviceId(1), slot(0)).unwrap();
    let second = slots.acquire(InputDeviceId(2), slot(0)).unwrap();

    assert_eq!(slots.clear_all(), 2);
    assert_eq!(slots.active_count(), 0);
    assert_eq!(slots.get(InputDeviceId(1), slot(0)), None);
    assert_eq!(slots.get(InputDeviceId(2), slot(0)), None);

    let recycled_first = slots.acquire(InputDeviceId(3), slot(0)).unwrap();
    let recycled_second = slots.acquire(InputDeviceId(4), slot(0)).unwrap();
    assert_ne!(recycled_first, recycled_second);
    assert!(
        [first, second].contains(&recycled_first) && [first, second].contains(&recycled_second)
    );
}

#[test]
fn contact_sequence_identity_is_stable_until_release() {
    let mut slots = TouchscreenSlotMap::new();
    let device = InputDeviceId(7);
    let physical = slot(3);

    slots.acquire(device, physical).unwrap();
    let first = slots.sequence(device, physical).unwrap();
    assert_eq!(slots.sequence(device, physical), Some(first));
    assert_eq!(slots.sequence(InputDeviceId(8), physical), None);

    slots.release(device, physical).unwrap();
    assert_eq!(slots.sequence(device, physical), None);

    slots.acquire(device, physical).unwrap();
    assert!(slots.sequence(device, physical).is_some());
}
