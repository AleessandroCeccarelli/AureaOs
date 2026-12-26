// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

//! Exact output scale (`wp_fractional_scale_v1`) and the viewport that maps
//! the whole-number buffer onto the logical window (`wp_viewporter`).
//!
//! Both are optional: a compositor without them gets the integer scale from
//! `scale.rs` alone.

use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, globals::GlobalList, protocol::wl_surface::WlSurface,
};
use wayland_protocols::wp::{
    fractional_scale::v1::client::{
        wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
        wp_fractional_scale_v1::{self, WpFractionalScaleV1},
    },
    viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
};

use super::state::TerminalWindow;

/// The per-surface objects; either may be absent.
#[derive(Default)]
pub struct SurfaceScaling {
    fractional: Option<WpFractionalScaleV1>,
    viewport: Option<WpViewport>,
}

impl SurfaceScaling {
    pub fn bind(
        globals: &GlobalList,
        surface: &WlSurface,
        qh: &QueueHandle<TerminalWindow>,
    ) -> Self {
        let manager: Option<WpFractionalScaleManagerV1> = globals.bind(qh, 1..=1, ()).ok();
        let viewporter: Option<WpViewporter> = globals.bind(qh, 1..=1, ()).ok();
        let viewport = viewporter.map(|viewporter| viewporter.get_viewport(surface, qh, ()));
        // A fractional scale is only usable together with the viewport that
        // maps the rounded-up buffer back onto the logical size.
        let fractional = viewport
            .as_ref()
            .and(manager)
            .map(|manager| manager.get_fractional_scale(surface, qh, ()));
        Self {
            fractional,
            viewport,
        }
    }

    /// Declares the logical size of the surface, independent of the buffer.
    pub fn set_logical_size(&self, width: u32, height: u32) {
        if let Some(viewport) = &self.viewport {
            viewport.set_destination(width as i32, height as i32);
        }
    }
}

impl Drop for SurfaceScaling {
    fn drop(&mut self) {
        if let Some(fractional) = self.fractional.take() {
            fractional.destroy();
        }
        if let Some(viewport) = self.viewport.take() {
            viewport.destroy();
        }
    }
}

impl Dispatch<WpFractionalScaleV1, ()> for TerminalWindow {
    fn event(
        state: &mut Self,
        _: &WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event {
            state.scale.set_fractional(scale);
            state.refresh_scale();
        }
    }
}

impl Dispatch<WpFractionalScaleManagerV1, ()> for TerminalWindow {
    fn event(
        _: &mut Self,
        _: &WpFractionalScaleManagerV1,
        _: <WpFractionalScaleManagerV1 as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WpViewporter, ()> for TerminalWindow {
    fn event(
        _: &mut Self,
        _: &WpViewporter,
        _: <WpViewporter as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WpViewport, ()> for TerminalWindow {
    fn event(
        _: &mut Self,
        _: &WpViewport,
        _: <WpViewport as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
