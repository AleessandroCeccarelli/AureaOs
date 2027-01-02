// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2027 Alessandro Ceccarelli

//! Coordinates the PermissionBroker1 transport adapter around the one
//! session-owned broker and the trusted caller resolver.

use std::sync::Arc;

use aurea_desktop_api::application::PermissionBroker;
use aurea_security::LinuxSessionBusCallerResolver;

use super::interface::PermissionBrokerInterface;

/// Owns the dependencies required to expose the application permission API.
/// It does not create, clone into a second authority, or administer a broker.
pub(crate) struct PermissionBusManager {
    resolver: Arc<LinuxSessionBusCallerResolver>,
    broker: Arc<dyn PermissionBroker>,
}

impl PermissionBusManager {
    pub(crate) fn new(
        resolver: Arc<LinuxSessionBusCallerResolver>,
        broker: Arc<dyn PermissionBroker>,
    ) -> Self {
        Self { resolver, broker }
    }

    pub(crate) fn interface(&self) -> PermissionBrokerInterface {
        PermissionBrokerInterface::new(Arc::clone(&self.resolver), Arc::clone(&self.broker))
    }
}
