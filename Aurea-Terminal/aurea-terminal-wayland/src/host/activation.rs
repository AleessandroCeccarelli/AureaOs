// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

//! Takes focus when the user clicks one of Terminal's notifications, through
//! the standard `xdg_activation_v1` protocol. The compositor only honours a
//! token that the presentation layer obtained for that click; a compositor
//! without the protocol, or a click without a token, leaves focus alone.

use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, globals::GlobalList};
use wayland_protocols::xdg::activation::v1::client::xdg_activation_v1::XdgActivationV1;

use super::state::TerminalWindow;

pub struct Activation {
    manager: Option<XdgActivationV1>,
}

impl Activation {
    pub fn bind(globals: &GlobalList, qh: &QueueHandle<TerminalWindow>) -> Self {
        Self {
            manager: globals.bind(qh, 1..=1, ()).ok(),
        }
    }

    /// Ask the compositor to focus `surface` with `token`.
    pub fn activate(
        &self,
        token: String,
        surface: &wayland_client::protocol::wl_surface::WlSurface,
    ) {
        if let Some(manager) = &self.manager {
            manager.activate(token, surface);
        }
    }
}

impl Dispatch<XdgActivationV1, ()> for TerminalWindow {
    fn event(
        _: &mut Self,
        _: &XdgActivationV1,
        _: <XdgActivationV1 as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
