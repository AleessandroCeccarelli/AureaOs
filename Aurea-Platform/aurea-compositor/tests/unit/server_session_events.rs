// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS test module relocated from production source.

use super::*;
use aurea_drm::DrmDeviceIdentity;
use aurea_session::SessionEvent;

use calloop::{EventLoop, channel};
use std::{cell::RefCell, rc::Rc, time::Duration};

#[test]
fn pause_event_updates_aurea_session_state() {
    let mut active = true;
    apply_session_event(SessionEvent::Pause, &mut active);
    assert!(!active);
}

#[test]
fn activate_event_updates_aurea_session_state() {
    let mut active = false;
    apply_session_event(SessionEvent::Activate, &mut active);
    assert!(active);
}

#[test]
fn repeated_session_events_are_idempotent() {
    let mut active = true;
    for _ in 0..1_000 {
        apply_session_event(SessionEvent::Pause, &mut active);
        assert!(!active);
        apply_session_event(SessionEvent::Activate, &mut active);
        assert!(active);
    }
}

#[test]
fn pause_with_pending_flip_drops_old_notifier_before_same_crtc_resume() {
    let mut event_loop = EventLoop::<Vec<(u32, u32)>>::try_new().unwrap();
    let handle = event_loop.handle();
    let received = Rc::new(RefCell::new(Vec::new()));

    let (old_sender, old_source) = channel::channel::<u32>();
    let old_received = received.clone();
    let old_token = handle
        .insert_source(old_source, move |event, _, state| {
            if let channel::Event::Msg(value) = event {
                old_received.borrow_mut().push((0, value));
                state.push((0, value));
            }
        })
        .unwrap();
    let mut notifiers = HashMap::from([(7_u32, old_token)]);

    // This models the old page flip already queued on its DRM file context.
    old_sender.send(10).unwrap();
    remove_notifier_sources(&mut notifiers, &handle);
    assert!(old_sender.send(11).is_err());

    // The resumed device has the same logical device/CRTC identity but a new
    // libseat FD and notifier source.
    let (new_sender, new_source) = channel::channel::<u32>();
    let new_received = received.clone();
    handle
        .insert_source(new_source, move |event, _, state| {
            if let channel::Event::Msg(value) = event {
                new_received.borrow_mut().push((1, value));
                state.push((1, value));
            }
        })
        .unwrap();
    new_sender.send(20).unwrap();
    event_loop
        .dispatch(Duration::ZERO, &mut Vec::new())
        .unwrap();

    assert_eq!(*received.borrow(), [(1, 20)]);
    assert!(notifiers.is_empty());
}

#[test]
fn missing_old_flip_does_not_consume_first_new_session_vblank() {
    let mut event_loop = EventLoop::<Vec<(u32, u32)>>::try_new().unwrap();
    let handle = event_loop.handle();
    let received = Rc::new(RefCell::new(Vec::new()));

    let (_old_sender, old_source) = channel::channel::<u32>();
    let old_token = handle.insert_source(old_source, |_, _, _| {}).unwrap();
    let mut notifiers = HashMap::from([(7_u32, old_token)]);
    remove_notifier_sources(&mut notifiers, &handle);

    let (new_sender, new_source) = channel::channel::<u32>();
    let new_received = received.clone();
    handle
        .insert_source(new_source, move |event, _, _| {
            if let channel::Event::Msg(value) = event {
                new_received.borrow_mut().push(value);
            }
        })
        .unwrap();
    new_sender.send(1).unwrap();
    event_loop
        .dispatch(Duration::ZERO, &mut Vec::new())
        .unwrap();

    assert_eq!(*received.borrow(), [1]);
}

#[test]
fn physical_device_removal_unregisters_multiple_old_events() {
    let mut event_loop = EventLoop::<Vec<u32>>::try_new().unwrap();
    let handle = event_loop.handle();
    let (old_sender, old_source) = channel::channel::<u32>();
    let old_token = handle.insert_source(old_source, |_, _, _| {}).unwrap();
    let mut notifiers = HashMap::from([(7_u32, old_token)]);
    old_sender.send(1).unwrap();
    old_sender.send(2).unwrap();

    // Removing the old source is also the physical-removal path: its queued
    // events cannot be delivered through a subsequently registered source.
    remove_notifier_sources(&mut notifiers, &handle);
    let (new_sender, new_source) = channel::channel::<u32>();
    handle
        .insert_source(new_source, |event, _, state| {
            if let channel::Event::Msg(value) = event {
                state.push(value);
            }
        })
        .unwrap();
    new_sender.send(3).unwrap();
    let mut received = Vec::new();
    event_loop.dispatch(Duration::ZERO, &mut received).unwrap();

    assert_eq!(received, [3]);
}

