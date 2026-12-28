// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! What a token remembers.

use std::time::Instant;

use crate::{WaylandClientId, WaylandSurfaceId};

/// Who asked for the token.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ActivationOrigin {
    /// The compositor itself, for example after a click on a notification.
    Compositor,
    /// A client, through `xdg_activation_token_v1`.
    Client(WaylandClientId),
}

/// One live token.
#[derive(Clone, Debug)]
pub struct ActivationTokenRecord {
    pub origin: ActivationOrigin,
    /// The application the token is meant for, if the issuer said so.
    pub app_id: Option<String>,
    /// The surface the issuer was acting from, if it said so.
    pub origin_surface: Option<WaylandSurfaceId>,
    /// True when the activation follows genuine user input.
    pub trusted: bool,
    pub issued_at: Instant,
}
