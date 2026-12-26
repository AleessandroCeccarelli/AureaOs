// SPDX-License-Identifier: GPL-3.0-or-later
//! Registration metadata for one runtime-owned service.

use std::sync::Arc;

use super::{ServiceId, ServiceLifecycle};

/// A service registration and its dependency declarations.
pub struct ServiceRegistration {
    pub(crate) id: ServiceId,
    pub(crate) required: Vec<ServiceId>,
    pub(crate) optional: Vec<ServiceId>,
    pub(crate) service: Arc<dyn ServiceLifecycle>,
}

impl ServiceRegistration {
    /// Creates a registration with required and optional dependencies.
    pub fn new(
        id: ServiceId,
        required: Vec<ServiceId>,
        optional: Vec<ServiceId>,
        service: Arc<dyn ServiceLifecycle>,
    ) -> Self {
        Self {
            id,
            required,
            optional,
            service,
        }
    }

    /// Returns this registration's identity.
    pub fn id(&self) -> &ServiceId {
        &self.id
    }
}
