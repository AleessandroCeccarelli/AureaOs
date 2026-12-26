// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! One concrete, owned replacement resource package for a target display route.

use crate::DisplayTargetRoute;

/// Concrete resource package prepared for one route.
///
/// The generic value is owned by this entry. At integration time it can be a
/// domain-owned package containing a GBM allocation, framebuffer guard and
/// renderer-side import. This layer does not duplicate those owners or their
/// teardown policy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayPreparedOutputResource<R> {
    route: DisplayTargetRoute,
    resource: R,
}

impl<R> DisplayPreparedOutputResource<R> {
    pub fn new(route: DisplayTargetRoute, resource: R) -> Self {
        Self { route, resource }
    }

    pub const fn route(&self) -> DisplayTargetRoute {
        self.route
    }
    pub const fn resource(&self) -> &R {
        &self.resource
    }
    pub fn resource_mut(&mut self) -> &mut R {
        &mut self.resource
    }
    pub fn into_resource(self) -> R {
        self.resource
    }
}
