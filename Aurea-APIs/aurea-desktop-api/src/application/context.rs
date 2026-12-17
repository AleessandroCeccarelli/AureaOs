// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session-scoped application context.
//!
//! Platform integrations such as Clipboard remain owned by the application
//! host and use their native protocols; this context does not inject transport
//! clients or private service capabilities into applications.

/// Services made available to one running application instance.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ApplicationServices;

impl ApplicationServices {
    /// Creates the platform-neutral application service set.
    pub const fn new() -> Self {
        Self
    }
}

/// Stable per-instance application context.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ApplicationContext {
    services: ApplicationServices,
}

impl ApplicationContext {
    pub const fn new(services: ApplicationServices) -> Self {
        Self { services }
    }

    pub const fn services(&self) -> &ApplicationServices {
        &self.services
    }
}
