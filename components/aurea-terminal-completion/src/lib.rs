// SPDX-License-Identifier: GPL-3.0-or-later
//! Provider-based completion, independent from shell, UI, PTY and network.
//! Providers run on bounded application workers, never the terminal event loop.
mod candidate;
mod command_provider;
mod engine;
mod history_navigation;
mod history_provider;
mod history_store;
mod path_provider;
mod provider;
mod request;
mod settings;
mod shell_provider;
pub use candidate::{CompletionCandidate, CompletionKind, InsertMode};
pub use command_provider::PathCommandProvider;
pub use engine::{CompletionEngine, CompletionError, CompletionResult, ProviderDiagnostic};
pub use history_navigation::HistoryNavigator;
pub use history_provider::HistoryCompletionProvider;
pub use history_store::{HistoryEntry, RecordOutcome, SessionHistory};
pub use path_provider::FilesystemPathProvider;
pub use provider::{CompletionProvider, ProviderId, ProviderKind, ShellKind};
pub use request::{CompletionRequest, CursorPosition, ShellContext};
pub use settings::{CompletionSettings, MAX_COMPLETION_CANDIDATES};
pub use shell_provider::{
    MAX_SHELL_CANDIDATES, MAX_SHELL_FIELD_BYTES, ShellCompletionBackend, ShellCompletionProvider,
};
