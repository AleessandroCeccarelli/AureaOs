// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

use std::io;

use aurea_compositor::service::CompositorSourceControl;
use aurea_drm::DrmDeviceIdentity;

use super::state::DisplayWorkerLifecycleState;
use super::super::ownership::{DisplayDeviceOwnerRegistry, DisplayOwnerRegistryManager};
use super::super::owner::DisplayDeviceOwner;
use super::super::topology::DisplayTopologyOwner;
use super::super::super::session::SessionOwner;

/// Serializes per-device scanout retirement and owner shutdown for hotplug
/// and final worker teardown. All recovery state remains on the owner thread.
pub(crate) struct DisplayWorkerLifecycleManager;

impl DisplayWorkerLifecycleManager {
    pub(crate) fn teardown_owner<State: 'static>(
        identity: DrmDeviceIdentity,
        registry: &mut DisplayDeviceOwnerRegistry,
        topology: &mut DisplayTopologyOwner,
        state: &mut DisplayWorkerLifecycleState,
        control: &CompositorSourceControl<State>,
        session: &SessionOwner,
    ) -> io::Result<()> {
        {
            let owner = registry.get_mut(identity).ok_or_else(|| {
                io::Error::other(format!("Display owner {identity} is not registered"))
            })?;

            if let Some(outputs) = state.pending_retirement(identity).map(<[_]>::to_vec) {
                owner.retry_detached_scanout_outputs_retirement(
                    topology.registry_mut(),
                    &outputs,
                )?;
                state.complete_retirement(identity);
            } else {
                let published = topology.outputs_for_device(identity);
                if !published.is_empty() {
                    let outputs = published
                        .iter()
                        .map(|output| (output.id(), output.generation()))
                        .collect::<Vec<_>>();
                    let validated = owner.prepare_published_scanout_disable_batch(
                        topology.registry(),
                        &outputs,
                    )?;
                    let detached = owner.disable_outputs_scanout_batch(
                        topology.registry(),
                        &outputs,
                        validated,
                    )?;
                    // Record the detach obligation before resource retirement.
                    // If retirement fails, the next pass cannot replay KMS disable.
                    state.retain_retirement(identity, outputs);
                    owner.retire_detached_scanout_outputs(
                        topology.registry_mut(),
                        detached,
                    )?;
                    state.complete_retirement(identity);
                }
            }

            let remaining = topology.outputs_for_device(identity);
            if !remaining.is_empty() {
                return Err(io::Error::other(format!(
                    "refusing Display owner shutdown for {identity} while {} logical output(s) remain published",
                    remaining.len()
                )));
            }
            owner.shutdown(control, session)?;
        }

        DisplayOwnerRegistryManager::release_closed(registry, identity)
            .ok_or_else(|| io::Error::other(format!(
                "Display owner {identity} completed shutdown but could not be released"
            )))?;
        state.complete_teardown(identity);
        Ok(())
    }

    /// Attempts every owner in reverse admission order. Failures are retained
    /// independently; one device failure does not erase another device's
    /// successful shutdown or pending retirement state.
    pub(crate) fn teardown_all<State: 'static>(
        registry: &mut DisplayDeviceOwnerRegistry,
        topology: &mut DisplayTopologyOwner,
        state: &mut DisplayWorkerLifecycleState,
        control: &CompositorSourceControl<State>,
        session: &SessionOwner,
    ) -> Vec<(DrmDeviceIdentity, String)> {
        let order = registry.shutdown_order();
        let mut failures = Vec::new();
        for identity in order {
            state.request_teardown(identity);
            if let Err(error) = Self::teardown_owner(
                identity, registry, topology, state, control, session,
            ) {
                failures.push((identity, error.to_string()));
            }
        }
        failures
    }

    pub(crate) fn teardown_error(
        failures: &[(DrmDeviceIdentity, String)],
    ) -> io::Error {
        io::Error::other(
            failures
                .iter()
                .map(|(identity, error)| format!("{identity}: {error}"))
                .collect::<Vec<_>>()
                .join("; "),
        )
    }

    pub(crate) fn owner_identity(owner: &DisplayDeviceOwner) -> DrmDeviceIdentity {
        owner.identity()
    }
}
