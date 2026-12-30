// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! What the compositor calls to drive the seat.

use wayland_server::{Resource, protocol::wl_surface::WlSurface};

use crate::{WaylandClientId, WaylandSurfaceId, core::WaylandCoreState};

use super::{
    capabilities::SeatCapabilities,
    error::SeatError,
    focus::{KeyRepeat, KeyboardModifiers},
    keyboard_events,
    keymap::KeymapFile,
    pointer_events,
};

fn owner_of(surface: &WlSurface) -> Option<WaylandClientId> {
    surface
        .client()
        .map(|client| WaylandClientId::from_client(&client))
}

impl WaylandCoreState {
    /// Updates the display-global position used by drag icon overlays.
    pub fn set_drag_pointer_position(&mut self, x: f64, y: f64) {
        self.data_device.drag_drop.set_pointer_position(x, y);
    }

    /// Chooses which devices the seat advertises and tells every bound client.
    /// A keyboard needs a keymap first: clients cannot interpret key codes
    /// without one.
    pub fn set_seat_capabilities(
        &mut self,
        capabilities: SeatCapabilities,
    ) -> Result<(), SeatError> {
        if capabilities.keyboard && self.seat_runtime.keymap.is_none() {
            return Err(SeatError::KeyboardNeedsKeymap);
        }
        self.seat_runtime.capabilities = capabilities;
        for seat in self.seat_runtime.binds.seats() {
            seat.capabilities(capabilities.to_protocol());
        }
        Ok(())
    }

    /// Sets the xkb keymap (text format v1) and sends it to every bound keyboard.
    pub fn set_keyboard_keymap(&mut self, xkb_text: &str) -> Result<(), SeatError> {
        let keymap = KeymapFile::new(xkb_text)?;
        let repeat = self.seat_runtime.repeat;
        for keyboard in self.seat_runtime.binds.all_keyboards() {
            keyboard_events::send_setup(&keyboard, &keymap, repeat);
        }
        self.seat_runtime.keymap = Some(keymap);
        Ok(())
    }

    pub fn set_keyboard_repeat(&mut self, rate: i32, delay: i32) {
        self.seat_runtime.repeat = KeyRepeat {
            rate: rate.max(0),
            delay: delay.max(0),
        };
        let repeat = self.seat_runtime.repeat;
        for keyboard in self.seat_runtime.binds.all_keyboards() {
            keyboard_events::send_repeat(&keyboard, repeat);
        }
    }

    /// Moves keyboard focus. `None` leaves every surface.
    pub fn set_keyboard_focus(
        &mut self,
        surface: Option<&WaylandSurfaceId>,
    ) -> Result<(), SeatError> {
        if self.seat_runtime.focus.keyboard.as_ref() == surface {
            return Ok(());
        }
        let next = match surface {
            Some(id) => Some((
                id.clone(),
                self.seat_runtime
                    .surfaces
                    .live(id)
                    .ok_or(SeatError::UnknownSurface)?,
            )),
            None => None,
        };
        if let Some(previous) = self.seat_runtime.focus.keyboard.take()
            && let Some(resource) = self.seat_runtime.surfaces.live(&previous)
            && let Some(owner) = owner_of(&resource)
        {
            let serial = self.next_protocol_serial();
            for keyboard in self.seat_runtime.binds.keyboards_of(&owner) {
                keyboard_events::send_leave(&keyboard, serial, &resource);
            }
        }
        if let Some((id, resource)) = next {
            if let Some(owner) = owner_of(&resource) {
                let serial = self.next_protocol_serial();
                let modifiers_serial = self.next_protocol_serial();
                let modifiers = self.seat_runtime.modifiers;
                for keyboard in self.seat_runtime.binds.keyboards_of(&owner) {
                    keyboard_events::send_enter(
                        &keyboard,
                        serial,
                        &resource,
                        modifiers,
                        modifiers_serial,
                    );
                }
            }
            self.seat_runtime.focus.keyboard = Some(id);
        }
        self.deliver_selection_to_focus();
        Ok(())
    }

    /// A key went down or up. Delivered to the focused client only; a key
    /// press also becomes proof of user input for `xdg_activation`.
    pub fn keyboard_key(&mut self, time_ms: u32, key: u32, pressed: bool) {
        let Some(resource) = self.focused_keyboard_surface() else {
            return;
        };
        let Some(owner) = owner_of(&resource) else {
            return;
        };
        let serial = self.next_protocol_serial();
        for keyboard in self.seat_runtime.binds.keyboards_of(&owner) {
            keyboard_events::send_key(&keyboard, serial, time_ms, key, pressed);
        }
        if pressed {
            self.record_input_serial(&owner, serial);
        }
    }

    /// The modifier state changed (the compositor's xkb state computed it).
    pub fn keyboard_modifiers(&mut self, modifiers: KeyboardModifiers) {
        if self.seat_runtime.modifiers == modifiers {
            return;
        }
        self.seat_runtime.modifiers = modifiers;
        let Some(resource) = self.focused_keyboard_surface() else {
            return;
        };
        let Some(owner) = owner_of(&resource) else {
            return;
        };
        let serial = self.next_protocol_serial();
        for keyboard in self.seat_runtime.binds.keyboards_of(&owner) {
            keyboard_events::send_modifiers(&keyboard, serial, modifiers);
        }
    }

    /// Moves pointer focus to `surface` with the pointer at (`x`, `y`) in the
    /// surface's own coordinates. `None` leaves every surface.
    pub fn set_pointer_focus(
        &mut self,
        surface: Option<(&WaylandSurfaceId, f64, f64)>,
    ) -> Result<(), SeatError> {
        if self.data_device.drag_drop.is_active() {
            let target = match surface {
                Some((id, x, y)) => {
                    let resource = self
                        .seat_runtime
                        .surfaces
                        .live(id)
                        .ok_or(SeatError::UnknownSurface)?;
                    owner_of(&resource).map(|owner| (owner, resource, x, y))
                }
                None => None,
            };
            self.data_device.drag_drop.set_pointer_target(target);
            return Ok(());
        }
        if let (Some(current), Some((next, _, _))) =
            (self.seat_runtime.focus.pointer.as_ref(), surface)
            && current == next
        {
            return Ok(());
        }
        self.leave_drag_target();
        let next = match surface {
            Some((id, x, y)) => Some((
                id.clone(),
                self.seat_runtime
                    .surfaces
                    .live(id)
                    .ok_or(SeatError::UnknownSurface)?,
                x,
                y,
            )),
            None => None,
        };
        if let Some(previous) = self.seat_runtime.focus.pointer.take()
            && let Some(resource) = self.seat_runtime.surfaces.live(&previous)
            && let Some(owner) = owner_of(&resource)
        {
            let serial = self.next_protocol_serial();
            for pointer in self.seat_runtime.binds.pointers_of(&owner) {
                pointer_events::send_leave(&pointer, serial, &resource);
            }
        }
        if let Some((id, resource, x, y)) = next {
            if let Some(owner) = owner_of(&resource) {
                let serial = self.next_protocol_serial();
                for pointer in self.seat_runtime.binds.pointers_of(&owner) {
                    pointer_events::send_enter(&pointer, serial, &resource, x, y);
                }
            }
            self.seat_runtime.focus.pointer = Some(id);
        }
        Ok(())
    }

    /// The pointer moved inside the focused surface.
    pub fn pointer_motion(&mut self, time_ms: u32, x: f64, y: f64) {
        if self.data_device.drag_drop.is_active() {
            self.update_drag_target(time_ms, x, y);
            return;
        }
        let Some((resource, owner)) = self.focused_pointer_target() else {
            self.leave_drag_target();
            return;
        };
        let _ = resource;
        for pointer in self.seat_runtime.binds.pointers_of(&owner) {
            pointer_events::send_motion(&pointer, time_ms, x, y);
        }
        self.update_drag_target(time_ms, x, y);
    }

    /// A pointer button went down or up. A press also becomes proof of user
    /// input for `xdg_activation`.
    pub fn pointer_button(&mut self, time_ms: u32, button: u32, pressed: bool) {
        if let Some(owner) = self
            .data_device
            .drag_drop
            .active()
            .map(|drag| drag.owner.clone())
        {
            let serial = self.next_protocol_serial();
            for pointer in self.seat_runtime.binds.pointers_of(&owner) {
                pointer_events::send_button(&pointer, serial, time_ms, button, pressed);
            }
            if pressed {
                self.seat_runtime.pressed_pointer_buttons.insert(button);
            } else {
                self.seat_runtime.pressed_pointer_buttons.remove(&button);
            }
            if !pressed && button == 0x110 {
                self.finish_drag(true);
            }
            if self.seat_runtime.pressed_pointer_buttons.is_empty() {
                self.seat_runtime.pointer_grab = None;
            }
            return;
        }
        let Some((_resource, owner)) = self.focused_pointer_target() else {
            return;
        };
        let serial = self.next_protocol_serial();
        for pointer in self.seat_runtime.binds.pointers_of(&owner) {
            pointer_events::send_button(&pointer, serial, time_ms, button, pressed);
        }
        if pressed {
            self.record_input_serial(&owner, serial);
            self.seat_runtime.pressed_pointer_buttons.insert(button);
            if self.seat_runtime.pointer_grab.is_none()
                && let Some(origin) = self.seat_runtime.focus.pointer.clone()
            {
                self.seat_runtime.pointer_grab = Some(super::runtime::PointerGrabProof {
                    owner: owner.clone(),
                    origin,
                    serial,
                });
            }
        } else {
            self.seat_runtime.pressed_pointer_buttons.remove(&button);
            if self.seat_runtime.pressed_pointer_buttons.is_empty() {
                self.seat_runtime.pointer_grab = None;
            }
        }
    }

    pub(crate) fn active_pointer_grab_matches(
        &self,
        owner: &WaylandClientId,
        origin: &WaylandSurfaceId,
        serial: u32,
    ) -> bool {
        !self.seat_runtime.pressed_pointer_buttons.is_empty()
            && self.seat_runtime.pointer_grab.as_ref().is_some_and(|grab| {
                &grab.owner == owner && &grab.origin == origin && grab.serial == serial
            })
    }

    /// A scroll step on one axis, in the protocol's surface-local units.
    pub fn pointer_axis(&mut self, time_ms: u32, vertical: bool, value: f64) {
        let Some((_resource, owner)) = self.focused_pointer_target() else {
            return;
        };
        for pointer in self.seat_runtime.binds.pointers_of(&owner) {
            pointer_events::send_axis(&pointer, time_ms, vertical, value);
        }
    }

    fn focused_keyboard_surface(&self) -> Option<WlSurface> {
        let id = self.seat_runtime.focus.keyboard.as_ref()?;
        self.seat_runtime.surfaces.live(id)
    }

    pub(crate) fn focused_pointer_target(&self) -> Option<(WlSurface, WaylandClientId)> {
        let id = self.seat_runtime.focus.pointer.as_ref()?;
        let resource = self.seat_runtime.surfaces.live(id)?;
        let owner = owner_of(&resource)?;
        Some((resource, owner))
    }
}

impl WaylandCoreState {
    /// A surface is gone: forget its resource and drop any focus on it
    /// without events (the client destroyed it, so there is nobody to tell).
    pub(crate) fn forget_surface_for_seat(&mut self, surface: &WaylandSurfaceId) {
        let drag_surface_gone = self.data_device.drag_drop.active().is_some_and(|drag| {
            &drag.origin == surface
                || drag
                    .icon
                    .as_ref()
                    .is_some_and(|icon| &WaylandSurfaceId::from_resource(icon) == surface)
                || drag.target.as_ref().is_some_and(|target| {
                    &WaylandSurfaceId::from_resource(&target.surface) == surface
                })
        });
        if drag_surface_gone {
            self.finish_drag(false);
        }
        if self
            .seat_runtime
            .pointer_grab
            .as_ref()
            .is_some_and(|grab| &grab.origin == surface)
        {
            self.seat_runtime.pointer_grab = None;
            self.seat_runtime.pressed_pointer_buttons.clear();
        }
        self.seat_runtime.surfaces.remove(surface);
        if self.seat_runtime.focus.keyboard.as_ref() == Some(surface) {
            self.seat_runtime.focus.keyboard = None;
        }
        if self.seat_runtime.focus.pointer.as_ref() == Some(surface) {
            self.seat_runtime.focus.pointer = None;
        }
    }
}
