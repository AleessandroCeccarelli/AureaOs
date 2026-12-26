// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! AureaOS-owned KMS lifecycle contracts and deterministic state.
//!
//! This crate owns presentation sequencing and transaction policy. A separate
//! Linux adapter executes requests against the DRM UAPI. No compositor
//! framework or kernel resource handle is exposed here.

mod atomic_properties;
mod device_lifecycle;
mod gbm;
mod generation;
mod linux_atomic;
mod linux_atomic_uapi;
mod linux_device;
mod linux_events;
mod linux_framebuffer;
mod linux_resources;
mod linux_sysfs;
mod linux_mode_blob;
mod output;
mod presentation;
mod output_routes;
mod routing;
mod page_flip;
mod transaction;
mod submission_token;

pub use atomic_properties::{KmsAtomicPropertyError, resolve_atomic_property};
pub use device_lifecycle::{
    DrmDeviceLifecycle, DrmDeviceLifecycleError, DrmDevicePhase, DrmDeviceResource,
};
pub use linux_atomic::{
    AureaAtomicRequest, DrmAtomicBuildError, DrmAtomicPropertyWrite, KmsModesetBuildError, KmsModesetProperties, ValidatedAtomicRequest,
    build_atomic_request, build_modeset_writes, commit_atomic_request, property_handle_from_id, property_write, test_atomic_request,
    validate_atomic_request,
};
pub use linux_atomic_uapi::submit_atomic_request_with_token;
pub use linux_device::LinuxDrmDevice;
pub use linux_sysfs::{DrmConnectorSysfsError, DrmConnectorSysfsPath, scan_connector_sysfs_path};
pub use gbm::{GbmDeviceManager, GbmDeviceManagerError};
pub use generation::{KmsActiveOutputGeneration, KmsGenerationAuthority, KmsGenerationError};
pub use linux_framebuffer::{KmsFramebuffer, KmsPlanarFramebuffer};
pub use linux_mode_blob::KmsModeBlob;
pub use linux_events::{KmsEventDecodeError, KmsKernelEvent, create_event_source, decode_kernel_events, receive_kernel_events};
pub use linux_resources::{
    DrmConnectorEdidError, DrmResourceScan, DrmConnectorRoutingObservation, DrmConnectorRoutingScanError, DrmEncoderRoutingObservation, DrmObjectKind, DrmPlaneCapabilityScanError, DrmPlaneFormatModifier, DrmPlaneFormatScanError, DrmPlaneFormatSupport, DrmPlaneModifierScanError, DrmPlaneModifierSupport, DrmPropertyDescriptor, DrmPropertyScanError, DrmResourceScanError,
    parse_in_formats_blob, scan_connector_edid_identity, scan_connector_routing, scan_connector_routing_with_crtcs, scan_object_properties, scan_plane_capabilities, scan_plane_formats, scan_plane_modifiers, scan_resources, scan_resources_with_connector_handles,
};
pub use routing::{allocate_connector_routes, select_crtc, select_scanout_plane, KmsConnectorRouteAssignment, KmsConnectorRouteCandidate, KmsRouteAllocationError, PlaneScanoutCapabilities, ScanoutFormat};
pub use page_flip::{KmsPageFlipCompletion, KmsPageFlipRouteError, KmsPageFlipRouter, KmsPendingSubmission, KmsTokenPageFlipCompletion, KmsTokenPageFlipRouter, KmsTokenRouteError};
pub use output_routes::{KmsOutputRoute, KmsOutputRouteError, KmsOutputRouteRegistry};
pub use presentation::{KmsPresentationCoordinator, KmsPresentationError};
pub use output::{
    KmsFrameError, KmsFrameSubmission, KmsOutputLifecycle, KmsPresentation,
    KmsRetiredBuffer,
};
pub use transaction::{KmsModePhase, KmsModeTransaction, KmsTransactionError};
pub use submission_token::{
    KmsSubmissionToken, KmsSubmissionTokenAllocator, KmsSubmissionTokenExhausted,
};
