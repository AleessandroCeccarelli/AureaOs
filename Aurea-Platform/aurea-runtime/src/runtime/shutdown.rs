// SPDX-License-Identifier: GPL-3.0-or-later
//! Reverse-order shutdown and best-effort cleanup.

use std::collections::BTreeMap;

use crate::{RuntimeError, ServiceId, ServiceState};

use super::ServiceEntry;

/// Stops every ready service in reverse dependency order.
pub(super) fn stop_all(
    services: &mut BTreeMap<ServiceId, ServiceEntry>,
    startup_order: &mut Vec<ServiceId>,
    started: &mut bool,
    sealed: &mut bool,
) -> Result<(), RuntimeError> {
    let mut failures = Vec::new();
    for id in startup_order.iter().rev() {
        let Some(entry) = services.get_mut(id) else {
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

    *started = false;
    *sealed = true;
    startup_order.clear();

    if failures.is_empty() {
        Ok(())
    } else {
        Err(RuntimeError::ShutdownFailures(failures))
    }
}
