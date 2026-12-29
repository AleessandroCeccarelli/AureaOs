// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounds on what a client may offer.

/// Mime types one source may offer.
pub const MAX_MIME_TYPES_PER_SOURCE: usize = 64;
/// Longest mime type, in bytes.
pub const MAX_MIME_TYPE_BYTES: usize = 255;
/// Live data sources one client may hold.
pub const MAX_DATA_SOURCES_PER_CLIENT: usize = 64;
