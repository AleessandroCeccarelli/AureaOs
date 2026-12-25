// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

//! Keyboard protocol events: layout, key presses with auto-repeat, focus
//! and modifiers.

use calloop::timer::{TimeoutAction, Timer};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, WEnum,
    protocol::wl_keyboard::{self, KeyState, KeymapFormat, WlKeyboard},
};

use super::{
    key_repeat::{KeyRepeat, repeat_timing},
    keymap::{KeyEvent, XkbKeyboard},
    state::TerminalWindow,
};

pub struct KeyboardInput {
    device: WlKeyboard,
    xkb: XkbKeyboard,
    pub repeat: KeyRepeat,
}

impl KeyboardInput {
    pub fn new(device: WlKeyboard) -> Self {
        Self {
            device,
            xkb: XkbKeyboard::new(),
            repeat: KeyRepeat::default(),
        }
    }

    pub fn release(self) {
        if self.device.version() >= 3 {
            self.device.release();
        }
    }
}

impl TerminalWindow {
    /// A press or an auto-repeat of one key.
    pub fn handle_key(&mut self, event: KeyEvent) {
        let request = self.view.key_pressed(event.keysym, event.utf8.as_deref());
        self.apply(request);
        self.redraw_if_needed();
    }

    fn start_repeat(&mut self, key: u32, event: KeyEvent) {
        let Some(keyboard) = self.keyboard.as_mut() else {
            return;
        };
        keyboard.repeat.stop(&self.loop_handle);
        let Some(timing) = keyboard.repeat.timing() else {
            return;
        };
        let token = self
            .loop_handle
            .insert_source(
                Timer::from_duration(timing.delay),
                |_, _, state: &mut TerminalWindow| state.repeat_tick(),
            )
            .ok();
        if let Some(keyboard) = self.keyboard.as_mut() {
            keyboard.repeat.begin(key, event, token);
        }
    }

    fn repeat_tick(&mut self) -> TimeoutAction {
        let Some((event, interval)) = self
            .keyboard
            .as_ref()
            .and_then(|keyboard| keyboard.repeat.current())
        else {
            return TimeoutAction::Drop;
        };
        self.handle_key(event);
        TimeoutAction::ToDuration(interval)
    }

    fn keyboard_event(&mut self, event: wl_keyboard::Event) {
        match event {
            wl_keyboard::Event::Keymap { format, fd, size } => {
                let Some(keyboard) = self.keyboard.as_mut() else {
                    return;
                };
                keyboard.repeat.stop(&self.loop_handle);
                if format == WEnum::Value(KeymapFormat::XkbV1) {
                    if !keyboard.xkb.load_from_fd(fd, size) {
                        eprintln!("Aurea Terminal: the keyboard layout could not be loaded");
                    }
                } else {
                    keyboard.xkb.load_from_text(String::new());
                }
            }
            wl_keyboard::Event::Enter { surface, .. } => {
                if surface == self.window.surface {
                    self.view.set_focus(true);
                }
            }
            wl_keyboard::Event::Leave { surface, .. } => {
                if surface == self.window.surface {
                    if let Some(keyboard) = self.keyboard.as_mut() {
                        keyboard.repeat.stop(&self.loop_handle);
                    }
                    self.view.set_focus(false);
                    if let Some(clipboard) = self.clipboard.as_mut() {
                        clipboard.cancel_pending_paste();
                    }
                }
            }
            wl_keyboard::Event::Key {
                serial, key, state, ..
            } => self.key_changed(serial, key, state),
            wl_keyboard::Event::Modifiers {
                mods_depressed,
                mods_latched,
                mods_locked,
                group,
                ..
            } => {
                let Some(keyboard) = self.keyboard.as_mut() else {
                    return;
                };
                let modifiers =
                    keyboard
                        .xkb
                        .update_modifiers(mods_depressed, mods_latched, mods_locked, group);
                self.view.set_modifiers(modifiers);
            }
            wl_keyboard::Event::RepeatInfo { rate, delay } => {
                if let Some(keyboard) = self.keyboard.as_mut() {
                    keyboard.repeat.set_timing(repeat_timing(rate, delay));
                }
            }
            _ => {}
        }
    }

    fn key_changed(&mut self, serial: u32, key: u32, state: WEnum<KeyState>) {
        match state {
            WEnum::Value(KeyState::Pressed) => {
                self.last_input_serial = Some(serial);
                let Some(keyboard) = self.keyboard.as_ref() else {
                    return;
                };
                let Some(event) = keyboard.xkb.key_event(key) else {
                    return;
                };
                let repeats = keyboard.xkb.repeats(key);
                self.handle_key(event.clone());
                if repeats {
                    self.start_repeat(key, event);
                }
            }
            WEnum::Value(KeyState::Released) => {
                if let Some(keyboard) = self.keyboard.as_mut()
                    && keyboard.repeat.is_repeating(key)
                {
                    keyboard.repeat.stop(&self.loop_handle);
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<WlKeyboard, ()> for TerminalWindow {
    fn event(
        state: &mut Self,
        _: &WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        state.keyboard_event(event);
    }
}
