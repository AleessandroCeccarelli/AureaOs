// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Public, provider-neutral contracts for applications using Aurea Intelligence.
//!
//! These are data contracts only. They do not authenticate callers, grant
//! permissions, transport data, execute app actions or expose provider secrets.
//! Runtime authorization remains with the AureaOS service receiving each call.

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
            || !value.bytes().all(|byte| {
                byte.is_ascii_lowercase() || byte.is_ascii_digit() || b".-_".contains(&byte)
            })
            || value.starts_with('.')
            || value.ends_with('.')
            || value.contains("..")
        {
            return Err(AiProviderIdError::InvalidFormat);
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str { &self.0 }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiProviderIdError { InvalidFormat }

/// Connection state visible to authorized AureaOS clients.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiProviderConnectionState {
    NotConfigured, Connecting, Connected, AuthenticationRequired, Unavailable, Error,
}

/// Public metadata for a per-user provider profile. Contains no credential material.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiProviderProfile {
    pub id: AiProviderId,
    pub display_name: String,
    pub connection_state: AiProviderConnectionState,
    pub is_default: bool,
    pub supported_capabilities: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetDefaultAiProvider { pub provider: AiProviderId }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiAccountStatus {
    pub providers: Vec<AiProviderProfile>,
    pub default_provider: Option<AiProviderId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiProviderError {
    UnknownProvider, AuthenticationRequired, ProviderUnavailable,
    PermissionDenied, InvalidConfiguration, ServiceUnavailable,
}

/// Published task families available to application clients.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AiTask {
    TextGeneration,
    Summarization,
    Translation,
    Rewriting,
    StructuredExtraction,
    Transcription,
    ReadAloud,
    ImageDescription,
}

/// A capability declaration is metadata, never a permission grant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiApplicationDeclaration {
    pub requested_tasks: Vec<AiTask>,
    #[serde(default)]
    pub actions: Vec<AiActionDescriptor>,
}

/// User-visible purpose and task for one bounded inference request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiRequest {
    pub request_id: AiRequestId,
    pub task: AiTask,
    pub purpose: String,
    pub input: AiInput,
    /// Optional user preference; the host may reject it if unavailable or disallowed.
    #[serde(default)]
    pub preferred_provider: Option<AiProviderId>,
    /// Relative request budget; the host converts this to a monotonic deadline.
    pub timeout_millis: u32,
    pub max_output_bytes: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AiRequestId(String);

impl AiRequestId {
    pub fn new(value: impl Into<String>) -> Result<Self, AiContractError> {
        let value = value.into();
        if value.is_empty() || value.len() > 128 || value.chars().any(char::is_control) {
            return Err(AiContractError::InvalidIdentifier);
        }
        Ok(Self(value))
    }
    pub fn as_str(&self) -> &str { &self.0 }
}

/// Explicit payload supplied by the calling app or a system-mediated selection.
/// No ambient path, PID, file descriptor, screenshot or credential handle is accepted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiInput {
    Text { content: String },
    SelectedText { content: String, source_label: String },
    UserSelectedDocument { display_name: String, extracted_text: String, selection_id: String },
}

impl AiInput {
    pub fn content_bytes(&self) -> usize {
        match self {
            Self::Text { content } | Self::SelectedText { content, .. } => content.len(),
            Self::UserSelectedDocument { extracted_text, .. } => extracted_text.len(),
        }
    }
}

/// Public bounds for inference requests. The host must enforce equivalent
/// or stricter limits after IPC decoding.
pub const MAX_AI_PURPOSE_BYTES: usize = 512;
pub const MAX_AI_INPUT_BYTES: usize = 1_048_576;
pub const MAX_AI_OUTPUT_BYTES: u32 = 1_048_576;

impl AiRequest {
    pub fn validate(&self) -> Result<(), AiContractError> {
        let purpose = self.purpose.trim();
        if purpose.is_empty() { return Err(AiContractError::MissingPurpose); }
        if purpose.len() > MAX_AI_PURPOSE_BYTES { return Err(AiContractError::PurposeTooLong); }
        if purpose.chars().any(char::is_control) { return Err(AiContractError::InvalidPurpose); }
        if self.input.content_bytes() == 0 { return Err(AiContractError::EmptyInput); }
        if self.input.content_bytes() > MAX_AI_INPUT_BYTES { return Err(AiContractError::InputTooLarge); }
        if self.max_output_bytes == 0 || self.max_output_bytes > MAX_AI_OUTPUT_BYTES {
            return Err(AiContractError::InvalidOutputLimit);
        }
        if self.timeout_millis == 0 || self.timeout_millis > 120_000 { return Err(AiContractError::InvalidDeadline); }
        if let AiInput::SelectedText { source_label, .. } = &self.input {
            validate_label(source_label)?;
        }
        if let AiInput::UserSelectedDocument { display_name, selection_id, .. } = &self.input {
            validate_label(display_name)?;
            validate_label(selection_id)?;
        }
        Ok(())
    }
}

/// Typed events returned by the future asynchronous AI client transport.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiEvent {
    Accepted { request_id: AiRequestId },
    ConsentRequired { request_id: AiRequestId, permission: AiPermission },
    OutputChunk { request_id: AiRequestId, text: String },
    Completed { request_id: AiRequestId, provider: Option<AiProviderId> },
    Cancelled { request_id: AiRequestId },
    Failed { request_id: AiRequestId, error: AiRequestError },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AiPermission {
    Inference, RemoteProcessing, SelectedDocument, Microphone, ScreenContext,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiRequestError {
    PermissionDenied, UserCancelled, ProviderUnavailable, AuthenticationRequired,
    RateLimited, DeadlineExceeded, InputRejected, OutputLimitExceeded,
    UnsupportedTask, ServiceUnavailable, InternalFailure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiContractError {
    InvalidIdentifier, MissingPurpose, PurposeTooLong, InvalidPurpose,
    EmptyInput, InputTooLarge, InvalidOutputLimit, InvalidDeadline,
    InvalidActionId, InvalidActionSchema, TooManyActions, DuplicateAction,
    InvalidTaskDeclaration,
    DuplicateTask,
}

/// Primitive argument types supported by the first version of the app-action schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AiActionValueType { Text, Integer, Number, Boolean }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiActionParameter {
    pub name: String,
    pub value_type: AiActionValueType,
    pub required: bool,
    pub description: String,
    pub max_length: Option<u16>,
}

/// An app-owned action discoverable by Aurea Intelligence.
/// The application remains the executor and revalidates every invocation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiActionDescriptor {
    pub id: String,
    pub title: String,
    pub description: String,
    pub schema_version: u16,
    pub risk: AiActionRisk,
    pub parameters: Vec<AiActionParameter>,
    pub requires_confirmation: bool,
    pub is_reversible: bool,
    pub timeout_millis: u32,
}

/// Risk category used for presentation and policy selection. The broker may
/// always impose stricter confirmation requirements than this declaration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AiActionRisk {
    ReadOnly,
    ReversibleChange,
    ExternalSideEffect,
    SensitiveOrDestructive,
}

pub const MAX_AI_ACTIONS_PER_APP: usize = 32;
pub const MAX_AI_ACTION_PARAMETERS: usize = 16;

impl AiActionDescriptor {
    pub fn validate(&self) -> Result<(), AiContractError> {
        validate_identifier(&self.id).map_err(|_| AiContractError::InvalidActionId)?;
        validate_label(&self.title).map_err(|_| AiContractError::InvalidActionSchema)?;
        validate_label(&self.description).map_err(|_| AiContractError::InvalidActionSchema)?;
        if self.schema_version == 0 || self.parameters.len() > MAX_AI_ACTION_PARAMETERS || self.timeout_millis == 0
            || self.timeout_millis > 120_000 {
            return Err(AiContractError::InvalidActionSchema);
        }
        for (index, parameter) in self.parameters.iter().enumerate() {
            validate_identifier(&parameter.name).map_err(|_| AiContractError::InvalidActionSchema)?;
            validate_label(&parameter.description).map_err(|_| AiContractError::InvalidActionSchema)?;
            if self.parameters[..index].iter().any(|item| item.name == parameter.name) {
                return Err(AiContractError::InvalidActionSchema);
            }
            if parameter.max_length.is_some_and(|length| length == 0 || length > 16_384) {
                return Err(AiContractError::InvalidActionSchema);
            }
        }
        Ok(())
    }
}

/// A proposed action is untrusted model output, not executable authority.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiActionProposal {
    pub action_id: String,
    pub arguments: Vec<AiActionArgument>,
    pub explanation: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiActionArgument {
    pub name: String,
    pub value: AiActionValue,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiActionValue {
    Text(String), Integer(i64), Number(String), Boolean(bool),
}

/// Validates bounded, ASCII identifiers used for action and parameter IDs.
fn validate_identifier(value: &str) -> Result<(), AiContractError> {
    if value.is_empty() || value.len() > 96
        || !value.bytes().all(|byte| byte.is_ascii_lowercase()
            || byte.is_ascii_digit() || byte == b'-' || byte == b'_')
        || !value.as_bytes()[0].is_ascii_lowercase() {
        return Err(AiContractError::InvalidIdentifier);
    }
    Ok(())
}

fn validate_label(value: &str) -> Result<(), AiContractError> {
    if value.trim().is_empty() || value.len() > 512 || value.chars().any(char::is_control) {
        return Err(AiContractError::InvalidActionSchema);
    }
    Ok(())
}

/// Validates declarations embedded in an application manifest.
pub fn validate_ai_declaration(
    declaration: &AiApplicationDeclaration,
) -> Result<(), AiContractError> {
    if declaration.requested_tasks.is_empty() && declaration.actions.is_empty() {
        return Err(AiContractError::InvalidTaskDeclaration);
    }
    for (index, task) in declaration.requested_tasks.iter().enumerate() {
        if declaration.requested_tasks[..index].contains(task) {
            return Err(AiContractError::DuplicateTask);
        }
    }
    if declaration.actions.len() > MAX_AI_ACTIONS_PER_APP {
        return Err(AiContractError::TooManyActions);
    }
    for (index, action) in declaration.actions.iter().enumerate() {
        action.validate()?;
        if declaration.actions[..index].iter().any(|item| item.id == action.id) {
            return Err(AiContractError::DuplicateAction);
        }
    }
    Ok(())
}

/// Explicit errors for provider-profile operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiProviderError {
    UnknownProvider, AuthenticationRequired, ProviderUnavailable,
    PermissionDenied, InvalidConfiguration, ServiceUnavailable,
}


/// Immediate outcome of submitting an inference request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiRequestDisposition {
    Accepted { request_id: AiRequestId },
    RequiresUserConsent { request_id: AiRequestId, permission: AiPermission },
}

/// Provider-neutral client boundary. A concrete client must authenticate to the
/// OS service using the installed application's transport identity; callers
/// cannot provide their own application identity or permission grants.
pub trait AiClient: Send + Sync {
    fn submit(&self, request: AiRequest) -> Result<AiRequestDisposition, AiClientError>;
    fn subscribe(&self, request_id: &AiRequestId) -> Result<Box<dyn AiEventStream>, AiClientError>;
    fn cancel(&self, request_id: &AiRequestId) -> Result<(), AiClientError>;
}

/// Per-request event stream. Implementations must enforce bounded queues and
/// terminate the stream on completion, cancellation or connection loss.
pub trait AiEventStream: Send {
    fn next_event(
        &mut self,
        timeout: std::time::Duration,
    ) -> Result<Option<AiEvent>, AiClientError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiClientError {
    InvalidRequest,
    PermissionDenied,
    UserCancelled,
    ProviderUnavailable,
    AuthenticationRequired,
    RateLimited,
    DeadlineExceeded,
    UnsupportedTask,
    ServiceUnavailable,
}

/// Invocation delivered to the owning application after system-side discovery.
/// Arguments are untrusted and must be checked against the installed descriptor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiActionInvocation {
    pub invocation_id: String,
    pub action_id: String,
    pub arguments: Vec<AiActionArgument>,
}

/// Result returned by the owning application after it validates and executes
/// an action under its own permissions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiActionResult {
    pub invocation_id: String,
    pub outcome: AiActionOutcome,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiActionOutcome {
    Completed { summary: String },
    RequiresUserInteraction { explanation: String },
    Rejected { reason: AiActionRejection },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiActionRejection {
    InvalidArguments,
    PermissionDenied,
    UserCancelled,
    AppUnavailable,
    Unsupported,
}

/// Application-owned action execution boundary. Implementations must re-check
/// caller/user intent and permissions; this trait is not an OS privilege grant.
pub trait AiActionProvider: Send + Sync {
    fn invoke(&self, invocation: AiActionInvocation) -> Result<AiActionResult, AiClientError>;
}
