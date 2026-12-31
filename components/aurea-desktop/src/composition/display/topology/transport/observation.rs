// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Immutable snapshot of the worker-wide kernel transport observation.

use aurea_kms::{
    SysfsTopologyScanError, ThunderboltSysfsTopology, TransportSysfsTopologyGraph,
    TransportTopologyUpdate, TypecSysfsTopology,
};

/// One worker-wide observation of the kernel's global display transports.
///
/// Type-C and Thunderbolt are bus-level topologies, not properties of an
/// individual DRM card. Their scan results therefore live beside the global
/// Display batch and retain errors instead of turning unavailable sysfs roots
/// into empty device inventories.
pub(crate) struct DisplayTransportTopologyObservation {
    /// Monotonic identity for this pair of global bus scans. It is a capture
    /// token, not a claim that sysfs reads were atomic with DRM discovery.
    pub(crate) revision: u64,
    pub(crate) typec: Result<TypecSysfsTopology, SysfsTopologyScanError>,
    pub(crate) thunderbolt: Result<ThunderboltSysfsTopology, SysfsTopologyScanError>,
    /// Conservative directory-hierarchy graph, available only when both
    /// global sysfs roots were successfully enumerated.
    pub(crate) hierarchy_graph: Option<TransportSysfsTopologyGraph>,
    /// Consecutive-observation lifecycle result, absent until both global
    /// transport roots have produced a graph that can establish a baseline.
    pub(crate) lifecycle_update: Option<TransportTopologyUpdate>,
}
