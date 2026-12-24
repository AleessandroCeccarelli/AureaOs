// SPDX-License-Identifier: GPL-3.0-or-later
//! Startup sequencing and rollback for registered services.

use std::collections::BTreeMap;

use crate::{RuntimeError, ServiceId, ServiceState};

use super::ServiceEntry;

/// Starts services in dependency order and rolls back on the first failure.
pub(super) fn start_all(
    services: &mut BTreeMap<ServiceId, ServiceEntry>,
    startup_order: &mut Vec<ServiceId>,
    started: &mut bool,
    sealed: &mut bool,
) -> Result<(), RuntimeError> {
    if *started {
        return Ok(());
    }
    if services.is_empty() {
        return Err(RuntimeError::NoServicesRegistered);
    }
    if let Some((id, entry)) = services
        .iter()
        .find(|(_, entry)| entry.state != ServiceState::Registered)
    {
        return Err(RuntimeError::InvalidLifecycleOperation {
            service: id.clone(),
            state: entry.state,
        });
    }

    let order = super::dependencies::startup_order(services)?;
    let mut completed = Vec::new();

    for id in &order {
        let entry = services.get_mut(id).expect("startup order is registered");
        entry.state = ServiceState::Starting;
        if let Err(reason) = entry.service.start() {
            entry.state = ServiceState::Failed;
            let mut rollback_failures = Vec::new();
            if let Err(error) = entry.service.stop() {
                rollback_failures.push((id.clone(), error));
            }
            rollback_started(services, &completed, &mut rollback_failures);
            *sealed = true;
            return Err(RuntimeError::StartFailed {
                service: id.clone(),
                reason,
                rollback_failures,
            });
        }
        entry.state = ServiceState::Ready;
        completed.push(id.clone());
    }

    *startup_order = order;
    *started = true;
    Ok(())
}

fn rollback_started(
    services: &mut BTreeMap<ServiceId, ServiceEntry>,
    completed: &[ServiceId],
    failures: &mut Vec<(ServiceId, String)>,
) {
    for id in completed.iter().rev() {
        let entry = services.get_mut(id).expect("started service exists");
        entry.state = ServiceState::Stopping;
        match entry.service.stop() {
            Ok(()) => entry.state = ServiceState::Stopped,
            Err(error) => {
                entry.state = ServiceState::Failed;
                failures.push((id.clone(), error));
            }
        }
    }
}
