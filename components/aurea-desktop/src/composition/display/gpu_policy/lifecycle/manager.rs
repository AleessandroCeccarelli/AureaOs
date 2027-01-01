// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_drm::DrmDeviceIdentity;

use super::super::transport_evidence::{DisplayGpuThunderboltEvidence, DisplayGpuThunderboltState};
use super::state::{DisplayGpuTransportLifecycleEntry, DisplayGpuTransportLifecycleState};

/// Change in observed GPU transport evidence. These are observations only:
/// callers must resolve policy separately before changing an active owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DisplayGpuTransportLifecycleChange {
    FirstObserved {
        identity: DrmDeviceIdentity,
        state: DisplayGpuThunderboltState,
        revision: Option<u64>,
    },
    StateChanged {
        identity: DrmDeviceIdentity,
        previous: DisplayGpuThunderboltState,
        current: DisplayGpuThunderboltState,
        revision: Option<u64>,
    },
    RevisionChanged {
        identity: DrmDeviceIdentity,
        state: DisplayGpuThunderboltState,
        previous: Option<u64>,
        current: Option<u64>,
    },
    RemovedFromInventory {
        identity: DrmDeviceIdentity,
    },
}

/// Rejects an evidence batch that is duplicated, stale, or internally
/// inconsistent with an already accepted transport revision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DisplayGpuTransportLifecycleError {
    DuplicateIdentity(DrmDeviceIdentity),
    StaleRevision {
        identity: DrmDeviceIdentity,
        previous: u64,
        received: u64,
    },
    ConflictingSnapshot {
        identity: DrmDeviceIdentity,
        revision: u64,
    },
}

/// Applies one complete inventory-bound evidence set atomically. Validation
/// runs before state mutation, so a stale member cannot partially advance the
/// worker cache or manufacture removal events for the other devices.
pub(crate) struct DisplayGpuTransportLifecycleManager;

impl DisplayGpuTransportLifecycleManager {
    pub(crate) fn observe(
        state: &mut DisplayGpuTransportLifecycleState,
        evidence: &[DisplayGpuThunderboltEvidence],
    ) -> Result<Vec<DisplayGpuTransportLifecycleChange>, DisplayGpuTransportLifecycleError> {
        let mut identities = Vec::with_capacity(evidence.len());
        for item in evidence {
            let identity = item.identity();
            if identities.contains(&identity) {
                return Err(DisplayGpuTransportLifecycleError::DuplicateIdentity(
                    identity,
                ));
            }
            identities.push(identity);

            let Some(previous) = state
                .entries()
                .iter()
                .find(|entry| entry.identity() == identity)
                .copied()
            else {
                continue;
            };
            let (Some(previous_revision), Some(current_revision)) =
                (previous.transport_revision(), item.transport_revision())
            else {
                continue;
            };
            if current_revision < previous_revision {
                return Err(DisplayGpuTransportLifecycleError::StaleRevision {
                    identity,
                    previous: previous_revision,
                    received: current_revision,
                });
            }
            // NoPciPath and TransportUnavailable are indeterminate joins,
            // not authoritative states from the retained transport revision.
            // A later usable observation at that same revision may therefore
            // legitimately establish the state without contradicting it.
            let previous_is_indeterminate = matches!(
                previous.state(),
                DisplayGpuThunderboltState::NoPciPath
                    | DisplayGpuThunderboltState::TransportUnavailable
            );
            if current_revision == previous_revision
                && previous.state() != item.state()
                && !previous_is_indeterminate
            {
                return Err(DisplayGpuTransportLifecycleError::ConflictingSnapshot {
                    identity,
                    revision: current_revision,
                });
            }
        }

        let mut next = Vec::with_capacity(evidence.len());
        let mut changes = Vec::new();

        for item in evidence {
            let identity = item.identity();
            let current_state = item.state();
            let current_revision = item.transport_revision();
            let previous = state
                .entries()
                .iter()
                .find(|entry| entry.identity() == identity)
                .copied();

            match previous {
                None => changes.push(DisplayGpuTransportLifecycleChange::FirstObserved {
                    identity,
                    state: current_state,
                    revision: current_revision,
                }),
                Some(previous) if previous.state() != current_state => {
                    changes.push(DisplayGpuTransportLifecycleChange::StateChanged {
                        identity,
                        previous: previous.state(),
                        current: current_state,
                        revision: current_revision,
                    });
                }
                Some(previous) if previous.transport_revision() != current_revision => {
                    changes.push(DisplayGpuTransportLifecycleChange::RevisionChanged {
                        identity,
                        state: current_state,
                        previous: previous.transport_revision(),
                        current: current_revision,
                    });
                }
                Some(_) => {}
            }

            // An unavailable transport scan has no comparable revision.
            // Preserve the last accepted revision so a later stale snapshot
            // cannot be mistaken for a fresh baseline.
            let last_accepted_revision =
                current_revision.or_else(|| previous.and_then(|entry| entry.transport_revision()));
            next.push(DisplayGpuTransportLifecycleEntry {
                identity,
                state: current_state,
                transport_revision: last_accepted_revision,
            });
        }

        for previous in state.entries() {
            if !identities.contains(&previous.identity()) {
                changes.push(DisplayGpuTransportLifecycleChange::RemovedFromInventory {
                    identity: previous.identity(),
                });
            }
        }

        state.replace(next);
        Ok(changes)
    }
}
