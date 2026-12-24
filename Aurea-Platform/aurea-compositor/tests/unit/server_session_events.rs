// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS test module relocated from production source.

use super::*;
use aurea_drm::DrmDeviceIdentity;
use aurea_session::SessionEvent;

use crate::drm::{
    device::DrmDeviceError,
    device_manager::{DrmDeviceManager, DrmDeviceManagerError, ManagedDrmDevice},
};
use calloop::{EventLoop, channel};
use std::{cell::RefCell, rc::Rc, time::Duration};

#[derive(Debug)]
struct FakeDevice {
    identity: DrmDeviceIdentity,
    pauses: usize,
    activations: usize,
    fail_activation: bool,
}

impl ManagedDrmDevice for FakeDevice {
    type Identity = DrmDeviceIdentity;
    fn identity(&self) -> Result<Self::Identity, DrmDeviceManagerError> {
        Ok(self.identity)
    }

    fn pause(&mut self) {
        self.pauses += 1;
    }

    fn activate(&mut self) -> Result<(), DrmDeviceError> {
        self.activations += 1;
        if self.fail_activation {
            Err(DrmDeviceError::ActivationFailed(format!(
                "activation failed for {}",
                self.identity
            )))
        } else {
            Ok(())
        }
    }
}

fn node(minor: u32) -> DrmDeviceIdentity {
    DrmDeviceIdentity::from_device_number(u64::from(minor)).unwrap()
}

fn fake_device(minor: u32) -> FakeDevice {
    FakeDevice {
        identity: node(minor),
        pauses: 0,
        activations: 0,
        fail_activation: false,
    }
}

fn manager_with_two() -> DrmDeviceManager<FakeDevice, DrmDeviceIdentity> {
    let mut devices = DrmDeviceManager::<FakeDevice, DrmDeviceIdentity>::new();
    devices.register(fake_device(1)).unwrap();
    devices.register(fake_device(2)).unwrap();
    devices
}

#[test]
fn pause_event_updates_session_state() {
    let mut active = true;
    let mut devices = manager_with_two();
    let result = apply_session_event(SessionEvent::Pause, &mut active, &mut devices);

    assert!(result.is_ok());
    assert!(!active);
    assert_eq!(devices.get(node(1)).unwrap().pauses, 1);
    assert_eq!(devices.get(node(2)).unwrap().pauses, 1);
}

#[test]
fn activate_event_updates_session_state() {
    let mut active = false;

    let mut devices = manager_with_two();
    let result = apply_session_event(SessionEvent::Activate, &mut active, &mut devices);

    assert!(result.is_ok());
    assert!(active);
    assert_eq!(devices.get(node(1)).unwrap().activations, 1);
    assert_eq!(devices.get(node(2)).unwrap().activations, 1);
}

#[test]
fn activation_attempts_all_devices_and_reports_partial_failure() {
    let mut active = false;
    let mut devices = manager_with_two();
    devices.get_mut(node(2)).unwrap().fail_activation = true;

    let result = apply_session_event(SessionEvent::Activate, &mut active, &mut devices);

    assert!(matches!(result, Err(DrmDeviceError::ActivationFailed(_))));
    assert!(!active);
    assert_eq!(devices.get(node(1)).unwrap().activations, 1);
    assert_eq!(devices.get(node(2)).unwrap().activations, 1);
}

#[test]
fn repeated_lifecycle_events_are_forwarded_deterministically() {
    let mut active = true;
    let mut devices = manager_with_two();

    for _ in 0..2 {
        apply_session_event(SessionEvent::Pause, &mut active, &mut devices).unwrap();
    }
    for _ in 0..2 {
        apply_session_event(SessionEvent::ActivateSession, &mut active, &mut devices).unwrap();
    }

    assert!(active);
    for (_, device) in devices.iter() {
        assert_eq!(device.pauses, 2);
        assert_eq!(device.activations, 2);
    }
}

#[test]
fn empty_manager_preserves_session_transitions() {
    let mut active = true;
    let mut devices = DrmDeviceManager::<FakeDevice, u32>::new();

    apply_session_event(SessionEvent::PauseSession, &mut active, &mut devices).unwrap();
    assert!(!active);
    apply_session_event(SessionEvent::ActivateSession, &mut active, &mut devices).unwrap();
    assert!(active);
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

#[test]
fn long_pause_resume_sequence_recovers_after_intermittent_device_failures() {
    let mut active = true;
    let mut devices = manager_with_two();

    // Exercise repeated VT switches while one output intermittently fails
    // activation. Every device must still be attempted and the session must
    // remain inactive until a complete activation succeeds.
    for cycle in 0..1_000 {
        apply_session_event(SessionEvent::PauseSession, &mut active, &mut devices).unwrap();
        assert!(!active, "cycle {cycle}: pause must deactivate the session");

        let fail_node_two = cycle % 11 == 0;
        devices.get_mut(node(2)).unwrap().fail_activation = fail_node_two;
        let result = apply_session_event(SessionEvent::ActivateSession, &mut active, &mut devices);

        if fail_node_two {
            assert!(matches!(result, Err(DrmDeviceError::ActivationFailed(_))));
            assert!(
                !active,
                "cycle {cycle}: partial activation must not publish an active session"
            );
        } else {
            assert!(result.is_ok(), "cycle {cycle}: activation should recover");
            assert!(
                active,
                "cycle {cycle}: successful activation must restore session"
            );
        }
    }

    // One final clean cycle proves that a transient failure does not poison
    // the device manager or prevent later session recovery.
    devices.get_mut(node(2)).unwrap().fail_activation = false;
    apply_session_event(SessionEvent::PauseSession, &mut active, &mut devices).unwrap();
    apply_session_event(SessionEvent::ActivateSession, &mut active, &mut devices).unwrap();
    assert!(active);

    for (_, device) in devices.iter() {
        assert_eq!(device.pauses, 1_001);
        assert_eq!(device.activations, 1_001);
    }
}
