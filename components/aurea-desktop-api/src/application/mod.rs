// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — public application contract foundations
// Copyright (C) 2026 Alessandro Ceccarelli

//! Versioned, technology-independent contracts for applications integrating
//! with AureaOS. These types describe metadata and permission requests; they do
//! not themselves provide an IPC transport, permission broker or service daemon.

mod api_version;
mod capability;
mod manifest;
mod permission;
mod policy;
mod grant_store;
mod broker;
mod identity;
mod notification_guard;
mod window_guard;
mod capture_guard;
mod capture_worker_authorizer;

pub use api_version::{ApiVersion, CURRENT_API_VERSION};
pub use capability::{ApplicationCapability, PermissionGrant, PermissionScope};
pub use manifest::{ApplicationId, ApplicationManifest, ManifestError};
pub use permission::{
    AuthenticatedApplication, CapabilityRequest, CapabilityRequestError, PermissionBroker,
    PermissionBrokerError, PermissionDecision, PermissionGrantId, PermissionGrantRecord,
    MAX_PERMISSION_PURPOSE_BYTES,
};

pub use policy::{CapabilityPolicy, CapabilityRule, PolicyEvaluationError, PolicyOutcome};

pub use grant_store::{GrantRepository, GrantRepositoryError, InMemoryGrantRepository};

pub use broker::{
    ConsentDecision, GrantIdGenerator, PermissionBrokerService, PermissionClock,
    PermissionConsent,
};

pub use notification_guard::AuthorizedNotificationProvider;
pub use window_guard::AuthorizedWindowManagementProvider;
pub use capture_guard::AuthorizedCaptureProvider;
pub use capture_worker_authorizer::BrokerCaptureBatchAuthorizer;
pub use aurea_capture::{
    AudioCaptureMode, CaptureFrame, CaptureFrameInbox, CaptureFrameSubmitError,
    CaptureInboxError, CaptureKind, CapturePixelFormat, CaptureRequest, CaptureSessionId, CaptureSourceController,
    CaptureSourceError, CaptureTarget, CaptureTimestamp, DisplayId,
};

pub use identity::{
    AuthenticatedCallerResolver, BusCredentialProvider, BusPeerCredentials,
    IdentityResolutionError, InstalledApplicationIdentity, InstalledApplicationResolver,
    MAX_BUS_SENDER_BYTES,
};
