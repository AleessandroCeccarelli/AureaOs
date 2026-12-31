// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — App Window (Wayland)
// Copyright (C) 2026 Alessandro Ceccarelli

//! Keyboard protocol events: layout, key presses with auto-repeat, focus
//! and modifiers.

use aurea_app_window::{App, Event, KeyEvent, Modifiers, RepeatTiming, repeat_timing};
use calloop::{
    LoopHandle, RegistrationToken,
    timer::{TimeoutAction, Timer},
};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, WEnum,
    protocol::wl_keyboard::{self, KeyState, KeymapFormat, WlKeyboard},
};

use crate::{host::Host, keymap::XkbKeyboard};

/// The key being held and the timer that repeats it.
struct Active {
    key: u32,
    event: KeyEvent,
    token: Option<RegistrationToken>,
}

#[derive(Default)]
pub struct KeyRepeat {
    timing: Option<RepeatTiming>,
    active: Option<Active>,
}

impl KeyRepeat {
    fn current(&self) -> Option<(KeyEvent, std::time::Duration)> {
        let timing = self.timing?;
        let active = self.active.as_ref()?;
        Some((active.event.clone(), timing.interval))
    }

    pub fn stop<State>(&mut self, handle: &LoopHandle<'static, State>) {
        if let Some(active) = self.active.take()
            && let Some(token) = active.token
        {
            handle.remove(token);
        }
    }
}

pub struct KeyboardInput {
    device: WlKeyboard,
    xkb: XkbKeyboard,
    modifiers: Modifiers,
    pub repeat: KeyRepeat,
}

impl KeyboardInput {
    pub fn new(device: WlKeyboard) -> Self {
        Self {
            device,
            xkb: XkbKeyboard::new(),
            modifiers: Modifiers::default(),
            repeat: KeyRepeat::default(),
        }
    }

    pub fn release(self) {
        if self.device.version() >= 3 {
            self.device.release();
        }
    }
}

impl<A: App + 'static> Host<A> {
    fn start_repeat(&mut self, key: u32, event: KeyEvent) {
        let Some(keyboard) = self.keyboard.as_mut() else {
            return;
        };
        keyboard.repeat.stop(&self.loop_handle);
        let Some(timing) = keyboard.repeat.timing else {
            return;
        };
        let token = self
            .loop_handle
            .insert_source(
                Timer::from_duration(timing.delay),
                |_, _, host: &mut Self| host.repeat_tick(),
            )
            .ok();
        if let Some(keyboard) = self.keyboard.as_mut() {
            keyboard.repeat.active = Some(Active { key, event, token });
        }
    }

    fn repeat_tick(&mut self) -> TimeoutAction {
        let Some((mut event, interval)) = self
            .keyboard
            .as_ref()
            .and_then(|keyboard| keyboard.repeat.current())
        else {
            return TimeoutAction::Drop;
        };
        event.repeat = true;
        self.deliver(Event::Key(event));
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
                        eprintln!("aurea-app-window: the keyboard layout could not be loaded");
                    }
                } else {
                    keyboard.xkb.load_from_text(String::new());
                }
            }
            wl_keyboard::Event::Enter { surface, .. } => {
                if surface == self.window.surface {
                    self.deliver(Event::Focus(true));
                }
            }
            wl_keyboard::Event::Leave { surface, .. } => {
                if surface == self.window.surface {
                    if let Some(keyboard) = self.keyboard.as_mut() {
                        keyboard.repeat.stop(&self.loop_handle);
                    }
                    self.deliver(Event::Focus(false));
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
                keyboard.modifiers = modifiers;
                self.deliver(Event::Modifiers(modifiers));
            }
            wl_keyboard::Event::RepeatInfo { rate, delay } => {
                if let Some(keyboard) = self.keyboard.as_mut() {
                    keyboard.repeat.timing = repeat_timing(rate, delay);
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
                let Some((keysym, text)) = keyboard.xkb.translate(key) else {
                    return;
                };
                let repeats = keyboard.xkb.repeats(key);
                let event = KeyEvent {
                    keysym,
                    text,
                    modifiers: keyboard.modifiers,
                    repeat: false,
                };
                self.deliver(Event::Key(event.clone()));
                if repeats {
                    self.start_repeat(key, event);
                }
            }
            WEnum::Value(KeyState::Released) => {
                if let Some(keyboard) = self.keyboard.as_mut()
                    && keyboard
                        .repeat
                        .active
                        .as_ref()
                        .is_some_and(|active| active.key == key)
                {
                    keyboard.repeat.stop(&self.loop_handle);
                }
            }
            _ => {}
        }
    }
}

impl<A: App + 'static> Dispatch<WlKeyboard, ()> for Host<A> {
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
