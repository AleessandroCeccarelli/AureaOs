// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session-owned DRM device identity, discovery paths and lifecycle.

mod descriptor;
mod lifecycle;
mod sysfs;
mod sysfs_topology;
mod transport_topology;

pub use descriptor::LinuxDrmDevice;
pub use lifecycle::{
    DrmDeviceLifecycle, DrmDeviceLifecycleError, DrmDevicePhase, DrmDeviceResource,
};
pub use sysfs::{DrmConnectorSysfsError, DrmConnectorSysfsPath, scan_connector_sysfs_path};
pub use sysfs_topology::{
    SysfsAttributeObservation, SysfsNestedEntryObservation, SysfsNestedScanDiagnostic,
    SysfsTopologyRootState, SysfsTopologyScanError, ThunderboltSysfsEntry,
    ThunderboltSysfsTopology, TypecSysfsEntry, TypecSysfsTopology, scan_thunderbolt_sysfs_topology,
    scan_typec_sysfs_topology,
};

pub use transport_topology::{
    ThunderboltAuthorizationObservation, ThunderboltAuthorizationState,
    ThunderboltDomainSecurityMode, ThunderboltDomainSecurityObservation,
    ThunderboltLinkSpeedObservation, ThunderboltSysfsNodeClassification, ThunderboltSysfsNodeRole,
    ThunderboltSysfsRoleEvidence, TransportSysfsDomain, TransportSysfsTopologyGraph,
    TransportTopologyDeltaAvailability, TransportTopologyDiagnostic, TransportTopologyDomainDelta,
    TransportTopologyGraphDelta, TransportTopologyNodeKey, TransportTopologyNodeRef,
    TransportTopologyRelation, TransportTopologyRelationKey, TransportTopologyRelationKind,
    TransportTopologyRelationProvenance, TransportTopologyTracker, TransportTopologyTrackerError,
    TransportTopologyUpdate, TypecAlternateModeActivation, TypecAlternateModeStateObservation,
    TypecDisplayPortConfiguration, TypecDisplayPortConfigurationObservation,
    TypecDisplayPortHpdObservation, TypecDisplayPortHpdState, TypecDisplayPortIrqHpdObservation,
    TypecDisplayPortPinAssignmentObservation, TypecSysfsNodeClassification, TypecSysfsNodeRole,
    TypecSysfsRoleEvidence, Usb4PortLinkMode, Usb4PortLinkObservation, Usb4PortOfflineObservation,
    Usb4PortOfflineState, build_transport_sysfs_topology_graph,
    diff_transport_sysfs_topology_graphs,
};
