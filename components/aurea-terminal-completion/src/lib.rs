// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Completion
// Copyright (C) 2026 Alessandro Ceccarelli

//! Provider-based command completion and suggestion orchestration.
//!
//! This crate is deliberately independent from the shell, UI, PTY and network.
//! Providers are called by a worker owned by the application; implementations
//! must not block the terminal event loop. AI integrations (Codex or others)
//! plug in through the same provider contract and remain opt-in.

mod candidate;
mod engine;
mod provider;
mod path_provider;
mod request;
mod settings;

pub use candidate::{CompletionCandidate, CompletionKind, InsertMode};
pub use engine::{CompletionEngine, CompletionError, CompletionResult};
pub use provider::{CompletionProvider, ProviderId, ProviderKind};
pub use path_provider::FilesystemPathProvider;
pub use request::{CompletionRequest, CursorPosition, ShellContext};
pub use settings::CompletionSettings;
