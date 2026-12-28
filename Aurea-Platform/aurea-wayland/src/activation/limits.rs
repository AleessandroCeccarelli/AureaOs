// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Lifetimes and budgets of the activation service.

use std::time::Duration;

/// A token that is not redeemed within this time is forgotten.
pub const ACTIVATION_TOKEN_LIFETIME: Duration = Duration::from_secs(15);
/// A cited input serial stays valid for this long.
pub const INPUT_PROOF_LIFETIME: Duration = Duration::from_secs(10);
/// Live tokens one client may hold.
pub const MAX_ACTIVATION_TOKENS_PER_CLIENT: usize = 16;
/// Live tokens across all clients and the compositor.
pub const MAX_ACTIVATION_TOKENS: usize = 256;
/// Longest `app_id` kept on a token, in bytes.
pub const MAX_ACTIVATION_APP_ID_BYTES: usize = 256;
/// Redeemed requests waiting for the window policy.
pub const MAX_ACTIVATION_REQUESTS: usize = 64;
/// Recent input serials remembered per client.
pub const MAX_INPUT_SERIALS_PER_CLIENT: usize = 32;
