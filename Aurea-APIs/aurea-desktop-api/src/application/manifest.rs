// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — application manifest contract
// Copyright (C) 2026 Alessandro Ceccarelli

use super::{ApiVersion, ApplicationCapability, CURRENT_API_VERSION};
use crate::ai::{validate_ai_declaration, AiApplicationDeclaration};

pub const MAX_DECLARED_CAPABILITIES: usize = 32;

/// Stable reverse-DNS-style identifier for an application.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct ApplicationId(String);

impl ApplicationId {
    /// Creates an identifier containing lowercase ASCII letters, digits,
    /// dots and hyphens. The first character must be alphanumeric.
    pub fn new(value: impl Into<String>) -> Option<Self> {
        let value = value.into();
        let starts_valid = value
            .as_bytes()
            .first()
            .is_some_and(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit());
        let valid = !value.is_empty()
            && value.len() <= 255
            && starts_valid
            && value.bytes().all(|byte| {
                byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'.' || byte == b'-'
            })
            && !value.contains("..")
            && !value.ends_with('.')
            && !value.ends_with('-');
        valid.then_some(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    fn is_valid(&self) -> bool {
        Self::new(self.0.clone()).is_some()
    }
}

/// Machine-readable application metadata supplied during installation.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ApplicationManifest {
    pub id: ApplicationId,
    pub name: String,
    pub version: String,
    pub api_version: ApiVersion,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub capabilities: Vec<ApplicationCapability>,
    /// Optional AI tasks and app-owned actions discoverable by Aurea Intelligence.
    /// Declarations are metadata only and never grant runtime permissions.
    #[serde(default)]
    pub ai: Option<AiApplicationDeclaration>,
}

impl ApplicationManifest {
    /// Validates metadata and checks compatibility with this platform API.
    pub fn validate(&self) -> Result<(), ManifestError> {
        if !self.id.is_valid() {
            return Err(ManifestError::InvalidApplicationId);
        }
        if self.name.trim().is_empty() {
            return Err(ManifestError::MissingName);
        }
        if self.version.trim().is_empty() {
            return Err(ManifestError::MissingVersion);
        }
        if self.capabilities.len() > MAX_DECLARED_CAPABILITIES {
            return Err(ManifestError::TooManyCapabilities);
        }
        for (index, capability) in self.capabilities.iter().enumerate() {
            if self.capabilities[..index].contains(capability) {
                return Err(ManifestError::DuplicateCapability);
            }
        }
        if let Some(ai) = &self.ai {
            validate_ai_declaration(ai).map_err(|_| ManifestError::InvalidAiDeclaration)?;
            let has_inference = !ai.requested_tasks.is_empty();
            let publishes_ai_extensions = !ai.actions.is_empty() || !ai.context_providers.is_empty();
            if has_inference && !self.capabilities.contains(&ApplicationCapability::AiInference) {
                return Err(ManifestError::AiCapabilityMismatch);
            }
            if publishes_ai_extensions
                && !self.capabilities.contains(&ApplicationCapability::AiActionProvider) {
                return Err(ManifestError::AiCapabilityMismatch);
            }
        }
        if self.capabilities.contains(&ApplicationCapability::AiRemoteProcessing)
            && !self.capabilities.contains(&ApplicationCapability::AiInference) {
            return Err(ManifestError::AiCapabilityMismatch);
        }
        if !self.api_version.is_compatible_with(CURRENT_API_VERSION) {
            return Err(ManifestError::IncompatibleApiVersion);
        }
        Ok(())
    }
}

/// Reasons an application manifest is rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManifestError {
    InvalidApplicationId,
    MissingName,
    MissingVersion,
    TooManyCapabilities,
    DuplicateCapability,
    IncompatibleApiVersion,
    InvalidAiDeclaration,
    AiCapabilityMismatch,
}
