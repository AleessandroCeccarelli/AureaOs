// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session-bus transport of the system notification service.
//!
//! Applications reach the service through the standard Linux channel,
//! `org.freedesktop.Notifications` on the session bus, so every Wayland
//! application, Flatpak ones included, works unchanged. One file, one
//! responsibility:
//!
//! - `request_mapping`: pure translation of a `Notify` call into AureaOS types
//! - `id_map`: numeric freedesktop ids and per-producer ownership
//! - `caller`: bus sender to verified application (or the shared unverified identity)
//! - `platform`: the production caller resolver and its fallback
//! - `interface`: the `Notify`, `CloseNotification`, `GetCapabilities` methods
//! - `signals`: lifecycle events to `NotificationClosed` / `ActionInvoked`
//! - `session`: owns the bus name and runs the signal worker

pub mod caller;
pub mod id_map;
mod interface;
pub mod platform;
pub mod request_mapping;
mod session;
mod signals;

pub use session::NotificationBusSession;
