// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — application permission wire identifiers
// Copyright (C) 2027 Alessandro Ceccarelli

//! Canonical, versioned string identifiers for permission D-Bus adapters.
//!
//! These mappings are protocol identifiers, not localized labels. Adapters
//! must reject unknown values rather than guessing or accepting aliases.

use super::{ApplicationCapability, PermissionDecision, PermissionScope};

/// Stable wire identifier for one application capability.
pub const fn capability_wire_id(capability: ApplicationCapability) -> &'static str {
    match capability {
        ApplicationCapability::Notifications => "notifications",
        ApplicationCapability::AppearanceRead => "appearance_read",
        ApplicationCapability::AppearanceControl => "appearance_control",
        ApplicationCapability::FontCatalogRead => "font_catalog_read",
        ApplicationCapability::WindowManagement => "window_management",
        ApplicationCapability::WorkspaceRead => "workspace_read",
        ApplicationCapability::FileRead => "file_read",
        ApplicationCapability::FileWrite => "file_write",
        ApplicationCapability::NetworkClient => "network_client",
        ApplicationCapability::AudioPlayback => "audio_playback",
        ApplicationCapability::AudioCapture => "audio_capture",
        ApplicationCapability::MicrophoneCapture => "microphone_capture",
        ApplicationCapability::Camera => "camera",
        ApplicationCapability::ScreenCapture => "screen_capture",
        ApplicationCapability::CredentialBroker => "credential_broker",
        ApplicationCapability::DeviceInformation => "device_information",
        ApplicationCapability::SecurityScan => "security_scan",
        ApplicationCapability::AiInference => "ai_inference",
        ApplicationCapability::AiRemoteProcessing => "ai_remote_processing",
        ApplicationCapability::AiActionProvider => "ai_action_provider",
        ApplicationCapability::ClipboardRead => "clipboard_read",
        ApplicationCapability::ClipboardWrite => "clipboard_write",
        ApplicationCapability::ClipboardHistoryRead => "clipboard_history_read",
        ApplicationCapability::ClipboardHistoryClear => "clipboard_history_clear",
    }
}

/// Decodes only canonical capability identifiers.
pub fn capability_from_wire_id(value: &str) -> Option<ApplicationCapability> {
    ApplicationCapability::ALL
        .iter()
        .copied()
        .find(|capability| capability_wire_id(*capability) == value)
}

/// Stable wire identifier for a permission lifetime.
pub const fn permission_scope_wire_id(scope: PermissionScope) -> &'static str {
    match scope {
        PermissionScope::Session => "session",
        PermissionScope::Persistent => "persistent",
    }
}

/// Decodes only canonical permission-scope identifiers.
pub const fn permission_scope_from_wire_id(value: &str) -> Option<PermissionScope> {
    match value {
        "session" => Some(PermissionScope::Session),
        "persistent" => Some(PermissionScope::Persistent),
        _ => None,
    }
}

/// Stable wire identifier for a broker decision.
pub const fn permission_decision_wire_id(decision: PermissionDecision) -> &'static str {
    match decision {
        PermissionDecision::Granted => "granted",
        PermissionDecision::Denied => "denied",
        PermissionDecision::RequiresUserConsent => "requires_user_consent",
    }
}

/// Decodes only canonical permission-decision identifiers.
pub const fn permission_decision_from_wire_id(value: &str) -> Option<PermissionDecision> {
    match value {
        "granted" => Some(PermissionDecision::Granted),
        "denied" => Some(PermissionDecision::Denied),
        "requires_user_consent" => Some(PermissionDecision::RequiresUserConsent),
        _ => None,
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application_permission_wire_tests.rs"]
mod tests;
