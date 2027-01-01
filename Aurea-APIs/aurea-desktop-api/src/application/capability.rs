// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — application capability and permission vocabulary
// Copyright (C) 2026 Alessandro Ceccarelli

/// A named system capability an application may request.
///
/// Declaring a capability does not grant it. A trusted system broker must
/// authenticate the application, obtain user consent where required, enforce
/// policy and authorize every operation at the IPC boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ApplicationCapability {
    Notifications,
    AppearanceRead,
    AppearanceControl,
    /// Read system-owned font catalog metadata and immutable face resources.
    FontCatalogRead,
    WindowManagement,
    WorkspaceRead,
    FileRead,
    FileWrite,
    NetworkClient,
    AudioPlayback,
    AudioCapture,
    MicrophoneCapture,
    Camera,
    ScreenCapture,
    CredentialBroker,
    DeviceInformation,
    /// Submit bounded file-inspection requests to Aurea Shield.
    ///
    /// Does not grant arbitrary file access, execution approval, quarantine,
    /// remediation or access to the private ClamAV service/database. The
    /// trusted broker still validates the selected file descriptor and
    /// re-authorizes every request.
    SecurityScan,
    /// Submit bounded inference requests to the system Aurea Intelligence service.
    /// Does not grant access to screen, microphone, files or system controls.
    AiInference,
    /// Allow a request to be sent to a configured remote AI provider.
    /// Separate from inference so local processing can remain available without it.
    AiRemoteProcessing,
    /// Allow this app to publish typed actions for Aurea Intelligence discovery.
    AiActionProvider,
    /// Read the current shared clipboard selection.
    ClipboardRead,
    /// Publish content to the shared system clipboard.
    ClipboardWrite,
    /// Read retained clipboard history entries and representations.
    ClipboardHistoryRead,
    /// Clear retained clipboard history without changing the live selection.
    ClipboardHistoryClear,
}

/// Lifetime requested for a user-approved permission grant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PermissionScope {
    Session,
    Persistent,
}

/// A capability grant issued by the trusted permission broker.
///
/// This is a contract value, not a credential and not proof that a grant is
/// currently valid. The broker remains authoritative for every operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PermissionGrant {
    pub capability: ApplicationCapability,
    pub scope: PermissionScope,
}

impl ApplicationCapability {
    /// Complete capability vocabulary. Every canonical system policy must
    /// assign exactly one rule to every entry in this list.
    pub const ALL: &'static [Self] = &[
        Self::Notifications,
        Self::AppearanceRead,
        Self::AppearanceControl,
        Self::FontCatalogRead,
        Self::WindowManagement,
        Self::WorkspaceRead,
        Self::FileRead,
        Self::FileWrite,
        Self::NetworkClient,
        Self::AudioPlayback,
        Self::AudioCapture,
        Self::MicrophoneCapture,
        Self::Camera,
        Self::ScreenCapture,
        Self::CredentialBroker,
        Self::DeviceInformation,
        Self::SecurityScan,
        Self::AiInference,
        Self::AiRemoteProcessing,
        Self::AiActionProvider,
        Self::ClipboardRead,
        Self::ClipboardWrite,
        Self::ClipboardHistoryRead,
        Self::ClipboardHistoryClear,
    ];
}
