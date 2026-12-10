// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Runtime
// Copyright (C) 2026 Alessandro Ceccarelli

//! Single command execution boundary shared by keyboard shortcuts, menus and
//! the command palette. UI-owned operations are returned as typed effects.

use std::fmt;

use aurea_desktop_api::clipboard::{ClipboardError, ClipboardReadStream};
use aurea_terminal_screen::TerminalSelection;

use aurea_terminal_core::TerminalSize;

use crate::{
    SearchResults, TerminalClipboard, TerminalCommand, TerminalPreferences, TerminalSessionId,
    TerminalSessionManager, TerminalSessionManagerError,
};

/// Operations that require the application frontend (selection, dialogs or window state).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalFrontendCommand {
    Copy,
    Paste,
    Find,
    ToggleFullscreen,
}

/// Concrete result of dispatching one semantic command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalCommandEffect {
    /// A runtime-owned tab operation completed.
    TabActivated(TerminalSessionId),
    /// Retained history was cleared; the visible grid remains unchanged.
    ScrollbackCleared(TerminalSessionId),
    /// Shared application preferences changed and should be persisted by the frontend.
    PreferencesChanged,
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

/// Clipboard-specific command adapters. Clipboard reads are deliberately
/// returned as streams: the caller must collect them on a worker, never on UI.
impl TerminalCommandDispatcher {
    /// Copy the active tab's selection through AureaOS's shared clipboard.
    pub fn copy_selection(
        sessions: &TerminalSessionManager,
        clipboard: &TerminalClipboard,
        selection: &TerminalSelection,
        include_scrollback: bool,
    ) -> Result<bool, ClipboardError> {
        let Some(runtime) = sessions.active() else {
            return Ok(false);
        };
        if include_scrollback {
            clipboard.copy_history_selection(selection, runtime.screen())
        } else {
            clipboard.copy_selection(selection, runtime.screen())
        }
    }

    /// Search visible output and retained scrollback in the active tab.
    pub fn find_output(
        sessions: &TerminalSessionManager,
        query: &str,
        case_sensitive: bool,
    ) -> Option<SearchResults> {
        sessions
            .active()
            .map(|runtime| runtime.search_output(query, case_sensitive))
    }

    /// Request clipboard text without blocking. Collect the returned stream on
    /// a worker with TerminalClipboard::collect_text.
    pub fn request_paste(
        clipboard: &TerminalClipboard,
    ) -> Result<ClipboardReadStream, ClipboardError> {
        clipboard.request_text_paste()
    }

    /// Deliver text collected from the clipboard worker to its originating tab.
    ///
    /// The caller must retain the session identity captured when the paste was
    /// requested. If that tab has closed, the text is discarded rather than
    /// redirected to whichever tab happens to be active.
    pub fn paste_text(
        sessions: &TerminalSessionManager,
        target: TerminalSessionId,
        text: &str,
    ) -> Result<bool, crate::TerminalRuntimeError> {
        let Some(runtime) = sessions.get(target) else {
            return Ok(false);
        };
        runtime.paste(text)?;
        Ok(true)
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
        preferences: &mut TerminalPreferences,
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
            C::NextTab => sessions
                .activate_relative(true)
                .map(TerminalCommandEffect::TabActivated)
                .unwrap_or(TerminalCommandEffect::NoActiveTab),
            C::PreviousTab => sessions
                .activate_relative(false)
                .map(TerminalCommandEffect::TabActivated)
                .unwrap_or(TerminalCommandEffect::NoActiveTab),
            C::Copy => TerminalCommandEffect::Frontend(F::Copy),
            C::Paste => TerminalCommandEffect::Frontend(F::Paste),
            C::Find => TerminalCommandEffect::Frontend(F::Find),
            C::ClearScrollback => sessions
                .clear_active_scrollback()
                .map(TerminalCommandEffect::ScrollbackCleared)
                .unwrap_or(TerminalCommandEffect::NoActiveTab),
            C::IncreaseFontSize => {
                preferences.increase_font_size();
                TerminalCommandEffect::PreferencesChanged
            }
            C::DecreaseFontSize => {
                preferences.decrease_font_size();
                TerminalCommandEffect::PreferencesChanged
            }
            C::ResetFontSize => {
                preferences.reset_font_size();
                TerminalCommandEffect::PreferencesChanged
            }
            C::ToggleFullscreen => TerminalCommandEffect::Frontend(F::ToggleFullscreen),
        };
        Ok(effect)
    }
}
