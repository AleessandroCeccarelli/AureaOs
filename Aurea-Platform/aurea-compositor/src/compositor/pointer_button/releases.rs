// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Physical pointer button release handling for session and device lifecycle.

use super::*;

impl AureaCompositor {
    pub(crate) fn release_all_pointer_buttons(&mut self, time: u32) {
        let devices = self
            .pointer_manager
            .devices()
            .devices()
            .into_iter()
            .map(|device| device.id)
            .collect::<Vec<_>>();

        for device in devices {
            self.release_pointer_buttons_for_device(device, time);
        }
    }

    /// Synthesizes releases for buttons still held by a device being removed.
    pub(crate) fn release_pointer_buttons_for_device(&mut self, device: InputDeviceId, time: u32) {
        let buttons = self.pointer_manager.take_buttons_released_by_device(device);
        if buttons.is_empty() {
            return;
        }
        let Some(pointer) = self.seat.get_pointer() else {
            return;
        };

        for button in buttons {
            if self
                .desktop_panel_consumed_buttons
                .remove(&(device, button))
            {
                continue;
            }
            pointer.button(
                self,
                &ButtonEvent {
                    serial: SERIAL_COUNTER.next_serial(),
                    time,
                    button,
                    state: ButtonState::Released,
                },
            );
        }
        pointer.frame(self);
    }
}
