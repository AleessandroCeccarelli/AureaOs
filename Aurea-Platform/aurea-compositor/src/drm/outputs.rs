// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Initializes compositor outputs from the DRM backend.

use std::{collections::BTreeSet, error::Error, fmt};

use crate::{
    drm::{
        device::DrmDevice,
        discovery::{DrmDiscoveryError, discover_connected_outputs},
        output::{DrmOutputDescriptor, DrmOutputError},
    },
    output::{
        OutputId,
        manager::{OutputManager, OutputManagerError, OutputReconciliation},
    },
};

/// Errors produced while initializing DRM outputs.
#[derive(Debug)]
pub enum DrmOutputsError {
    Discovery(DrmDiscoveryError),
    Registration {
        output_id: OutputId,
        source: DrmOutputError,
    },
    Manager(OutputManagerError),
    PositionOverflow,
}

impl fmt::Display for DrmOutputsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Discovery(source) => {
                write!(formatter, "Failed to discover DRM outputs: {source}")
            }
            Self::Registration { output_id, source } => {
                write!(
                    formatter,
                    "Failed to prepare DRM output {output_id}: {source}"
                )
            }
            Self::Manager(source) => {
                write!(
                    formatter,
                    "Output manager failed to register DRM outputs: {source}"
                )
            }
            Self::PositionOverflow => formatter.write_str("DRM output layout position overflow"),
        }
    }
}

impl Error for DrmOutputsError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Discovery(source) => Some(source),
            Self::Registration { source, .. } => Some(source),
            Self::Manager(source) => Some(source),
            Self::PositionOverflow => None,
        }
    }
}

fn logical_output_width(output: &crate::output::DisplayOutput) -> Result<i32, DrmOutputsError> {
    crate::output::manager::geometry::logical_width(output).map_err(DrmOutputsError::Manager)
}

/// Calculates the first free horizontal position after all registered outputs.
///
/// Existing output positions are preserved. New outputs are placed to the
/// right of the rightmost registered output, regardless of which DRM device
/// owns that output.
fn next_output_position(manager: &OutputManager) -> Result<i32, DrmOutputsError> {
    manager
        .registry()
        .iter()
        .try_fold(0_i32, |rightmost, output| {
            let position = manager.layout().get(output.id()).unwrap_or_default();

            let width = logical_output_width(output)?;

            let right_edge = position
                .x()
                .checked_add(width)
                .ok_or(DrmOutputsError::PositionOverflow)?;

            Ok(rightmost.max(right_edge))
        })
}

/// Discovers connected DRM outputs and registers them in the output manager.
///
/// Output IDs are derived from the DRM device and connector identities.
/// Outputs are placed horizontally after all outputs already registered,
/// including outputs belonging to other DRM devices.
///
/// All descriptors, IDs, and positions are validated before the output
/// manager is mutated. Registration is performed atomically as a batch.
pub fn initialize_drm_outputs(
    device: &DrmDevice,
    manager: &mut OutputManager,
) -> Result<usize, DrmOutputsError> {
    initialize_drm_outputs_with_identity(device, manager).map(|(count, _)| count)
}

/// Initializes outputs and returns the physical identity evidence collected
/// from the same validated connector observations.
///
/// Keeping registration and evidence extraction on one discovery pass avoids
/// a second EDID read and ensures the server's identity registry is populated
/// during cold boot as well as hotplug.
pub fn initialize_drm_outputs_with_identity(
    device: &DrmDevice,
    manager: &mut OutputManager,
) -> Result<
    (
        usize,
        Vec<(
            OutputId,
            aurea_desktop_api::display::DisplayIdentityEvidence,
        )>,
    ),
    DrmOutputsError,
> {
    let descriptors = discover_connected_outputs(device).map_err(DrmOutputsError::Discovery)?;
    let identities = descriptors
        .iter()
        .filter_map(|descriptor| {
            super::identity::identity_evidence_for_output(descriptor)
                .map(|evidence| (descriptor.id(), evidence))
        })
        .collect();
    let count = register_drm_output_descriptors(descriptors, manager)?;
    Ok((count, identities))
}

/// Registers a previously discovered descriptor set atomically.
///
/// This is shared by initial setup and hotplug reconciliation so connector
/// information is queried only once per refresh.
pub fn register_drm_output_descriptors(
    descriptors: Vec<DrmOutputDescriptor>,
    manager: &mut OutputManager,
) -> Result<usize, DrmOutputsError> {
    let mut staged_outputs = Vec::with_capacity(descriptors.len());
    let mut staged_ids = BTreeSet::new();
    let mut next_x = next_output_position(manager)?;

    for descriptor in descriptors {
        let output_id = descriptor.id();

        if manager.registry().get(output_id).is_some() || !staged_ids.insert(output_id) {
            return Err(DrmOutputsError::Registration {
                output_id,
                source: DrmOutputError::DuplicateOutputId,
            });
        }

        let output = descriptor
            .into_display_output()
            .map_err(|source| DrmOutputsError::Registration { output_id, source })?;

        let width = logical_output_width(&output)?;

        staged_outputs.push((output, (next_x, 0)));

        next_x = next_x
            .checked_add(width)
            .ok_or(DrmOutputsError::PositionOverflow)?;
    }

    let output_count = staged_outputs.len();

    manager
        .register_batch(staged_outputs)
        .map_err(DrmOutputsError::Manager)?;

    Ok(output_count)
}

/// Reconciles a device's existing output IDs with its current connector set.
///
/// OutputManager preserves positions and user configuration for retained IDs.
pub fn reconcile_drm_outputs(
    device: &DrmDevice,
    manager: &mut OutputManager,
    owned_ids: &[OutputId],
) -> Result<OutputReconciliation, DrmOutputsError> {
    reconcile_drm_outputs_with_identity(device, manager, owned_ids).map(|(changes, _)| changes)
}

/// Reconciles outputs and returns physical identity evidence separately.
pub fn reconcile_drm_outputs_with_identity(
    device: &DrmDevice,
    manager: &mut OutputManager,
    owned_ids: &[OutputId],
) -> Result<
    (
        OutputReconciliation,
        Vec<(
            OutputId,
            aurea_desktop_api::display::DisplayIdentityEvidence,
        )>,
    ),
    DrmOutputsError,
> {
    let descriptors = discover_connected_outputs(device).map_err(DrmOutputsError::Discovery)?;
    let mut outputs = Vec::with_capacity(descriptors.len());
    let mut identities = Vec::new();
    for descriptor in descriptors {
        let output_id = descriptor.id();
        if let Some(evidence) = super::identity::identity_evidence_for_output(&descriptor) {
            identities.push((output_id, evidence));
        }
        outputs.push(
            descriptor
                .into_display_output()
                .map_err(|source| DrmOutputsError::Registration { output_id, source })?,
        );
    }
    let changes = manager
        .reconcile_outputs(owned_ids, outputs)
        .map_err(DrmOutputsError::Manager)?;
    Ok((changes, identities))
}
