// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

use std::io::{Read, Write};

use aurea_wayland::{SeatCapabilities, SelectionEvent};
use wayland_client::protocol::{
    wl_data_device::WlDataDevice, wl_data_device_manager::WlDataDeviceManager, wl_seat::WlSeat,
};

use crate::{client::Seen, harness::Harness};

const KEYMAP: &str = "xkb_keymap { };";

/// A client with keyboard focus and a data device.
struct Session {
    harness: Harness,
    manager: WlDataDeviceManager,
    _device: WlDataDevice,
}

fn session() -> Session {
    let mut harness = Harness::new();
    harness.state.set_keyboard_keymap(KEYMAP).unwrap();
    harness
        .state
        .set_seat_capabilities(SeatCapabilities {
            pointer: true,
            keyboard: true,
        })
        .unwrap();
    let seat: WlSeat = harness.bind(5);
    let _keyboard = seat.get_keyboard(&harness.qh, ());
    let _pointer = seat.get_pointer(&harness.qh, ());
    let manager: WlDataDeviceManager = harness.bind(3);
    let device = manager.get_data_device(&seat, &harness.qh, ());
    let (_surface, id) = harness.surface();
    harness.state.set_keyboard_focus(Some(&id)).unwrap();
    harness.pump();
    Session {
        harness,
        manager,
        _device: device,
    }
}

/// The client presses a key (so it has a serial) and offers `mimes`.
fn select(session: &mut Session, mimes: &[&str], serial: Option<u32>) -> u32 {
    let harness = &mut session.harness;
    harness.state.keyboard_key(1, 30, true);
    harness.pump();
    let serial = serial.unwrap_or_else(|| harness.client.last_key_serial().unwrap());
    let source = session.manager.create_data_source(&harness.qh, ());
    for mime in mimes {
        source.offer((*mime).to_owned());
    }
    session._device.set_selection(Some(&source), serial);
    harness.pump();
    serial
}

#[test]
fn a_selection_backed_by_a_key_press_is_offered_to_the_focused_client() {
    let mut session = session();
    select(
        &mut session,
        &["text/plain;charset=utf-8", "text/html"],
        None,
    );
    assert!(session.harness.client.seen.contains(&Seen::SelectionOffer {
        mimes: vec!["text/plain;charset=utf-8".into(), "text/html".into()],
    }));
    let info = session.harness.state.selection_info().unwrap();
    assert_eq!(info.mimes, vec!["text/plain;charset=utf-8", "text/html"]);
}

#[test]
fn the_clipboard_service_is_told_about_changes() {
    let mut session = session();
    select(&mut session, &["text/plain"], None);
    let events = session.harness.state.take_selection_events();
    assert!(
        matches!(events.as_slice(), [SelectionEvent::Changed { mimes, .. }] if mimes == &["text/plain"])
    );
    assert!(session.harness.state.take_selection_events().is_empty());
}

#[test]
fn a_serial_that_is_not_an_input_serial_is_refused() {
    let mut session = session();
    select(&mut session, &["text/plain"], Some(0xdead_beef));
    assert!(session.harness.client.seen.contains(&Seen::SourceCancelled));
    assert!(session.harness.state.selection_info().is_none());
}

#[test]
fn the_compositor_can_read_what_the_owner_writes() {
    let mut session = session();
    select(&mut session, &["text/plain"], None);
    let mut reader = session.harness.state.read_selection("text/plain").unwrap();
    session.harness.pump();
    let (mime, fd) = session
        .harness
        .client
        .send_fds
        .pop()
        .expect("the owner was asked to send");
    assert_eq!(mime, "text/plain");
    let mut writer = std::fs::File::from(fd);
    writer.write_all(b"hello clipboard").unwrap();
    drop(writer);
    let mut text = String::new();
    reader.read_to_string(&mut text).unwrap();
    assert_eq!(text, "hello clipboard");
}

#[test]
fn only_offered_mime_types_can_be_read() {
    let mut session = session();
    select(&mut session, &["text/plain"], None);
    assert!(session.harness.state.read_selection("image/png").is_err());
}

#[test]
fn a_new_selection_cancels_the_previous_source() {
    let mut session = session();
    select(&mut session, &["text/plain"], None);
    session.harness.client.seen.clear();
    select(&mut session, &["text/html"], None);
    assert!(session.harness.client.seen.contains(&Seen::SourceCancelled));
    assert_eq!(
        session.harness.state.selection_info().unwrap().mimes,
        vec!["text/html"]
    );
}

#[test]
fn destroying_the_owning_source_clears_the_selection() {
    let mut session = session();
    let harness = &mut session.harness;
    harness.state.keyboard_key(1, 30, true);
    harness.pump();
    let serial = harness.client.last_key_serial().unwrap();
    let source = session.manager.create_data_source(&harness.qh, ());
    source.offer("text/plain".to_owned());
    session._device.set_selection(Some(&source), serial);
    harness.pump();
    assert!(harness.state.selection_info().is_some());

    source.destroy();
    harness.pump();
    assert!(harness.state.selection_info().is_none());
    assert!(harness.client.seen.contains(&Seen::SelectionCleared));
    let events = harness.state.take_selection_events();
    assert!(matches!(
        events.last(),
        Some(SelectionEvent::Cleared { .. })
    ));
}

#[test]
fn a_client_gaining_focus_is_offered_the_existing_selection() {
    let mut session = session();
    select(&mut session, &["text/plain"], None);
    session.harness.state.set_keyboard_focus(None).unwrap();
    session.harness.pump();
    session.harness.client.seen.clear();
    // Focus the same client's surface again: it gets the selection again.
    let (_surface, id) = session.harness.surface();
    session.harness.state.set_keyboard_focus(Some(&id)).unwrap();
    session.harness.pump();
    assert!(
        session
            .harness
            .client
            .seen
            .iter()
            .any(|s| matches!(s, Seen::SelectionOffer { .. }))
    );
}

#[test]
fn a_button_press_is_proof_of_input_too() {
    let mut session = session();
    let harness = &mut session.harness;
    let (_surface, id) = harness.surface();
    harness
        .state
        .set_pointer_focus(Some((&id, 1.0, 1.0)))
        .unwrap();
    harness.state.pointer_button(1, 0x110, true);
    harness.pump();
    let serial = harness.client.last_button_serial().unwrap();
    let source = session.manager.create_data_source(&harness.qh, ());
    source.offer("text/plain".to_owned());
    session._device.set_selection(Some(&source), serial);
    harness.pump();
    assert!(harness.state.selection_info().is_some());
}
