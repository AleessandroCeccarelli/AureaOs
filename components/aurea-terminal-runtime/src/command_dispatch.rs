// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Runtime
// Copyright (C) 2026 Alessandro Ceccarelli

//! Single command execution boundary shared by keyboard shortcuts, menus and
//! the command palette. UI-owned operations are returned as typed effects.

use std::fmt;

use aurea_terminal_core::TerminalSize;

use crate::{
    TerminalCommand, TerminalPreferences, TerminalSessionId, TerminalSessionManager,
    TerminalSessionManagerError,
};

/// Operations that require the application frontend (selection, dialogs or window state).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalFrontendCommand {
    Copy,
    Paste,
    Find,
    ClearScrollback,
    IncreaseFontSize,
    DecreaseFontSize,
    ResetFontSize,
    ToggleFullscreen,
}

/// Concrete result of dispatching one semantic command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalCommandEffect {
    /// A runtime-owned tab operation completed.
    TabActivated(TerminalSessionId),
    /// Retained history was cleared; the visible grid remains unchanged.
    ScrollbackCleared(TerminalSessionId),
    /// The final tab was closed; the frontend should close its application window.
    CloseWindow,
    /// The command is owned by the frontend and must be completed there.
    Frontend(TerminalFrontendCommand),
    /// No tab was available for an operation that requires one.
    NoActiveTab,
}

/// Errors from commands whose execution is owned by the runtime.
#[derive(Debug)]
pub enum TerminalCommandDispatchError {
    SessionManager(TerminalSessionManagerError),
}

impl fmt::Display for TerminalCommandDispatchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SessionManager(error) => write!(formatter, "terminal command: {error}"),
        }
    }
}

impl std::error::Error for TerminalCommandDispatchError {}

impl From<TerminalSessionManagerError> for TerminalCommandDispatchError {
    fn from(error: TerminalSessionManagerError) -> Self {
        Self::SessionManager(error)
    }
}

/// Executes runtime-owned commands and explicitly hands frontend-owned work
/// back to the caller. It contains no UI, renderer or clipboard implementation.
pub struct TerminalCommandDispatcher;

impl TerminalCommandDispatcher {
    pub fn dispatch(
        command: TerminalCommand,
        sessions: &mut TerminalSessionManager,
        size: TerminalSize,
        preferences: &TerminalPreferences,
    ) -> Result<TerminalCommandEffect, TerminalCommandDispatchError> {
        use TerminalCommand as C;
        use TerminalFrontendCommand as F;

        let effect = match command {
            C::NewTab => {
                let id = sessions.spawn_configured_with_preferences(size, preferences)?;
                TerminalCommandEffect::TabActivated(id)
            }
            C::CloseTab => {
                let Some(id) = sessions.active_id() else {
                    return Ok(TerminalCommandEffect::NoActiveTab);
                };
                sessions.close(id)?;
                match sessions.active_id() {
                    Some(active) => TerminalCommandEffect::TabActivated(active),
                    None => TerminalCommandEffect::CloseWindow,
                }
            }
            C::NextTab => sessions.activate_relative(true)
                .map(TerminalCommandEffect::TabActivated)
                .unwrap_or(TerminalCommandEffect::NoActiveTab),
            C::PreviousTab => sessions.activate_relative(false)
                .map(TerminalCommandEffect::TabActivated)
                .unwrap_or(TerminalCommandEffect::NoActiveTab),
            C::Copy => TerminalCommandEffect::Frontend(F::Copy),
            C::Paste => TerminalCommandEffect::Frontend(F::Paste),
            C::Find => TerminalCommandEffect::Frontend(F::Find),
            C::ClearScrollback => sessions.clear_active_scrollback()
                .map(TerminalCommandEffect::ScrollbackCleared)
                .unwrap_or(TerminalCommandEffect::NoActiveTab),
            C::IncreaseFontSize => TerminalCommandEffect::Frontend(F::IncreaseFontSize),
            C::DecreaseFontSize => TerminalCommandEffect::Frontend(F::DecreaseFontSize),
            C::ResetFontSize => TerminalCommandEffect::Frontend(F::ResetFontSize),
            C::ToggleFullscreen => TerminalCommandEffect::Frontend(F::ToggleFullscreen),
        };
        Ok(effect)
    }
}
