// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — public application contract foundations
// Copyright (C) 2026 Alessandro Ceccarelli

//! Versioned, technology-independent contracts for applications integrating
//! with AureaOS. These types describe metadata and permission requests; they do
//! not themselves provide an IPC transport, permission broker or service daemon.

mod api_version;
mod broker;
mod capability;
mod capture_guard;
mod capture_worker_authorizer;
mod context;
mod grant_store;
mod identity;
mod manifest;
mod notification_guard;
mod permission;
mod policy;
pub mod wire;
mod window_guard;

pub use api_version::{ApiVersion, CURRENT_API_VERSION};
pub use capability::{ApplicationCapability, PermissionGrant, PermissionScope};
pub use context::{ApplicationContext, ApplicationServices};
pub use manifest::{ApplicationId, ApplicationManifest, ManifestError};
pub use permission::{
    AuthenticatedApplication, CapabilityRequest, CapabilityRequestError,
    MAX_PERMISSION_PURPOSE_BYTES, PermissionBroker, PermissionBrokerAdministration,
    PermissionBrokerError, PermissionDecision, PermissionGrantId, PermissionGrantRecord,
};

pub use wire::{
    capability_from_wire_id, capability_wire_id, permission_decision_from_wire_id,
    permission_decision_wire_id, permission_scope_from_wire_id, permission_scope_wire_id,
};

pub use policy::{
    AUREAOS_CAPABILITY_POLICY, CapabilityPolicy, CapabilityRule, PolicyEvaluationError,
    PolicyOutcome,
};

pub use grant_store::{GrantRepository, GrantRepositoryError, InMemoryGrantRepository};

pub use broker::{
    ConsentDecision, GrantIdGenerator, PermissionBrokerService, PermissionClock, PermissionConsent,
};

pub use aurea_capture::{
    AudioCaptureMode, CaptureFrame, CaptureFrameInbox, CaptureFrameSubmitError, CaptureInboxError,
    CaptureKind, CapturePixelFormat, CaptureRequest, CaptureSessionId, CaptureSourceController,
    CaptureSourceError, CaptureTarget, CaptureTimestamp, DisplayId,
};
pub use capture_guard::AuthorizedCaptureProvider;
pub use capture_worker_authorizer::BrokerCaptureBatchAuthorizer;
pub use notification_guard::AuthorizedNotificationProvider;
pub use window_guard::AuthorizedWindowManagementProvider;

pub use identity::{
    AuthenticatedCallerResolver, AuthenticatedUnixCallerResolver, BusCredentialProvider,
    BusPeerCredentials, IdentityResolutionError, InstalledApplicationIdentity,
    InstalledApplicationResolver, InstalledUnixApplicationResolver, MAX_BUS_SENDER_BYTES,
    UnixPeerCredentials, UnixPeerSessionProvider,
};
