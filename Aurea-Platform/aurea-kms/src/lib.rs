// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! AureaOS-owned KMS lifecycle contracts and deterministic state.
//!
//! This crate owns presentation sequencing and transaction policy. A separate
//! Linux adapter executes requests against the DRM UAPI. No compositor
//! framework or kernel resource handle is exposed here.

mod atomic;
mod device;
mod generation;
mod memory;
mod mode_selection;

mod events;

mod resources;

mod manager;
mod output_routes;
mod presentation;
mod routing;

mod transaction;

pub use atomic::{
    AureaAtomicRequest, DrmAtomicBuildError, DrmAtomicPropertyWrite, KmsAtomicRequestBindingError,
    KmsConnectorStateBinding, KmsCrtcStateBinding, KmsCrtcStateChange, KmsCrtcStateChangeError,
    KmsModesetBuildError, KmsModesetProperties, KmsPlaneStateBinding, KmsPlaneStateChange,
    KmsPlaneStateChangeError, KmsScanoutDisableBatchCompletion, KmsScanoutDisableBatchPlan,
    KmsScanoutDisableBuildError, KmsScanoutDisableCompletion, KmsScanoutDisableObjects,
    KmsScanoutDisablePlan, KmsScanoutDisableValidationError, ValidatedAtomicRequest,
    ValidatedScanoutDisableBatchRequest, ValidatedScanoutDisableRequest, build_atomic_request,
    build_modeset_writes, build_prepared_modeset_writes, build_scanout_disable_batch_plan,
    build_scanout_disable_batch_plan_for_crtcs, build_scanout_disable_plan,
    merge_atomic_property_writes, property_handle_from_id, property_write,
    scanout_disable_batch_crtcs, submit_atomic_request_with_token,
    submit_scanout_disable_batch_blocking, submit_scanout_disable_blocking, test_atomic_request,
    validate_atomic_request, validate_scanout_disable_batch_plan, validate_scanout_disable_plan,
};
pub use atomic::{KmsAtomicPropertyError, resolve_atomic_property};
pub use device::{
    DrmConnectorSysfsError, DrmConnectorSysfsPath, DrmDeviceLifecycle, DrmDeviceLifecycleError,
    DrmDevicePhase, DrmDeviceResource, LinuxDrmDevice, scan_connector_sysfs_path,
};
pub use events::{
    KmsEventDecodeError, KmsEventReadError, KmsKernelEvent, KmsMultiCrtcPageFlipProgress,
    KmsMultiCrtcPageFlipRouter, KmsMultiCrtcRouteError, KmsPendingSubmission, KmsSubmissionToken,
    KmsSubmissionTokenAllocator, KmsSubmissionTokenExhausted, KmsTokenPageFlipCompletion,
    KmsTokenPageFlipRouter, KmsTokenRouteError, create_event_source, decode_kernel_events,
    receive_kernel_events,
};
pub use generation::{KmsActiveOutputGeneration, KmsGenerationAuthority, KmsGenerationError};
pub use memory::{
    GbmDeviceManager, GbmDeviceManagerError, GbmScanoutCompatibility, KmsCpuFrame,
    KmsFrameUploadError, KmsFrameUploadManager, KmsFramebuffer, KmsFramebufferAllocationMetadata,
    KmsFramebufferDestroyError, KmsGbmScanoutFramebuffer, KmsModeBlob, KmsModeBlobDestroyError,
    KmsOwnedGbmScanoutFramebuffer, KmsOwnedPlanarFramebuffer, KmsPlanarFramebuffer,
    KmsScanoutFramebufferAllocator, KmsScanoutFramebufferError, KmsScanoutLayout,
    KmsScanoutModifier, KmsScanoutUsage, select_gbm_scanout_candidate,
};
pub use resources::{
    DrmConnectorEdidError, DrmConnectorPropertyCatalog, DrmConnectorRoutingObservation,
    DrmConnectorRoutingScanError, DrmConnectorScanoutState, DrmCrtcPropertyCatalog,
    DrmCrtcScanoutState, DrmEncoderRoutingObservation, DrmObjectKind, DrmObservedScanoutPlane,
    DrmObservedScanoutRoute, DrmPlaneCapabilityScanError, DrmPlaneFormatModifier,
    DrmPlaneFormatScanError, DrmPlaneFormatSupport, DrmPlaneModifierScanError,
    DrmPlaneModifierSupport, DrmPlanePropertyCatalog, DrmPlaneScanoutState, DrmPropertyDescriptor,
    DrmPropertyEnumValue, DrmPropertyLookupError, DrmPropertyObservation, DrmPropertyScanError,
    DrmPropertyValueType, DrmResourcePropertyCatalogError, DrmResourcePropertyCatalogs,
    DrmResourceScan, DrmResourceScanError, DrmScanoutStateScanError, DrmScanoutStateSnapshot,
    DrmScanoutTopologyError, DrmScanoutTopologyManager, DrmScanoutTopologySnapshot,
    DrmUnboundScanoutConnector, observe_property, observe_property_by_id, parse_in_formats_blob,
    scan_connector_edid_capabilities, scan_connector_edid_identity, scan_connector_routing,
    scan_connector_routing_with_crtcs, scan_connector_routing_with_resources,
    scan_object_properties, scan_physical_scanout_state, scan_physical_scanout_state_for_handles,
    scan_plane_capabilities, scan_plane_capabilities_for_handles,
    scan_plane_capabilities_for_handles_with_resources, scan_plane_formats, scan_plane_modifiers,
    scan_resource_property_catalogs, scan_resources, scan_resources_with_connector_handles,
};
pub use routing::{
    DrmPlaneType, KmsConnectorRouteAssignment, KmsConnectorRouteCandidate, KmsRouteAllocationError,
    PlaneScanoutCapabilities, ScanoutFormat, allocate_connector_routes, select_crtc,
    select_scanout_plane,
};

pub use manager::KmsManager;
pub use output_routes::{KmsOutputRoute, KmsOutputRouteError, KmsOutputRouteRegistry};
pub(crate) use presentation::KmsPresentationTargetRegistry;
pub use presentation::{
    KmsActivePresentationTargetGeneration, KmsDetachedPresentationTarget, KmsFrameBatchEntry,
    KmsPageFlipDispatch, KmsPresentationError, KmsPresentationTargetId,
    KmsValidatedScanoutDisableBatchLifecycle,
};
pub use presentation::{
    KmsFrameError, KmsFrameSubmission, KmsOutputLifecycle, KmsPresentation, KmsRetiredBuffer,
    frame_accepted_batch,
};
pub use transaction::{KmsModePhase, KmsModeTransaction, KmsTransactionError};

pub use mode_selection::{
    KmsNativeModeBlobCreateError, KmsNativeModeBlobGroupCreateError, KmsNativeModeSelectionError,
    KmsValidatedModeBlobGroup, create_validated_native_mode_blob, validate_native_mode_selection,
};
