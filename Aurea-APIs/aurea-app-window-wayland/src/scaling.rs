// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — App Window (Wayland)
// Copyright (C) 2026 Alessandro Ceccarelli

//! Exact output scale (`wp_fractional_scale_v1`) and the viewport that maps
//! the whole-number buffer onto the logical window (`wp_viewporter`).
//!
//! Both are optional: a compositor without them gets the integer scale from
//! [`aurea_app_window::ScaleTracker`] alone.

use aurea_app_window::App;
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

use crate::host::Host;

/// The per-surface objects; either may be absent.
#[derive(Default)]
pub struct SurfaceScaling {
    fractional: Option<WpFractionalScaleV1>,
    viewport: Option<WpViewport>,
}

impl SurfaceScaling {
    pub fn bind<A: App + 'static>(
        globals: &GlobalList,
        surface: &WlSurface,
        qh: &QueueHandle<Host<A>>,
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

impl<A: App + 'static> Dispatch<WpFractionalScaleV1, ()> for Host<A> {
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

macro_rules! ignore_events {
    ($($proxy:ty),* $(,)?) => {$(
        impl<A: App + 'static> Dispatch<$proxy, ()> for Host<A> {
            fn event(
                _: &mut Self,
                _: &$proxy,
                _: <$proxy as Proxy>::Event,
                _: &(),
                _: &Connection,
                _: &QueueHandle<Self>,
            ) {
            }
        }
    )*};
}

ignore_events!(WpFractionalScaleManagerV1, WpViewporter, WpViewport);
