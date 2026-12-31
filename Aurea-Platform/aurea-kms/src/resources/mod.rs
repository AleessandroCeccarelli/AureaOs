// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Read-only DRM discovery, property inspection and scanout capability inventory.

mod discovery;
mod plane;
mod property_catalog;
mod properties;
mod property_semantics;
mod routing;
mod scanout_state;
mod scanout_topology;

pub use discovery::{
    DrmResourceScan, DrmResourceScanError, scan_resources, scan_resources_with_connector_handles,
};
pub use plane::{
    DrmPlaneCapabilityScanError, DrmPlaneFormatModifier, DrmPlaneFormatScanError,
    DrmPlaneFormatSupport, DrmPlaneModifierScanError, DrmPlaneModifierSupport,
    parse_in_formats_blob, scan_plane_capabilities, scan_plane_capabilities_for_handles,
    scan_plane_capabilities_for_handles_with_resources, scan_plane_formats, scan_plane_modifiers,
};
pub use property_catalog::{
    DrmConnectorPropertyCatalog, DrmCrtcPropertyCatalog, DrmPlanePropertyCatalog,
    DrmResourcePropertyCatalogError, DrmResourcePropertyCatalogs,
    scan_resource_property_catalogs,
};
pub use properties::{
    DrmConnectorEdidError, DrmConnectorEdidObservation, DrmObjectKind, DrmPropertyDescriptor, DrmPropertyEnumValue,
    DrmPropertyScanError, DrmPropertyValueType,
    scan_connector_edid_capabilities, scan_connector_edid_identity, scan_connector_edid_observation, scan_object_properties,
};
pub use property_semantics::{
    DrmPropertyLookupError, DrmPropertyObservation, observe_property, observe_property_by_id,
};
pub use routing::{
    DrmConnectorRoutingObservation, DrmConnectorRoutingScanError, DrmEncoderRoutingObservation,
    scan_connector_routing, scan_connector_routing_with_crtcs,
    scan_connector_routing_with_resources,
};
pub use scanout_state::{
    DrmConnectorScanoutState, DrmCrtcScanoutState, DrmPlaneScanoutState, DrmScanoutStateScanError,
    DrmScanoutStateSnapshot, scan_physical_scanout_state,
    scan_physical_scanout_state_for_handles,
};

pub use scanout_topology::{
    DrmObservedScanoutRoute, DrmScanoutTopologyError, DrmScanoutTopologyManager,
    DrmScanoutTopologySnapshot, DrmUnboundScanoutConnector,
};
