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

pub mod id_map;
pub mod request_mapping;
