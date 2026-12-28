// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounds on what the compositor may publish.

/// Most outputs published at once. The shared display contract allows fewer
/// active displays; this only bounds what the protocol layer will hold.
pub const MAX_WAYLAND_OUTPUTS: usize = 16;
/// Longest name, make, model or description, in bytes.
pub const MAX_OUTPUT_TEXT_BYTES: usize = 128;
