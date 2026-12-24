// SPDX-License-Identifier: GPL-3.0-or-later
//! AURORA service registry and lifecycle orchestration.

mod dependencies;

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

    /// Starts every service in dependency order.
    ///
    /// If startup fails, the failed service is cleaned up and previously
    /// started services are stopped in reverse order.
    pub fn start_all(&mut self) -> Result<(), RuntimeError> {
        if self.started {
            return Ok(());
        }
        if self.services.is_empty() {
            return Err(RuntimeError::NoServicesRegistered);
        }
        if let Some((id, entry)) = self
            .services
            .iter()
            .find(|(_, entry)| entry.state != ServiceState::Registered)
        {
            return Err(RuntimeError::InvalidLifecycleOperation {
                service: id.clone(),
                state: entry.state,
            });
        }

        let order = self.startup_order()?;
        let mut started = Vec::new();

        for id in &order {
            let entry = self.services.get_mut(id).expect("startup order is registered");
            entry.state = ServiceState::Starting;
            if let Err(reason) = entry.service.start() {
                entry.state = ServiceState::Failed;
                let mut rollback_failures = Vec::new();
                if let Err(cleanup_error) = entry.service.stop() {
                    rollback_failures.push((id.clone(), cleanup_error));
                }
                for started_id in started.iter().rev() {
                    let rollback = self
                        .services
                        .get_mut(started_id)
                        .expect("started service exists");
                    rollback.state = ServiceState::Stopping;
                    match rollback.service.stop() {
                        Ok(()) => rollback.state = ServiceState::Stopped,
                        Err(error) => {
                            rollback.state = ServiceState::Failed;
                            rollback_failures.push((started_id.clone(), error));
                        }
                    }
                }
                self.sealed = true;
                return Err(RuntimeError::StartFailed {
                    service: id.clone(),
                    reason,
                    rollback_failures,
                });
            }
            entry.state = ServiceState::Ready;
            started.push(id.clone());
        }

        self.startup_order = order;
        self.started = true;
        Ok(())
    }

    /// Stops ready services in reverse dependency order.
    ///
    /// Every service receives a stop attempt even if another stop fails.
    /// Repeated shutdown calls are safe.
    pub fn stop_all(&mut self) -> Result<(), RuntimeError> {
        let mut failures = Vec::new();
        for id in self.startup_order.iter().rev() {
            let Some(entry) = self.services.get_mut(id) else {
                continue;
            };
            if entry.state != ServiceState::Ready {
                continue;
            }
            entry.state = ServiceState::Stopping;
            match entry.service.stop() {
                Ok(()) => entry.state = ServiceState::Stopped,
                Err(error) => {
                    entry.state = ServiceState::Failed;
                    failures.push((id.clone(), error));
                }
            }
        }

        self.started = false;
        self.sealed = true;
        self.startup_order.clear();
        if failures.is_empty() {
            Ok(())
        } else {
            Err(RuntimeError::ShutdownFailures(failures))
        }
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
