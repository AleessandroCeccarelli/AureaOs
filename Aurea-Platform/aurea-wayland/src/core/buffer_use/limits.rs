// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Explicit capacity policy for buffer-use and consumer-lease accounting.

/// Capacity limits for live buffer-use records and consumer leases.
///
/// No implicit production defaults are provided: the owner must select limits
/// from the compositor's resource policy before constructing the accounting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BufferUseLimits {
    pub(crate) max_uses_per_client: usize,
    pub(crate) max_uses_global: usize,
    pub(crate) max_leases_per_client: usize,
    pub(crate) max_leases_global: usize,
}

impl BufferUseLimits {
    pub(crate) fn is_valid(self) -> bool {
        self.max_uses_per_client > 0
            && self.max_uses_global > 0
            && self.max_leases_per_client > 0
            && self.max_leases_global > 0
            && self.max_uses_per_client <= self.max_uses_global
            && self.max_leases_per_client <= self.max_leases_global
    }
}
