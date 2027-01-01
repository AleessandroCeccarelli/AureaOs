// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Explicit capacity budgets for compositor-owned resources.

use aurea_compositor::service::BufferUseLimits;

/// Initial bound for live Wayland buffer attachments and active consumers.
///
/// These capacities are counts, not a byte budget. SHM storage has its own
/// limits. They provide headroom for visible surfaces and a few in-flight
/// frames while bounding retained generations.
pub(super) const BUFFER_USE_LIMITS: BufferUseLimits = BufferUseLimits {
    max_uses_per_client: 512,
    max_uses_global: 8_192,
    max_leases_per_client: 64,
    max_leases_global: 2_048,
};
