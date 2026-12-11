// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Public Aurea Intelligence contracts for applications. Roma routes them to ChatGPT;
//! provider connection and switching remain private Host responsibilities.
//!
//! These are data contracts only. They do not authenticate callers, grant
//! permissions, transport data, execute app actions or expose provider secrets.
//! Runtime authorization remains with the AureaOS service receiving each call.

use serde::{Deserialize, Serialize};

/// Opaque identifier used by the trusted Host for its active provider connection and disclosures.
/// Ordinary application clients cannot select or switch providers.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AiProviderId(String);

impl AiProviderId {
    /// Creates an opaque provider identifier using a conservative reverse-DNS-like
    /// character set. In Roma, the Host uses `com.openai.chatgpt`; ordinary apps
    /// cannot select or switch the active provider.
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
pub struct AiConnectionStatus {
    /// The one active provider connection exposed by the trusted Host.
    pub connection: AiProviderProfile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiProviderError {
    UnknownProvider,
    AuthenticationRequired,
    ProviderUnavailable,
    PermissionDenied,
    InvalidConfiguration,
    ServiceUnavailable,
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
    #[serde(default)]
    pub context_providers: Vec<AiContextProviderDescriptor>,
}

/// User-visible purpose and task for one bounded inference request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiRequest {
    pub request_id: AiRequestId,
    pub task: AiTask,
    pub purpose: String,
    pub input: AiInput,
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
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Explicit payload supplied by the calling app or a system-mediated selection.
/// No ambient path, PID, file descriptor, screenshot or credential handle is accepted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiInput {
    Text {
        content: String,
    },
    SelectedText {
        content: String,
        source_label: String,
    },
    UserSelectedDocument {
        display_name: String,
        extracted_text: String,
        selection_id: String,
    },
    UserSelectedMedia {
        display_name: String,
        selection_id: String,
        kind: AiMediaKind,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AiMediaKind {
    Audio,
    Image,
}

impl AiInput {
    pub fn content_bytes(&self) -> usize {
        match self {
            Self::Text { content } | Self::SelectedText { content, .. } => content.len(),
            Self::UserSelectedDocument { extracted_text, .. } => extracted_text.len(),
            Self::UserSelectedMedia { .. } => 0,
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
        if purpose.is_empty() {
            return Err(AiContractError::MissingPurpose);
        }
        if purpose.len() > MAX_AI_PURPOSE_BYTES {
            return Err(AiContractError::PurposeTooLong);
        }
        if purpose.chars().any(char::is_control) {
            return Err(AiContractError::InvalidPurpose);
        }
        let media_selection = matches!(&self.input, AiInput::UserSelectedMedia { .. });
        if self.input.content_bytes() == 0 && !media_selection {
            return Err(AiContractError::EmptyInput);
        }
        if self.input.content_bytes() > MAX_AI_INPUT_BYTES {
            return Err(AiContractError::InputTooLarge);
        }
        match (&self.task, &self.input) {
            (
                AiTask::Transcription,
                AiInput::UserSelectedMedia {
                    kind: AiMediaKind::Audio,
                    ..
                },
            )
            | (
                AiTask::ImageDescription,
                AiInput::UserSelectedMedia {
                    kind: AiMediaKind::Image,
                    ..
                },
            ) => {}
            (AiTask::Transcription | AiTask::ImageDescription, _) => {
                return Err(AiContractError::InvalidInputForTask);
            }
            (_, AiInput::UserSelectedMedia { .. }) => {
                return Err(AiContractError::InvalidInputForTask);
            }
            _ => {}
        }
        if self.max_output_bytes == 0 || self.max_output_bytes > MAX_AI_OUTPUT_BYTES {
            return Err(AiContractError::InvalidOutputLimit);
        }
        if self.timeout_millis == 0 || self.timeout_millis > 120_000 {
            return Err(AiContractError::InvalidDeadline);
        }
        if let AiInput::SelectedText { source_label, .. } = &self.input {
            validate_label(source_label)?;
        }
        if let AiInput::UserSelectedDocument {
            display_name,
            extracted_text,
            selection_id,
        } = &self.input
        {
            validate_label(display_name)?;
            validate_label(selection_id)?;
            if extracted_text.is_empty() {
                return Err(AiContractError::EmptyInput);
            }
        }
        if let AiInput::UserSelectedMedia {
            display_name,
            selection_id,
            ..
        } = &self.input
        {
            validate_label(display_name)?;
            validate_label(selection_id)?;
        }
        Ok(())
    }
}

/// Typed events returned by the future asynchronous AI client transport.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiEvent {
    Accepted {
        request_id: AiRequestId,
    },
    ConsentRequired {
        request_id: AiRequestId,
        permission: AiPermission,
        disclosure: AiDisclosure,
    },
    OutputChunk {
        request_id: AiRequestId,
        text: String,
    },
    Completed {
        request_id: AiRequestId,
        provider: Option<AiProviderId>,
    },
    Cancelled {
        request_id: AiRequestId,
    },
    Failed {
        request_id: AiRequestId,
        error: AiRequestError,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AiPermission {
    Inference,
    RemoteProcessing,
    SelectedDocument,
    SelectedMedia,
}

/// Provider and data-flow information shown before an operation requiring
/// informed user approval, especially when data leaves the device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiDisclosure {
    pub provider: AiProviderId,
    pub provider_display_name: String,
    pub model_label: Option<String>,
    pub processing: AiProcessingLocation,
    pub processing_region: Option<String>,
    pub retention: AiRetentionDisclosure,
    pub training: AiTrainingDisclosure,
    pub data_categories: Vec<AiDataCategory>,
    pub payload_bytes: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AiProcessingLocation {
    OnDevice,
    Remote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AiRetentionDisclosure {
    NoProviderRetention,
    LimitedRetention,
    ProviderPolicyApplies,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AiTrainingDisclosure {
    NotUsedForTraining,
    MayBeUsedForTraining,
    ProviderPolicyApplies,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AiDataCategory {
    UserProvidedText,
    SelectedDocument,
    SelectedMedia,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiRequestError {
    PermissionDenied,
    UserCancelled,
    ProviderUnavailable,
    AuthenticationRequired,
    RateLimited,
    DeadlineExceeded,
    InputRejected,
    OutputLimitExceeded,
    UnsupportedTask,
    ServiceUnavailable,
    InternalFailure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiContractError {
    InvalidIdentifier,
    MissingPurpose,
    PurposeTooLong,
    InvalidPurpose,
    EmptyInput,
    InputTooLarge,
    InvalidOutputLimit,
    InvalidDeadline,
    InvalidActionId,
    InvalidActionSchema,
    TooManyActions,
    DuplicateAction,
    InvalidTaskDeclaration,
    InvalidInputForTask,
    DuplicateTask,
    TooManyContextProviders,
    InvalidContextProvider,
}

/// Primitive argument types supported by the first version of the app-action schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AiActionValueType {
    Text,
    Integer,
    Number,
    Boolean,
}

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
pub const MAX_AI_CONTEXT_PROVIDERS: usize = 16;
pub const MAX_AI_CONTEXT_ENTITIES: usize = 16;
pub const MAX_AI_CONTEXT_FIELDS: usize = 32;

impl AiActionDescriptor {
    pub fn validate(&self) -> Result<(), AiContractError> {
        validate_identifier(&self.id).map_err(|_| AiContractError::InvalidActionId)?;
        validate_label(&self.title).map_err(|_| AiContractError::InvalidActionSchema)?;
        validate_label(&self.description).map_err(|_| AiContractError::InvalidActionSchema)?;
        if self.schema_version == 0
            || self.parameters.len() > MAX_AI_ACTION_PARAMETERS
            || self.timeout_millis == 0
            || self.timeout_millis > 120_000
            || (matches!(
                self.risk,
                AiActionRisk::ExternalSideEffect | AiActionRisk::SensitiveOrDestructive
            ) && !self.requires_confirmation)
            || (self.risk == AiActionRisk::ReversibleChange && !self.is_reversible)
        {
            return Err(AiContractError::InvalidActionSchema);
        }
        for (index, parameter) in self.parameters.iter().enumerate() {
            validate_identifier(&parameter.name)
                .map_err(|_| AiContractError::InvalidActionSchema)?;
            validate_label(&parameter.description)
                .map_err(|_| AiContractError::InvalidActionSchema)?;
            if self.parameters[..index]
                .iter()
                .any(|item| item.name == parameter.name)
            {
                return Err(AiContractError::InvalidActionSchema);
            }
            if parameter
                .max_length
                .is_some_and(|length| length == 0 || length > 16_384)
            {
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

impl AiActionProposal {
    /// Checks model-produced arguments against the installed app-owned schema.
    /// This is structural validation only; the app must still authorize intent,
    /// permissions and side effects before executing the action.
    pub fn validate_against(&self, descriptor: &AiActionDescriptor) -> Result<(), AiContractError> {
        if self.action_id != descriptor.id
            || self.arguments.len() > descriptor.parameters.len()
            || self.explanation.trim().is_empty()
            || self.explanation.len() > 512
            || self.explanation.chars().any(char::is_control)
        {
            return Err(AiContractError::InvalidActionSchema);
        }
        for (index, argument) in self.arguments.iter().enumerate() {
            if self.arguments[..index]
                .iter()
                .any(|item| item.name == argument.name)
            {
                return Err(AiContractError::InvalidActionSchema);
            }
            let parameter = descriptor
                .parameters
                .iter()
                .find(|parameter| parameter.name == argument.name)
                .ok_or(AiContractError::InvalidActionSchema)?;
            if !action_value_matches(&argument.value, parameter.value_type, parameter.max_length) {
                return Err(AiContractError::InvalidActionSchema);
            }
        }
        for parameter in &descriptor.parameters {
            if parameter.required
                && !self
                    .arguments
                    .iter()
                    .any(|item| item.name == parameter.name)
            {
                return Err(AiContractError::InvalidActionSchema);
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiActionArgument {
    pub name: String,
    pub value: AiActionValue,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiActionValue {
    Text(String),
    Integer(i64),
    Number(String),
    Boolean(bool),
}

/// Validates bounded, ASCII identifiers used for action and parameter IDs.
fn validate_identifier(value: &str) -> Result<(), AiContractError> {
    if value.is_empty()
        || value.len() > 96
        || !value.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-' || byte == b'_'
        })
        || !value.as_bytes()[0].is_ascii_lowercase()
    {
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
    if declaration.requested_tasks.is_empty()
        && declaration.actions.is_empty()
        && declaration.context_providers.is_empty()
    {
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
    if declaration.context_providers.len() > MAX_AI_CONTEXT_PROVIDERS {
        return Err(AiContractError::TooManyContextProviders);
    }
    for (index, provider) in declaration.context_providers.iter().enumerate() {
        provider.validate()?;
        if declaration.context_providers[..index]
            .iter()
            .any(|item| item.id == provider.id)
        {
            return Err(AiContractError::InvalidContextProvider);
        }
    }
    for (index, action) in declaration.actions.iter().enumerate() {
        action.validate()?;
        if declaration.actions[..index]
            .iter()
            .any(|item| item.id == action.id)
        {
            return Err(AiContractError::DuplicateAction);
        }
    }
    Ok(())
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

/// Immediate outcome of submitting an inference request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiRequestDisposition {
    Accepted {
        request_id: AiRequestId,
    },
    RequiresUserConsent {
        request_id: AiRequestId,
        permission: AiPermission,
        disclosure: Option<AiDisclosure>,
    },
}

/// Aurea Intelligence client boundary. Roma routes requests to ChatGPT. A concrete
/// client must authenticate to the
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

/// A field that an application may expose through a user-authorized context query.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiEntityFieldDescriptor {
    pub name: String,
    pub value_type: AiActionValueType,
    pub description: String,
}

/// A typed app-owned entity schema; it does not expose the app's backing database.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiEntityDescriptor {
    pub entity_type: String,
    pub display_name: String,
    pub fields: Vec<AiEntityFieldDescriptor>,
}

/// Optional app-owned context provider. Queries are bounded and still require
/// a user-authorized scope; declaration does not authorize access to app data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiContextProviderDescriptor {
    pub id: String,
    pub title: String,
    pub description: String,
    pub entities: Vec<AiEntityDescriptor>,
    pub max_results: u16,
    pub requires_user_selection: bool,
}

impl AiContextProviderDescriptor {
    fn validate(&self) -> Result<(), AiContractError> {
        validate_identifier(&self.id).map_err(|_| AiContractError::InvalidContextProvider)?;
        validate_label(&self.title).map_err(|_| AiContractError::InvalidContextProvider)?;
        validate_label(&self.description).map_err(|_| AiContractError::InvalidContextProvider)?;
        if self.entities.is_empty()
            || self.entities.len() > MAX_AI_CONTEXT_ENTITIES
            || self.max_results == 0
            || self.max_results > 50
        {
            return Err(AiContractError::InvalidContextProvider);
        }
        for (index, entity) in self.entities.iter().enumerate() {
            validate_identifier(&entity.entity_type)
                .map_err(|_| AiContractError::InvalidContextProvider)?;
            validate_label(&entity.display_name)
                .map_err(|_| AiContractError::InvalidContextProvider)?;
            if entity.fields.is_empty()
                || entity.fields.len() > MAX_AI_CONTEXT_FIELDS
                || self.entities[..index]
                    .iter()
                    .any(|item| item.entity_type == entity.entity_type)
            {
                return Err(AiContractError::InvalidContextProvider);
            }
            for (field_index, field) in entity.fields.iter().enumerate() {
                validate_identifier(&field.name)
                    .map_err(|_| AiContractError::InvalidContextProvider)?;
                validate_label(&field.description)
                    .map_err(|_| AiContractError::InvalidContextProvider)?;
                if entity.fields[..field_index]
                    .iter()
                    .any(|item| item.name == field.name)
                {
                    return Err(AiContractError::InvalidContextProvider);
                }
            }
        }
        Ok(())
    }
}

/// A bounded query delivered to an app-owned context provider after authorization.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiContextQuery {
    pub provider_id: String,
    pub entity_type: String,
    pub query: String,
    pub max_results: u16,
}

impl AiContextQuery {
    pub fn validate_against(
        &self,
        descriptor: &AiContextProviderDescriptor,
    ) -> Result<(), AiContractError> {
        if self.provider_id != descriptor.id
            || !descriptor
                .entities
                .iter()
                .any(|entity| entity.entity_type == self.entity_type)
            || self.query.len() > 512
            || self.query.chars().any(char::is_control)
            || self.max_results == 0
            || self.max_results > descriptor.max_results
        {
            return Err(AiContractError::InvalidContextProvider);
        }
        Ok(())
    }
}

/// A structured entity returned by the owning application.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiContextEntity {
    pub entity_type: String,
    pub display_label: String,
    pub fields: Vec<AiActionArgument>,
}

impl AiContextEntity {
    pub fn validate_against(&self, descriptor: &AiEntityDescriptor) -> Result<(), AiContractError> {
        if self.entity_type != descriptor.entity_type
            || self.fields.len() > descriptor.fields.len()
            || self.display_label.trim().is_empty()
            || self.display_label.len() > 512
            || self.display_label.chars().any(char::is_control)
        {
            return Err(AiContractError::InvalidContextProvider);
        }
        for (index, field) in self.fields.iter().enumerate() {
            if self.fields[..index]
                .iter()
                .any(|item| item.name == field.name)
            {
                return Err(AiContractError::InvalidContextProvider);
            }
            let expected = descriptor
                .fields
                .iter()
                .find(|item| item.name == field.name)
                .ok_or(AiContractError::InvalidContextProvider)?;
            if !action_value_matches(&field.value, expected.value_type, None) {
                return Err(AiContractError::InvalidContextProvider);
            }
        }
        Ok(())
    }
}

/// Application-owned context query boundary. The app must enforce its own
/// access controls and return only fields authorized for this exact query.
pub trait AiContextProvider: Send + Sync {
    fn query(&self, query: AiContextQuery) -> Result<Vec<AiContextEntity>, AiClientError>;
}

fn action_value_matches(
    value: &AiActionValue,
    expected: AiActionValueType,
    max_length: Option<u16>,
) -> bool {
    match (value, expected) {
        (AiActionValue::Text(value), AiActionValueType::Text) => {
            !value.chars().any(char::is_control)
                && value.len() <= usize::from(max_length.unwrap_or(16_384))
        }
        (AiActionValue::Integer(_), AiActionValueType::Integer) => true,
        (AiActionValue::Number(value), AiActionValueType::Number) => {
            value.len() <= 64 && value.parse::<f64>().is_ok_and(f64::is_finite)
        }
        (AiActionValue::Boolean(_), AiActionValueType::Boolean) => true,
        _ => false,
    }
}
