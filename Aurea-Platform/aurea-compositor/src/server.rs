// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Wayland server modules and public API.

mod builder;
mod client;
#[cfg(feature = "drm")]
mod display_configuration;
mod display_events;
#[cfg(feature = "drm")]
mod display_inventory;
#[cfg(feature = "drm")]
mod display_manager;
mod event_loop;
mod text_insertion;
#[cfg(feature = "drm")]
mod tablet;
#[cfg(feature = "drm")]
#[allow(dead_code)] // Dispatch is activated during the native tablet-v2 cutover.
mod tablet_wayland;

#[cfg(feature = "drm")]
pub(crate) use tablet::{NativeTabletEvent, NativeTabletPadLifecycleEvent};
#[cfg(feature = "drm")]
pub(crate) use tablet_wayland::{TabletPadDelivery, TabletPadPublication, TabletToolPublication, TabletWaylandManager};
#[cfg(feature = "drm")]
pub(crate) use tablet_wayland::translate_pad_events;

#[cfg(feature = "drm")]
mod drm_surface_lifecycle;

#[cfg(feature = "drm")]
mod gbm_lifecycle;

#[cfg(feature = "gles")]
mod gles_lifecycle;

#[cfg(feature = "drm")]
mod input;

mod output;
mod resource_limits;
mod seat;
mod selection;
mod selection_history;
mod session;
mod session_events;
mod shm;
mod socket;
mod state;

#[cfg(feature = "drm")]
mod smithay_output_lifecycle;

#[cfg(feature = "drm")]
mod udev_events;

#[cfg(feature = "drm")]
mod rendering;

#[cfg(feature = "drm")]
mod output_lifecycle;

#[cfg(feature = "drm")]
pub use display_configuration::DisplayConfigurationHandle;
#[cfg(feature = "drm")]
pub use display_manager::CompositorDisplayManager;
pub use event_loop::WaylandServer;
