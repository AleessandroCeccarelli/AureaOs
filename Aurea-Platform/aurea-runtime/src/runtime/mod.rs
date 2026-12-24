// SPDX-License-Identifier: GPL-3.0-or-later
//! AURORA service registry and lifecycle orchestration.

mod dependencies;
mod shutdown;
mod startup;

use std::collections::BTreeMap;
use std::sync::Arc;

pub use crate::{RuntimeError, ServiceId, ServiceLifecycle, ServiceRegistration, ServiceState};

struct ServiceEntry {
    required: Vec<ServiceId>,
    optional: Vec<ServiceId>,
    service: Arc<dyn ServiceLifecycle>,
    state: ServiceState,
}

/// Composes and supervises the lifecycle of registered AURORA services.
#[derive(Default)]
pub struct AuroraRuntime {
    services: BTreeMap<ServiceId, ServiceEntry>,
    startup_order: Vec<ServiceId>,
    started: bool,
    sealed: bool,
}

impl AuroraRuntime {
    /// Creates an empty runtime.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a service before startup.
    pub fn register(&mut self, registration: ServiceRegistration) -> Result<(), RuntimeError> {
        if self.started || self.sealed {
            return Err(RuntimeError::InvalidLifecycleOperation {
                service: registration.id,
                state: ServiceState::Ready,
            });
        }

        let id = registration.id;
        if self.services.contains_key(&id) {
            return Err(RuntimeError::DuplicateService(id));
        }

        self.services.insert(
            id,
            ServiceEntry {
                required: registration.required,
                optional: registration.optional,
                service: registration.service,
                state: ServiceState::Registered,
            },
        );
        Ok(())
    }

    /// Validates dependencies and returns deterministic startup order.
    pub fn startup_order(&self) -> Result<Vec<ServiceId>, RuntimeError> {
        dependencies::startup_order(&self.services)
    }

    /// Starts every service in dependency order with reverse-order rollback.
    pub fn start_all(&mut self) -> Result<(), RuntimeError> {
        super::startup::start_all(
            &mut self.services,
            &mut self.startup_order,
            &mut self.started,
            &mut self.sealed,
        )
    }

    /// Stops ready services in reverse dependency order.
    pub fn stop_all(&mut self) -> Result<(), RuntimeError> {
        super::shutdown::stop_all(
            &mut self.services,
            &mut self.startup_order,
            &mut self.started,
            &mut self.sealed,
        )
    }

    /// Returns the current state of a registered service.
    pub fn state(&self, id: &ServiceId) -> Option<ServiceState> {
        self.services.get(id).map(|entry| entry.state)
    }

    /// Returns the number of registered services.
    pub fn service_count(&self) -> usize {
        self.services.len()
    }

    /// Returns whether all registered services are ready.
    pub fn is_ready(&self) -> bool {
        self.started
            && !self.services.is_empty()
            && self
                .services
                .values()
                .all(|entry| entry.state == ServiceState::Ready)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/runtime_tests.rs"]
mod tests;
