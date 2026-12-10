// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Application
// Copyright (C) 2026 Alessandro Ceccarelli

//! Presentation-independent application controller for one Aurea Terminal
//! window. Owns tab orchestration, shared preferences, shortcuts, selection,
//! viewport state and the shared Clipboard bridge. A Wayland presentation
//! adapter can consume its snapshots and effects without owning PTYs.

use std::collections::HashMap;
use std::sync::Arc;

use aurea_desktop_api::clipboard::{ClipboardError, ClipboardProvider, ClipboardReadStream};
use aurea_terminal_core::{KeyCode, KeyModifiers, TerminalSize};
use aurea_terminal_screen::{SearchResults, SelectionPoint, TerminalSelection, TerminalViewport};
use aurea_terminal_runtime::{
    TerminalClipboard, TerminalCommand, TerminalCommandDispatchError,
    TerminalCommandDispatcher, TerminalCommandEffect, TerminalPreferences,
    TerminalSessionId, TerminalSessionManager, TerminalSessionManagerError,
    TerminalShortcutMap, TerminalTabSnapshot, TerminalPoll, TerminalRuntimeError,
};

/// Errors produced while creating or closing application tabs.
#[derive(Debug)]
pub enum TerminalApplicationError {
    Sessions(TerminalSessionManagerError),
    Dispatch(TerminalCommandDispatchError),
}

impl std::fmt::Display for TerminalApplicationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Sessions(error) => write!(f, "terminal application: {error}"),
            Self::Dispatch(error) => write!(f, "terminal application command: {error}"),
        }
    }
}

impl std::error::Error for TerminalApplicationError {}

impl From<TerminalSessionManagerError> for TerminalApplicationError {
    fn from(error: TerminalSessionManagerError) -> Self { Self::Sessions(error) }
}
impl From<TerminalCommandDispatchError> for TerminalApplicationError {
    fn from(error: TerminalCommandDispatchError) -> Self { Self::Dispatch(error) }
}

/// Per-tab presentation state; terminal process and screen remain in Runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminalTabPresentationState {
    pub selection: Option<TerminalSelection>,
    pub viewport: TerminalViewport,
}

/// One application controller corresponds to one native terminal window.
pub struct AureaTerminalApplication {
    sessions: TerminalSessionManager,
    preferences: TerminalPreferences,
    shortcuts: TerminalShortcutMap,
    presentation: HashMap<TerminalSessionId, TerminalTabPresentationState>,
    clipboard: Option<TerminalClipboard>,
    size: TerminalSize,
}

impl AureaTerminalApplication {
    /// Create an empty application controller with canonical preferences.
    pub fn new(size: TerminalSize) -> Self {
        Self {
            sessions: TerminalSessionManager::new(),
            preferences: TerminalPreferences::default(),
            shortcuts: TerminalShortcutMap::default(),
            presentation: HashMap::new(),
            clipboard: None,
            size,
        }
    }

    /// Attach the Shell-owned clipboard provider. No private clipboard is created.
    pub fn attach_clipboard(&mut self, provider: Arc<dyn ClipboardProvider>) {
        self.clipboard = Some(TerminalClipboard::new(provider));
    }

    /// Start the first configured login-shell tab.
    pub fn start(&mut self) -> Result<TerminalSessionId, TerminalApplicationError> {
        self.new_tab()
    }

    pub fn new_tab(&mut self) -> Result<TerminalSessionId, TerminalApplicationError> {
        let id = self.sessions.spawn_configured_with_preferences(self.size, &self.preferences)?;
        self.presentation.insert(id, TerminalTabPresentationState {
            selection: None,
            viewport: TerminalViewport::new(),
        });
        Ok(id)
    }

    /// Dispatch one semantic command through the single runtime dispatcher.
    pub fn dispatch(
        &mut self,
        command: TerminalCommand,
    ) -> Result<TerminalCommandEffect, TerminalApplicationError> {
        let effect = TerminalCommandDispatcher::dispatch(
            command,
            &mut self.sessions,
            self.size,
            &mut self.preferences,
        )?;
        self.reconcile_presentation_state();
        Ok(effect)
    }

    /// Resolve a keyboard chord. Unmatched chords remain available to the PTY
    /// input adapter; Super is never claimed by this application.
    pub fn resolve_shortcut(
        &mut self,
        key: &KeyCode,
        modifiers: KeyModifiers,
    ) -> Result<Option<TerminalCommandEffect>, TerminalApplicationError> {
        let Some(command) = self.shortcuts.resolve(key, modifiers) else {
            return Ok(None);
        };
        self.dispatch(command).map(Some)
    }

    pub fn shortcuts(&self) -> &TerminalShortcutMap { &self.shortcuts }
    pub fn shortcuts_mut(&mut self) -> &mut TerminalShortcutMap { &mut self.shortcuts }
    pub fn preferences(&self) -> &TerminalPreferences { &self.preferences }
    pub fn preferences_mut(&mut self) -> &mut TerminalPreferences { &mut self.preferences }
    pub fn active_session_id(&self) -> Option<TerminalSessionId> { self.sessions.active_id() }
    pub fn tab_snapshots(&self) -> Vec<TerminalTabSnapshot> { self.sessions.tab_snapshots() }

    /// Resize all live sessions using the latest window-derived PTY geometry.
    /// The caller supplies validated character and pixel dimensions.
    pub fn resize(&mut self, size: TerminalSize) -> Vec<(TerminalSessionId, Result<(), TerminalRuntimeError>)> {
        self.size = size;
        self.sessions.session_ids().collect::<Vec<_>>().into_iter().map(|id| {
            let result = self.sessions.get_mut(id)
                .ok_or_else(|| TerminalRuntimeError::Session(
                    // A stale ID is impossible while this method owns the manager.
                    aurea_terminal_core::SessionError::Closed,
                ))
                .and_then(|runtime| runtime.resize(size));
            (id, result)
        }).collect()
    }

    /// Drain bounded PTY output for every tab. Each tab receives its own budget.
    pub fn poll(&mut self, event_budget_per_tab: usize)
        -> Vec<(TerminalSessionId, Result<TerminalPoll, TerminalRuntimeError>)>
    {
        self.sessions.poll_all(event_budget_per_tab)
    }

    pub fn set_selection(&mut self, selection: Option<TerminalSelection>) {
        if let Some(id) = self.sessions.active_id() {
            if let Some(state) = self.presentation.get_mut(&id) {
                state.selection = selection;
            }
        }
    }

    pub fn selection(&self, id: TerminalSessionId) -> Option<TerminalSelection> {
        self.presentation.get(&id).and_then(|state| state.selection)
    }

    pub fn viewport(&self, id: TerminalSessionId) -> Option<TerminalViewport> {
        self.presentation.get(&id).map(|state| state.viewport)
    }

    pub fn scroll_viewport(&mut self, id: TerminalSessionId, rows: isize, total_rows: usize, viewport_rows: usize) {
        let Some(state) = self.presentation.get_mut(&id) else { return; };
        if rows < 0 {
            state.viewport.scroll_up(rows.unsigned_abs(), total_rows, viewport_rows);
        } else {
            state.viewport.scroll_down(rows as usize);
        }
        state.viewport.clamp(total_rows, viewport_rows);
    }

    /// Copy the active selection through the shared provider.
    pub fn copy_selection(&self, include_scrollback: bool) -> Result<bool, ClipboardError> {
        let Some(id) = self.sessions.active_id() else { return Ok(false); };
        let Some(selection) = self.selection(id) else { return Ok(false); };
        let Some(clipboard) = &self.clipboard else { return Err(ClipboardError::ProviderUnavailable); };
        let runtime = self.sessions.active().ok_or(ClipboardError::ProviderUnavailable)?;
        if include_scrollback {
            clipboard.copy_history_selection(&selection, runtime.screen())
        } else {
            clipboard.copy_selection(&selection, runtime.screen())
        }
    }

    /// Begin paste without blocking. Collect this stream on a worker.
    pub fn request_paste(&self) -> Result<ClipboardReadStream, ClipboardError> {
        self.clipboard.as_ref()
            .ok_or(ClipboardError::ProviderUnavailable)?
            .request_text_paste()
    }

    /// Deliver text collected on a worker to the active PTY.
    pub fn paste_collected_text(&self, text: &str) -> Result<bool, TerminalRuntimeError> {
        let Some(runtime) = self.sessions.active() else { return Ok(false); };
        runtime.paste(text)?;
        Ok(true)
    }

    pub fn search_active_output(&self, query: &str, case_sensitive: bool) -> Option<SearchResults> {
        self.sessions.active().map(|runtime| runtime.search_output(query, case_sensitive))
    }

    pub fn set_active_viewport_to_row(
        &mut self,
        row: usize,
        total_rows: usize,
        viewport_rows: usize,
    ) {
        if let Some(id) = self.sessions.active_id() {
            if let Some(state) = self.presentation.get_mut(&id) {
                state.viewport.scroll_to_row(row, total_rows, viewport_rows);
            }
        }
    }

    pub fn close_tab(&mut self, id: TerminalSessionId) -> Result<(), TerminalApplicationError> {
        self.sessions.close(id)?;
        self.presentation.remove(&id);
        self.reconcile_presentation_state();
        Ok(())
    }

    /// Close all sessions before the native window is destroyed.
    pub fn close_all(&mut self) -> Vec<(TerminalSessionId, Result<(), TerminalSessionManagerError>)> {
        let ids = self.sessions.session_ids().collect::<Vec<_>>();
        let mut results = Vec::with_capacity(ids.len());
        for id in ids {
            let result = self.sessions.close(id);
            if result.is_ok() {
                self.presentation.remove(&id);
            }
            results.push((id, result));
        }
        results
    }

    fn reconcile_presentation_state(&mut self) {
        self.presentation.retain(|id, _| self.sessions.get(*id).is_some());
        for id in self.sessions.session_ids() {
            self.presentation.entry(id).or_insert(TerminalTabPresentationState {
                selection: None,
                viewport: TerminalViewport::new(),
            });
        }
    }
}
