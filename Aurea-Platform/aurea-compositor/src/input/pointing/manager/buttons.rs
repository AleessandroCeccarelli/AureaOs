// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! buttons operations for pointing devices.

use super::*;

impl PointerManager {
        /// Tracks a physical button transition for its originating device.
        /// Updates one physical button and reports whether the shared seat state changed.
        ///
        /// If two devices hold the same button, only the first press and final
        /// release are forwarded to the single Wayland seat pointer.
        pub fn update_button(&mut self, device: InputDeviceId, button: u32, pressed: bool) -> bool {
            let was_pressed = self
                .pressed_buttons
                .values()
                .any(|buttons| buttons.contains(&button));
    
            if pressed {
                let inserted = self
                    .pressed_buttons
                    .entry(device)
                    .or_default()
                    .insert(button);
                inserted && !was_pressed
            } else {
                let removed = if let Some(buttons) = self.pressed_buttons.get_mut(&device) {
                    let removed = buttons.remove(&button);
                    if buttons.is_empty() {
                        self.pressed_buttons.remove(&device);
                    }
                    removed
                } else {
                    false
                };
                removed
                    && !self
                        .pressed_buttons
                        .values()
                        .any(|buttons| buttons.contains(&button))
            }
        }

        /// Removes a device's held buttons and returns only seat buttons no other
        /// connected device still holds.
        pub fn take_buttons_released_by_device(&mut self, device: InputDeviceId) -> Vec<u32> {
            let removed = self.pressed_buttons.remove(&device).unwrap_or_default();
            let mut released = removed
                .into_iter()
                .filter(|button| {
                    !self
                        .pressed_buttons
                        .values()
                        .any(|buttons| buttons.contains(button))
                })
                .collect::<Vec<_>>();
            released.sort_unstable();
            released
        }
}
