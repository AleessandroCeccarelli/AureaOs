// SPDX-License-Identifier: GPL-3.0-or-later
//! Typed errors emitted by AURORA runtime composition and lifecycle.

use std::fmt;

use crate::{ServiceId, ServiceState};

/// Errors detected while composing or operating the runtime.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RuntimeError {
    InvalidServiceId,
    NoServicesRegistered,
    DuplicateService(ServiceId),
    MissingRequiredDependency {
        service: ServiceId,
        dependency: ServiceId,
    },
    DependencyCycle(Vec<ServiceId>),
    StartFailed {
        service: ServiceId,
        reason: String,
        rollback_failures: Vec<(ServiceId, String)>,
    },
    ShutdownFailures(Vec<(ServiceId, String)>),
    InvalidLifecycleOperation {
        service: ServiceId,
        state: ServiceState,
    },
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidServiceId => formatter.write_str("service ID cannot be empty"),
            Self::NoServicesRegistered => formatter.write_str("runtime has no registered services"),
            Self::DuplicateService(id) => write!(formatter, "service '{id}' is registered twice"),
            Self::MissingRequiredDependency {
                service,
                dependency,
            } => write!(
                formatter,
                "service '{service}' requires missing service '{dependency}'"
            ),
            Self::DependencyCycle(ids) => write!(
                formatter,
                "service dependency cycle: {}",
                ids.iter()
                    .map(ServiceId::as_str)
                    .collect::<Vec<_>>()
                    .join(" -> ")
            ),
            Self::StartFailed {
                service,
                reason,
                rollback_failures,
            } => {
                write!(formatter, "service '{service}' failed to start: {reason}")?;
                if !rollback_failures.is_empty() {
                    write!(
                        formatter,
                        "; {} rollback operation(s) failed",
                        rollback_failures.len()
                    )?;
                }
                Ok(())
            }
            Self::ShutdownFailures(failures) => {
                write!(formatter, "{} service(s) failed to stop", failures.len())
            }
            Self::InvalidLifecycleOperation { service, state } => {
                write!(
                    formatter,
                    "cannot change service '{service}' from state {state:?}"
                )
            }
        }
    }
}

impl std::error::Error for RuntimeError {}
