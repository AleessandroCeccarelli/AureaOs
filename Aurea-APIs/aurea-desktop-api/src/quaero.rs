// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Provider-neutral contracts shared by Quaero surfaces and Aurea Intelligence.
//!
//! Quaero presents a single search experience. Aurea Intelligence interprets
//! queries and orchestrates authorized local/online sources and optional AI
//! reasoning. A basic local search implementation can serve these contracts
//! before the full Aurea Intelligence orchestrator is available.

use serde::{Deserialize, Serialize};

pub const MAX_QUAERO_QUERY_BYTES: usize = 512;
pub const MAX_QUAERO_RESULTS: u16 = 50;
pub const MAX_QUAERO_TITLE_BYTES: usize = 256;
pub const MAX_QUAERO_SUMMARY_BYTES: usize = 1_024;

/// Stable identity for one user-visible search session.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct QuaeroSessionId(String);

impl QuaeroSessionId {
    pub fn new(value: impl Into<String>) -> Result<Self, QuaeroContractError> {
        let value = value.into();
        if value.is_empty() || value.len() > 128 || value.chars().any(char::is_control) {
            return Err(QuaeroContractError::InvalidIdentifier);
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Stable identity for one query within a session.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct QuaeroQueryId(String);

impl QuaeroQueryId {
    pub fn new(value: impl Into<String>) -> Result<Self, QuaeroContractError> {
        let value = value.into();
        if value.is_empty() || value.len() > 128 || value.chars().any(char::is_control) {
            return Err(QuaeroContractError::InvalidIdentifier);
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Where the user initiated the same global Quaero search session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum QuaeroEntryPoint {
    DockPanel,
    LauncherSearch,
    KeyboardShortcut,
    ContextualAction,
}

/// A bounded query request. Source selection and orchestration remain Host-owned.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuaeroQueryRequest {
    pub session_id: QuaeroSessionId,
    pub query_id: QuaeroQueryId,
    pub query: String,
    pub entry_point: QuaeroEntryPoint,
    pub max_results: u16,
    /// Whether the Host may use AI reasoning after retrieval. This does not
    /// authorize reading files or transmitting content to a remote provider.
    pub allow_ai_reasoning: bool,
}

impl QuaeroQueryRequest {
    pub fn validate(&self) -> Result<(), QuaeroContractError> {
        let query = self.query.trim();
        if query.is_empty() {
            return Err(QuaeroContractError::EmptyQuery);
        }
        if self.query.len() > MAX_QUAERO_QUERY_BYTES {
            return Err(QuaeroContractError::QueryTooLong);
        }
        if self.query.chars().any(char::is_control) {
            return Err(QuaeroContractError::InvalidQuery);
        }
        if self.max_results == 0 || self.max_results > MAX_QUAERO_RESULTS {
            return Err(QuaeroContractError::InvalidResultLimit);
        }
        Ok(())
    }
}

/// Search domains are capabilities selected by the Host, not arbitrary URLs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum QuaeroSourceKind {
    Applications,
    Files,
    Photos,
    Settings,
    Web,
}

/// Trustworthy origin metadata for a result. It is not proof that the content
/// itself is safe; titles, snippets and remote content remain untrusted data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuaeroProvenance {
    pub source: QuaeroSourceKind,
    pub source_label: String,
    /// Opaque source-owned reference; never an ambient filesystem path.
    pub source_id: String,
    pub location_label: Option<String>,
}

/// Result presentation metadata. File contents are deliberately not included:
/// a result does not authorize document extraction or remote transmission.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuaeroSearchResult {
    pub result_id: String,
    pub title: String,
    pub summary: Option<String>,
    pub provenance: QuaeroProvenance,
    pub requires_user_selection: bool,
    pub requires_content_authorization: bool,
}

impl QuaeroSearchResult {
    pub fn validate(&self) -> Result<(), QuaeroContractError> {
        validate_label(&self.result_id, 128)?;
        validate_label(&self.title, MAX_QUAERO_TITLE_BYTES)?;
        if let Some(summary) = &self.summary
            && (summary.len() > MAX_QUAERO_SUMMARY_BYTES || summary.chars().any(char::is_control))
        {
            return Err(QuaeroContractError::InvalidResult);
        }
        validate_label(&self.provenance.source_label, 128)?;
        validate_label(&self.provenance.source_id, 256)?;
        if let Some(location) = &self.provenance.location_label {
            validate_label(location, 256)?;
        }
        if self.provenance.source == QuaeroSourceKind::Files
            && (!self.requires_user_selection || !self.requires_content_authorization)
        {
            return Err(QuaeroContractError::FileAuthorizationRequired);
        }
        Ok(())
    }
}

/// Streaming lifecycle events consumed by both the Dock panel and Launcher.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuaeroEvent {
    Accepted {
        query_id: QuaeroQueryId,
    },
    SourcesStarted {
        query_id: QuaeroQueryId,
        sources: Vec<QuaeroSourceKind>,
    },
    Result {
        query_id: QuaeroQueryId,
        result: QuaeroSearchResult,
    },
    Completed {
        query_id: QuaeroQueryId,
        result_count: u16,
    },
    Cancelled {
        query_id: QuaeroQueryId,
    },
    Failed {
        query_id: QuaeroQueryId,
        error: QuaeroError,
    },
}

/// Search and orchestration failures surfaced without pretending that AI is online.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum QuaeroError {
    InvalidRequest,
    SourceUnavailable,
    NetworkUnavailable,
    AiUnavailable,
    PermissionDenied,
    Cancelled,
    DeadlineExceeded,
    ServiceUnavailable,
    InternalFailure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuaeroContractError {
    InvalidIdentifier,
    EmptyQuery,
    QueryTooLong,
    InvalidQuery,
    InvalidResultLimit,
    InvalidResult,
    FileAuthorizationRequired,
}

fn validate_label(value: &str, max_bytes: usize) -> Result<(), QuaeroContractError> {
    if value.trim().is_empty() || value.len() > max_bytes || value.chars().any(char::is_control) {
        return Err(QuaeroContractError::InvalidResult);
    }
    Ok(())
}

#[cfg(test)]
#[path = "../tests/unit/quaero_tests.rs"]
mod tests;
