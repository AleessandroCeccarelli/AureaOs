// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Server-assigned identity and lifecycle for Wayland client connections.

mod identity;
mod lifecycle;
mod public_client;

pub use identity::WaylandClientId;
pub(super) use lifecycle::ClientDisconnectQueue;
pub(super) use public_client::PublicClientData;
