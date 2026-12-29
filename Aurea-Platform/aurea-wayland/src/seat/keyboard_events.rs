// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Events sent to a client's `wl_keyboard` objects.

use wayland_server::{
    Resource,
    protocol::{
        wl_keyboard::{KeyState, KeymapFormat, WlKeyboard},
        wl_surface::WlSurface,
    },
};

use super::{
    focus::{KeyRepeat, KeyboardModifiers},
    keymap::KeymapFile,
};

/// The first events of a keyboard object: the keymap, then the repeat rate
/// (version 4 and later).
pub fn send_setup(keyboard: &WlKeyboard, keymap: &KeymapFile, repeat: KeyRepeat) {
    use std::os::fd::AsFd;
    keyboard.keymap(KeymapFormat::XkbV1, keymap.file().as_fd(), keymap.size());
    send_repeat(keyboard, repeat);
}

pub fn send_repeat(keyboard: &WlKeyboard, repeat: KeyRepeat) {
    if keyboard.version() >= 4 {
        keyboard.repeat_info(repeat.rate, repeat.delay);
    }
}

pub fn send_enter(
    keyboard: &WlKeyboard,
    serial: u32,
    surface: &WlSurface,
    modifiers: KeyboardModifiers,
    modifiers_serial: u32,
) {
    keyboard.enter(serial, surface, Vec::new());
    send_modifiers(keyboard, modifiers_serial, modifiers);
}

pub fn send_leave(keyboard: &WlKeyboard, serial: u32, surface: &WlSurface) {
    keyboard.leave(serial, surface);
}

pub fn send_key(keyboard: &WlKeyboard, serial: u32, time_ms: u32, key: u32, pressed: bool) {
    let state = if pressed {
        KeyState::Pressed
    } else {
        KeyState::Released
    };
    keyboard.key(serial, time_ms, key, state);
}

pub fn send_modifiers(keyboard: &WlKeyboard, serial: u32, modifiers: KeyboardModifiers) {
    keyboard.modifiers(
        serial,
        modifiers.depressed,
        modifiers.latched,
        modifiers.locked,
        modifiers.group,
    );
}
