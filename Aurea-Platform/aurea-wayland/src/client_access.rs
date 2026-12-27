// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Server-assigned identity and lifecycle for Wayland client connections.

mod identity;
mod lifecycle;
mod public_client;

pub use identity::WaylandClientId;
pub(crate) use lifecycle::ClientDisconnectQueue;
pub(crate) use public_client::PublicClientData;
