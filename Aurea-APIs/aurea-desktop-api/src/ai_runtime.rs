// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Provider-neutral runtime state for online and on-device Aurea Intelligence.
//!
//! The trusted Aurea Intelligence Host owns backend selection and routing.
//! Applications can observe availability but cannot select providers or access
//! provider credentials.

use serde::{Deserialize, Serialize};

/// Execution path currently serving Aurea Intelligence requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AiExecutionMode {
    /// Remote inference through the user's configured ChatGPT connection.
    OnlineChatGpt,
    /// Inference through a model installed and executed on this device.
    LocalModel,
    /// Neither online nor local inference is currently available.
    Unavailable,
}

/// Availability of one inference backend, without exposing credentials or paths.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiBackendAvailability {
    pub state: AiBackendState,
    /// Human-readable model label, never a filesystem path or credential.
    pub model_label: Option<String>,
}

/// Lifecycle state of an online or local inference backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AiBackendState {
    Ready,
    Connecting,
    LoadingModel,
    AuthenticationRequired,
    ModelNotInstalled,
    Unavailable,
    Error,
}

/// Public runtime snapshot. The Host is authoritative and updates it as network,
/// account, model and device availability change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiRuntimeStatus {
    pub active_mode: AiExecutionMode,
    pub online_chatgpt: AiBackendAvailability,
    pub local_model: AiBackendAvailability,
}

impl AiRuntimeStatus {
    /// Returns true when either backend can currently accept an inference request.
    pub fn has_available_backend(&self) -> bool {
        self.online_chatgpt.state == AiBackendState::Ready
            || self.local_model.state == AiBackendState::Ready
    }

    /// Returns whether the on-device backend can serve requests without a network.
    pub fn is_local_ready(&self) -> bool {
        self.local_model.state == AiBackendState::Ready
    }

    /// Returns whether the configured ChatGPT backend can serve remote requests.
    pub fn is_online_ready(&self) -> bool {
        self.online_chatgpt.state == AiBackendState::Ready
    }
}

#[cfg(test)]
#[path = "../tests/unit/ai_runtime_tests.rs"]
mod tests;
