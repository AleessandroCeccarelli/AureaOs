// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Transitional protocol-handler adapters for the compositor seat.
//!
//! This module contains only Smithay trait wiring. It does not own input
//! policy, device state, or session lifecycle.

use smithay::{
    input::{
        Seat, SeatHandler, SeatState,
        pointer::CursorImageStatus,
    },
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    wayland::{
        input_method::{InputMethodHandler, PopupSurface},
        tablet_manager::TabletSeatHandler,
    },
};

use crate::compositor::AureaCompositor;

impl TabletSeatHandler for AureaCompositor {}

impl InputMethodHandler for AureaCompositor {
    fn new_popup(&mut self, _surface: PopupSurface) {}
    fn dismiss_popup(&mut self, _surface: PopupSurface) {}
    fn popup_repositioned(&mut self, _surface: PopupSurface) {}
    fn parent_geometry(
        &self,
        _parent: &WlSurface,
    ) -> smithay::utils::Rectangle<i32, smithay::utils::Logical> {
        smithay::utils::Rectangle::default()
    }
}

impl SeatHandler for AureaCompositor {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;

    fn seat_state(&mut self) -> &mut SeatState<Self> {
        &mut self.seat_state
    }

    fn focus_changed(&mut self, seat: &Seat<Self>, focused: Option<&WlSurface>) {
        self.text_focus.keyboard_focus_changed();
        smithay::wayland::selection::data_device::set_data_device_focus(
            &self.display_handle,
            seat,
            focused.and_then(|surface| surface.client()),
        );
    }

    fn cursor_image(&mut self, _seat: &Seat<Self>, image: CursorImageStatus) {
        self.cursor_image = image;
        if matches!(&self.cursor_image, CursorImageStatus::Named(_)) {
            self.cursor_asset_warmup_until =
                Some(std::time::Instant::now() + std::time::Duration::from_secs(3));
        }
        self.request_all_output_frames();
    }
}
