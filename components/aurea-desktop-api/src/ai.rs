// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared contracts for the Aurea Intelligence system AI gateway.
//!
//! Provider credentials are deliberately absent from these public types.
//! They are owned by the per-user credential service and never returned to
//! application clients.

use serde::{Deserialize, Serialize};

/// Stable identifier for an installed AI provider module.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AiProviderId(String);

impl AiProviderId {
    /// Creates a provider identifier using a conservative reverse-DNS-like
    /// character set, for example `com.openai.chatgpt` or `it.aurea.local`.
    pub fn new(value: impl Into<String>) -> Result<Self, AiProviderIdError> {
        let value = value.into();
        if value.is_empty()
            || value.len() > 128
            || !value
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || b".-_".contains(&byte))
            || value.starts_with('.')
            || value.ends_with('.')
            || value.contains("..")
        {
            return Err(AiProviderIdError::InvalidFormat);
        }

        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiProviderIdError {
    InvalidFormat,
}

/// Connection state visible to authorized AureaOS clients.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiProviderConnectionState {
    NotConfigured,
    Connecting,
    Connected,
    AuthenticationRequired,
    Unavailable,
    Error,
}

/// Public metadata for a per-user provider profile. Contains no tokens,
/// passwords, API keys, refresh tokens or other credential material.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiProviderProfile {
    pub id: AiProviderId,
    pub display_name: String,
    pub connection_state: AiProviderConnectionState,
    pub is_default: bool,
    pub supported_capabilities: Vec<String>,
}

/// A user-selected change to the default provider for system AI requests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetDefaultAiProvider {
    pub provider: AiProviderId,
}

/// Public status of the shared per-user AI configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiAccountStatus {
    pub providers: Vec<AiProviderProfile>,
    pub default_provider: Option<AiProviderId>,
}

/// Explicit errors for provider-profile operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiProviderError {
    UnknownProvider,
    AuthenticationRequired,
    ProviderUnavailable,
    PermissionDenied,
    InvalidConfiguration,
    ServiceUnavailable,
}
