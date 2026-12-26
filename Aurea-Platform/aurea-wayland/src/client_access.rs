// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Server-assigned identity for Wayland client connections.
//!
//! Client access is established by the server at connection insertion time.
//! Peer credentials are deliberately not used as a substitute for this
//! in-process capability classification.

use wayland_server::backend::ClientData;

/// Data assigned to clients accepted from the public Wayland listening socket.
#[derive(Debug, Default)]
pub(super) struct PublicClientData;

impl ClientData for PublicClientData {}
