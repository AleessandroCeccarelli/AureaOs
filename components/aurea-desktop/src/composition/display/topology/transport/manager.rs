// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Worker-wide Type-C and Thunderbolt observation lifecycle.

use std::sync::atomic::{AtomicU64, Ordering};

use aurea_display::DisplayDeviceDiscoverySnapshot;
use aurea_kms::{
    TransportTopologyTracker, TransportTopologyTrackerError, build_transport_sysfs_topology_graph,
    scan_thunderbolt_sysfs_topology, scan_typec_sysfs_topology,
};

use super::{
    DisplayDrmTypecConnectorJoin, DisplayDrmUsb4PortJoin, DisplayTransportTopologyObservation,
    collect_drm_typec_connector_joins, extend_drm_typec_joins_to_usb4,
};

static NEXT_TRANSPORT_OBSERVATION_REVISION: AtomicU64 = AtomicU64::new(1);

/// Failure while collecting and tracking a global transport observation.
#[derive(Debug)]
pub(crate) enum DisplayTransportTopologyManagerError {
    RevisionExhausted,
    Tracker(TransportTopologyTrackerError),
}

/// One complete result of the worker-wide transport collection phase.
pub(crate) struct DisplayTransportTopologyBatch {
    pub(crate) observation: DisplayTransportTopologyObservation,
    pub(crate) drm_typec_connector_joins: Vec<DisplayDrmTypecConnectorJoin>,
    pub(crate) drm_usb4_port_joins: Vec<DisplayDrmUsb4PortJoin>,
}

/// Owns the lifecycle tracker for global Type-C and Thunderbolt observations.
pub(crate) struct DisplayTransportTopologyManager {
    tracker: TransportTopologyTracker,
}

impl DisplayTransportTopologyManager {
    pub(crate) fn new() -> Self {
        Self {
            tracker: TransportTopologyTracker::new(),
        }
    }

    /// Scans global transport domains once and correlates the result with the
    /// DRM connector snapshots supplied by the complete Display batch.
    pub(crate) fn observe(
        &mut self,
        snapshots: &[DisplayDeviceDiscoverySnapshot],
    ) -> Result<DisplayTransportTopologyBatch, DisplayTransportTopologyManagerError> {
        let revision = NEXT_TRANSPORT_OBSERVATION_REVISION
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |current| {
                current.checked_add(1)
            })
            .map_err(|_| DisplayTransportTopologyManagerError::RevisionExhausted)?;

        let typec = scan_typec_sysfs_topology();
        let thunderbolt = scan_thunderbolt_sysfs_topology();
        let hierarchy_graph =
            typec
                .as_ref()
                .ok()
                .zip(thunderbolt.as_ref().ok())
                .map(|(typec, thunderbolt)| {
                    build_transport_sysfs_topology_graph(revision, typec, thunderbolt)
                });
        let lifecycle_update = match (
            hierarchy_graph.as_ref(),
            typec.as_ref().ok(),
            thunderbolt.as_ref().ok(),
        ) {
            (Some(graph), Some(typec), Some(thunderbolt)) => Some(
                self.tracker
                    .observe(graph.clone(), typec.clone(), thunderbolt.clone())
                    .map_err(DisplayTransportTopologyManagerError::Tracker)?,
            ),
            _ => None,
        };

        let drm_typec_connector_joins =
            collect_drm_typec_connector_joins(snapshots, &typec, revision);
        let drm_usb4_port_joins = extend_drm_typec_joins_to_usb4(
            &drm_typec_connector_joins,
            hierarchy_graph.as_ref(),
            revision,
        );

        Ok(DisplayTransportTopologyBatch {
            observation: DisplayTransportTopologyObservation {
                revision,
                typec,
                thunderbolt,
                hierarchy_graph,
                lifecycle_update,
            },
            drm_typec_connector_joins,
            drm_usb4_port_joins,
        })
    }
}
