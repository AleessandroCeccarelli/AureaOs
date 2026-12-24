// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — AURORA Runtime
// Copyright (C) 2026 Alessandro Ceccarelli

//! Technology-neutral service composition and lifecycle runtime.
//!
//! The runtime owns registration, dependency validation, startup ordering,
//! readiness state and reverse-order shutdown. Domain behavior remains owned
//! by each registered service.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

/// Stable runtime identity for one registered service.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ServiceId(String);

impl ServiceId {
    /// Creates a service identity. Empty or whitespace-only IDs are rejected.
    pub fn new(value: impl Into<String>) -> Result<Self, RuntimeError> {
        let value = value.into();
        if value.trim().is_empty() || value.trim() != value {
            return Err(RuntimeError::InvalidServiceId);
        }
        Ok(Self(value))
    }

    /// Returns the canonical service identifier.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ServiceId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Observable lifecycle state of a registered service.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ServiceState {
    Registered,
    Starting,
    Ready,
    Stopping,
    Stopped,
    Failed,
}

/// Lifecycle operations implemented by an owning AURORA service.
pub trait ServiceLifecycle: Send + Sync + 'static {
    /// Acquires resources and makes the service contract available.
    fn start(&self) -> Result<(), String>;

    /// Stops new work and releases resources owned by the service.
    fn stop(&self) -> Result<(), String>;
}

/// A service registration and its dependency declarations.
pub struct ServiceRegistration {
    id: ServiceId,
    required: Vec<ServiceId>,
    optional: Vec<ServiceId>,
    service: Arc<dyn ServiceLifecycle>,
}

impl ServiceRegistration {
    /// Creates a registration with required and optional dependencies.
    pub fn new(
        id: ServiceId,
        required: Vec<ServiceId>,
        optional: Vec<ServiceId>,
        service: Arc<dyn ServiceLifecycle>,
    ) -> Self {
        Self { id, required, optional, service }
    }

    /// Returns this registration's identity.
    pub fn id(&self) -> &ServiceId {
        &self.id
    }
}

struct ServiceEntry {
    required: Vec<ServiceId>,
    optional: Vec<ServiceId>,
    service: Arc<dyn ServiceLifecycle>,
    state: ServiceState,
}

/// Errors detected while composing or operating the runtime.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RuntimeError {
    InvalidServiceId,
    NoServicesRegistered,
    DuplicateService(ServiceId),
    MissingRequiredDependency { service: ServiceId, dependency: ServiceId },
    DependencyCycle(Vec<ServiceId>),
    StartFailed {
        service: ServiceId,
        reason: String,
        rollback_failures: Vec<(ServiceId, String)>,
    },
    ShutdownFailures(Vec<(ServiceId, String)>),
    InvalidLifecycleOperation { service: ServiceId, state: ServiceState },
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidServiceId => formatter.write_str("service ID cannot be empty"),
            Self::NoServicesRegistered => formatter.write_str("runtime has no registered services"),
            Self::DuplicateService(id) => write!(formatter, "service '{id}' is registered twice"),
            Self::MissingRequiredDependency { service, dependency } => write!(
                formatter, "service '{service}' requires missing service '{dependency}'"
            ),
            Self::DependencyCycle(ids) => write!(
                formatter, "service dependency cycle: {}",
                ids.iter().map(ServiceId::as_str).collect::<Vec<_>>().join(" -> ")
            ),
            Self::StartFailed { service, reason, rollback_failures } => {
                write!(formatter, "service '{service}' failed to start: {reason}")?;
                if !rollback_failures.is_empty() {
                    write!(formatter, "; {} rollback operation(s) failed", rollback_failures.len())?;
                }
                Ok(())
            }
            Self::ShutdownFailures(failures) => {
                write!(formatter, "{} service(s) failed to stop", failures.len())
            }
            Self::InvalidLifecycleOperation { service, state } => {
                write!(formatter, "cannot change service '{service}' from state {state:?}")
            }
        }
    }
}

impl std::error::Error for RuntimeError {}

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
        self.services.insert(id, ServiceEntry {
            required: registration.required,
            optional: registration.optional,
            service: registration.service,
            state: ServiceState::Registered,
        });
        Ok(())
    }

    /// Validates dependencies and returns deterministic startup order.
    pub fn startup_order(&self) -> Result<Vec<ServiceId>, RuntimeError> {
        let mut indegree: BTreeMap<ServiceId, usize> = self.services.keys()
            .cloned().map(|id| (id, 0)).collect();
        let mut dependents: BTreeMap<ServiceId, BTreeSet<ServiceId>> = BTreeMap::new();

        for (id, entry) in &self.services {
            let mut dependencies = BTreeSet::new();
            for dependency in &entry.required {
                if !self.services.contains_key(dependency) {
                    return Err(RuntimeError::MissingRequiredDependency {
                        service: id.clone(), dependency: dependency.clone(),
                    });
                }
                if dependencies.insert(dependency.clone()) {
                    *indegree.get_mut(id).expect("registered service has indegree") += 1;
                    dependents.entry(dependency.clone()).or_default().insert(id.clone());
                }
            }
            for dependency in &entry.optional {
                if self.services.contains_key(dependency)
                    && dependency != id
                    && dependencies.insert(dependency.clone())
                {
                    *indegree.get_mut(id).expect("registered service has indegree") += 1;
                    dependents.entry(dependency.clone()).or_default().insert(id.clone());
                }
            }
        }

        let mut ready: BTreeSet<ServiceId> = indegree.iter()
            .filter_map(|(id, degree)| (*degree == 0).then_some(id.clone())).collect();
        let mut order = Vec::with_capacity(self.services.len());

        while let Some(id) = ready.pop_first() {
            order.push(id.clone());
            if let Some(children) = dependents.get(&id) {
                for child in children {
                    let degree = indegree.get_mut(child).expect("dependent is registered");
                    *degree -= 1;
                    if *degree == 0 {
                        ready.insert(child.clone());
                    }
                }
            }
        }

        if order.len() != self.services.len() {
            let cycle = indegree.into_iter()
                .filter_map(|(id, degree)| (degree > 0).then_some(id)).collect();
            return Err(RuntimeError::DependencyCycle(cycle));
        }
        Ok(order)
    }

    /// Starts every service in dependency order.
    ///
    /// If startup fails, already-started services are stopped in reverse order.
    pub fn start_all(&mut self) -> Result<(), RuntimeError> {
        if self.started {
            return Ok(());
        }
        if self.services.is_empty() {
            return Err(RuntimeError::NoServicesRegistered);
        }
        if let Some((id, entry)) = self.services.iter().find(|(_, entry)| entry.state != ServiceState::Registered) {
            return Err(RuntimeError::InvalidLifecycleOperation { service: id.clone(), state: entry.state });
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
                    let rollback = self.services.get_mut(started_id).expect("started service exists");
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
                    service: id.clone(), reason, rollback_failures,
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
            let Some(entry) = self.services.get_mut(id) else { continue };
            if entry.state != ServiceState::Ready { continue; }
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
        if failures.is_empty() { Ok(()) } else { Err(RuntimeError::ShutdownFailures(failures)) }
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
            && self.services.values().all(|entry| entry.state == ServiceState::Ready)
    }
}

#[cfg(test)]
#[path = "../tests/unit/runtime_tests.rs"]
mod tests;
