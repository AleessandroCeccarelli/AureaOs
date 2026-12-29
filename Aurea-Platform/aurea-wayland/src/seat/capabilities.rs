// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Which input devices the seat offers.

use wayland_server::protocol::wl_seat::Capability;

/// Capabilities the compositor has connected to a real event path. Touch is
/// not implemented and is never advertised.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SeatCapabilities {
    pub pointer: bool,
    pub keyboard: bool,
}

impl SeatCapabilities {
    pub fn to_protocol(self) -> Capability {
        let mut capabilities = Capability::empty();
        if self.pointer {
            capabilities |= Capability::Pointer;
        }
        if self.keyboard {
            capabilities |= Capability::Keyboard;
        }
        capabilities
    }
}
