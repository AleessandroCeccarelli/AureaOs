// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

//! Keyboard protocol handler.

use smithay_client_toolkit::reexports::client::{
    Connection, QueueHandle,
    protocol::{wl_keyboard, wl_surface},
};
use smithay_client_toolkit::{
    delegate_keyboard,
    seat::keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers},
    shell::WaylandSurface,
};

use aurea_terminal_core::KeyModifiers;

use super::state::TerminalWindow;

impl TerminalWindow {
    /// A press or an auto-repeat of one key.
    pub fn handle_key(&mut self, event: KeyEvent) {
        let request = self.view.key_pressed(event.keysym, event.utf8.as_deref());
        self.apply(request);
        self.redraw_if_needed();
    }
}

impl KeyboardHandler for TerminalWindow {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        surface: &wl_surface::WlSurface,
        _: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
        if self.window.wl_surface() == surface {
            self.view.set_focus(true);
        }
    }

    fn leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        surface: &wl_surface::WlSurface,
        _: u32,
    ) {
        if self.window.wl_surface() == surface {
            self.view.set_focus(false);
            if let Some(clipboard) = self.clipboard.as_mut() {
                clipboard.cancel_paste();
                clipboard.clear_input_serial();
            }
        }
    }

    fn press_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        serial: u32,
        event: KeyEvent,
    ) {
        if let Some(clipboard) = self.clipboard.as_ref() {
            clipboard.set_input_serial(serial);
        }
        self.handle_key(event);
    }

    fn repeat_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        event: KeyEvent,
    ) {
        self.handle_key(event);
    }

    fn release_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        _: KeyEvent,
    ) {
    }

    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        modifiers: Modifiers,
        _: RawModifiers,
        _: u32,
    ) {
        self.view.set_modifiers(KeyModifiers {
            shift: modifiers.shift,
            alt: modifiers.alt,
            control: modifiers.ctrl,
            super_key: modifiers.logo,
        });
    }
}

delegate_keyboard!(TerminalWindow);
