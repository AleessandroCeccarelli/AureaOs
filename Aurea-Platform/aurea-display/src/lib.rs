// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native Display domain ownership.
//!
//! Display owns logical output identity, physical identity evidence and the KMS
//! generation authority. One shared output registry spans all managed DRM
//! devices, so physical identity resolution detects duplicates across GPUs.
//! DRM inventory remains data-only; EDID parsing and connector-path discovery
//! are supplied by the platform discovery path and are not repeated here.
//! This crate does not open device nodes, acquire session descriptors, submit
//! KMS requests or render frames.

mod active_mode;
mod detached_output;
mod detached_target;
mod device;
mod discovery;
mod framebuffer_registry;
mod mode_catalog;
mod output;
mod preferences;
mod published_resources;
mod scanout_group_identity;
mod scanout_group_registry;
mod scanout_group_transition;
mod scanout_groups;
mod scanout_membership;
mod topology;
mod transition;
mod transition_resources;
mod transition_slot;

pub use active_mode::{
    DisplayActiveMode, DisplayActiveModeOwner, DisplayActiveModeOwnerError,
    DisplayModeRetirementError,
};
pub use aurea_kms::KmsPresentationTargetId;

pub use device::{
    DisplayDeviceError, DisplayDeviceRuntime, DisplayDeviceState, DisplayRetiredOutput,
    DisplayScanoutDetachEvidence, DisplayScanoutDetachedOutput,
};
pub use discovery::{
    DisplayConnectorDiscovery, DisplayDeviceDiscoveryError, DisplayDeviceDiscoverySnapshot,
    discover_display_device,
};
pub use framebuffer_registry::{
    DisplayFramebufferRecord, DisplayFramebufferRegistry, DisplayFramebufferRegistryError,
    DisplayFramebufferRetirementError, DisplayOwnedScanoutFramebufferEvidence,
    DisplayScanoutFramebufferObservation, DisplayScanoutFramebufferObservationError,
    DisplayScanoutFramebufferObservationManager, DisplayUnownedScanoutFramebufferObservation,
};
pub use mode_catalog::{
    DisplayBoundNativeMode, DisplayModeCatalogError, DisplayModeCatalogIdentity,
    DisplayNativeModeCatalog,
};
pub use preferences::{
    DisplayPreferenceApplicationCoordinator, DisplayPreferenceApplicationError,
    DisplayPreferenceApplicationPlan, DisplayPreferenceCommitError,
    DisplayPreferenceApplicationPlanner,
    DisplayMonitorPreference, DisplayPhysicalUnitKey, DisplayPreferenceIdentity,
    DisplayPreferencesError, DisplayPreferencesManager, DisplayPreferencesSnapshot,
    DisplayPreferenceResolution, DisplayPreferenceResolutionState, DisplayPreferenceResolver,
    DisplayConnectorPreferenceResolution, DisplayConnectorPreferenceResolutionState,
    PersistedDisplayMode, PersistedRefreshPolicy,
    DisplayPersistentCloneGroup, DisplayPersistentLayout,
    DisplayPersistentCloneGroupResolution, DisplayPersistentCloneGroupState,
    DisplayPersistentLayoutResolution, DisplayPersistentLayoutResolver,
    DisplayPersistentUnitResolution, DisplayPersistentUnitState,
};
pub use output::{
    DisplayOutput, DisplayOutputError, DisplayOutputId, DisplayOutputIdAllocator,
    DisplayOutputRegistration, DisplayOutputRegistry, DisplayOutputRoute,
    DisplayPreparedOutputBatch,
};
pub use scanout_group_identity::{DisplayScanoutGroupIdentity, DisplayScanoutGroupIdentityError};
pub use scanout_group_registry::{
    DisplayScanoutGroupMembershipReplacement, DisplayScanoutGroupRegistry,
    DisplayScanoutGroupRegistryBatchError, DisplayScanoutGroupRegistryError,
    DisplayScanoutGroupRegistryPreparedBatch,
};
pub use scanout_group_transition::{
    DisplayScanoutGroupDelta, DisplayScanoutGroupTransition, DisplayScanoutGroupTransitionError,
};
pub use scanout_groups::{
    DisplayScanoutMemberChange, DisplayTargetScanoutGroup, DisplayTargetScanoutGroupError,
    DisplayTargetScanoutMember,
};
pub use scanout_membership::{
    DisplayScanoutGroupMember, DisplayScanoutGroupMembership, DisplayScanoutGroupMembershipError,
};

pub use published_resources::{
    DisplayPublishedScanoutGroupRecovery, DisplayPublishedScanoutGroupRecoveryError,
    DisplayPublishedScanoutGroupCommitError, DisplayPublishedScanoutGroupCommitFailure,
    commit_published_scanout_groups,
    DisplayPublishedScanoutGroupTransactionError,
    DisplayPublishedScanoutGroupStaging, DisplayPublishedScanoutGroupStagingError,
    DisplayPublishedScanoutGroupStagingFailure, DisplayStagedPublishedScanoutGroup,
    DisplayPublishedResourceCommitError, DisplayPublishedResourceCommitFailure,
    DisplayPublishedResourcePreflight, DisplayPublishedResourcePreflightError,
    DisplayPublishedResourceRoute, DisplayPublishedResourceStaging,
    DisplayPublishedResourceStagingError, DisplayPublishedResourceStagingFailure,
    DisplayPublishedResourceRecovery, DisplayPublishedResourceRecoveryError,
    DisplayPublishedResourceTransactionError, DisplayStagedPublishedRoute,
    commit_published_resources,
};

pub use topology::{
    DisplayConnectorObservation, DisplayDeviceKmsAllocation, DisplayDeviceResourceObservation,
    DisplayKmsRouteObservation, DisplayTopologyError, DisplayTopologyInput,
    DisplayTopologyObservation, DisplayTopologyPlan, MissingDisplayOutput, NewDisplayOutput,
    RetainedDisplayOutput, UnresolvedDisplayConnector,
};

pub use transition_resources::{
    DisplayNativeRoutePreparationError, DisplayPreparedKmsFramebuffer,
    DisplayPreparedKmsRouteError, DisplayPreparedKmsRouteResources,
    DisplayPhysicalScanoutGroupBatchBindingError, DisplayPhysicalScanoutGroupBindingError,
    DisplayPhysicalScanoutGroupManager, DisplayPhysicalScanoutGroupSetPreparationFailure,
    DisplayPreparedPhysicalScanoutGroup, DisplayPreparedPhysicalScanoutGroupError,
    DisplayPreparedKmsScanoutGroup, DisplayPreparedKmsScanoutGroupError,
    DisplayPreparedKmsScanoutGroupSet, DisplayPreparedKmsScanoutGroupSetError,
    DisplayPreparedKmsScanoutTransition, DisplayPreparedKmsScanoutTransitionError,
    DisplayPreparedOutputResource,
    DisplayPreparedResources, DisplayPreparedResourcesError,
};

pub use transition::{
    AddDisplayRoute, DisplayRouteTransitionError, DisplayRouteTransitionPlan, DisplayTargetRoute,
    ReconfigureDisplayRoute, UnchangedDisplayRoute,
};

pub use transition_slot::{
    DisplayTransitionIdentity, DisplayTransitionRecord, DisplayTransitionSlot,
    DisplayTransitionSlotError, DisplayTransitionState,
};
