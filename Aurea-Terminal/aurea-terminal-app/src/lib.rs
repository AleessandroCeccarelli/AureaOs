// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Application
// Copyright (C) 2026 Alessandro Ceccarelli

//! Presentation-independent application controller for one Aurea Terminal
//! window. Owns tab orchestration, shared preferences, shortcuts, selection,
//! viewport state and the shared Clipboard bridge. A Wayland presentation
//! adapter can consume its snapshots and effects without owning PTYs.

use std::collections::HashMap;
use std::sync::{Arc, mpsc};
use std::thread;

use aurea_desktop_api::clipboard::{ApplicationClipboard, ClipboardError, ClipboardReadStream};
use aurea_terminal_core::{KeyCode, KeyModifiers, TerminalSize};
use aurea_terminal_runtime::{
    RecordOutcome, TerminalClipboard, TerminalCommand, TerminalCommandDispatchError,
    TerminalCommandDispatcher, TerminalCommandEffect, TerminalPoll, TerminalPreferences,
    TerminalRuntimeError, TerminalSessionId, TerminalSessionManager, TerminalSessionManagerError,
    TerminalShortcutMap, TerminalTabSnapshot,
};
use aurea_terminal_screen::{
    SearchResults, TerminalRenderSnapshot, TerminalSelection, TerminalViewport,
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
    fn from(error: TerminalSessionManagerError) -> Self {
        Self::Sessions(error)
    }
}
impl From<TerminalCommandDispatchError> for TerminalApplicationError {
    fn from(error: TerminalCommandDispatchError) -> Self {
        Self::Dispatch(error)
    }
}

/// Per-tab presentation state; terminal process and screen remain in Runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminalTabPresentationState {
    pub selection: Option<TerminalSelection>,
    pub viewport: TerminalViewport,
}

/// A paste request is pinned to the tab that was active when the user invoked it.
pub struct TerminalPasteRequest {
    target: TerminalSessionId,
    stream: ClipboardReadStream,
}

/// Clipboard text collected off the UI thread, still targeted at its originating tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalPastePayload {
    pub target: TerminalSessionId,
    pub text: String,
}

impl TerminalPasteRequest {
    /// Collect clipboard chunks on a dedicated worker and return a receiver
    /// that the UI can poll without blocking its event loop.
    pub fn collect_on_worker(
        self,
    ) -> std::io::Result<mpsc::Receiver<Result<TerminalPastePayload, ClipboardError>>> {
        let (sender, receiver) = mpsc::sync_channel(1);
        thread::Builder::new()
            .name("aurea-terminal-clipboard-paste".into())
            .spawn(move || {
                let result =
                    TerminalClipboard::collect_text(self.stream).map(|text| TerminalPastePayload {
                        target: self.target,
                        text,
                    });
                let _ = sender.send(result);
            })?;
        Ok(receiver)
    }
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

    /// Attach the capability-checked shared Clipboard API. No private service is created.
    pub fn attach_clipboard(&mut self, provider: Arc<dyn ApplicationClipboard>) {
        self.clipboard = Some(TerminalClipboard::new(provider));
    }

    /// Start the first configured login-shell tab.
    pub fn start(&mut self) -> Result<TerminalSessionId, TerminalApplicationError> {
        self.new_tab()
    }

    pub fn new_tab(&mut self) -> Result<TerminalSessionId, TerminalApplicationError> {
        let id = self
            .sessions
            .spawn_configured_with_preferences(self.size, &self.preferences)?;
        self.presentation.insert(
            id,
            TerminalTabPresentationState {
                selection: None,
                viewport: TerminalViewport::new(),
            },
        );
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

    pub fn shortcuts(&self) -> &TerminalShortcutMap {
        &self.shortcuts
    }
    pub fn shortcuts_mut(&mut self) -> &mut TerminalShortcutMap {
        &mut self.shortcuts
    }
    pub fn preferences(&self) -> &TerminalPreferences {
        &self.preferences
    }
    pub fn preferences_mut(&mut self) -> &mut TerminalPreferences {
        &mut self.preferences
    }
    pub fn active_session_id(&self) -> Option<TerminalSessionId> {
        self.sessions.active_id()
    }
    pub fn tab_snapshots(&self) -> Vec<TerminalTabSnapshot> {
        self.sessions.tab_snapshots()
    }

    /// Record a command after submission, against the tab that submitted it.
    ///
    /// The caller captures the session ID when the input is submitted. This
    /// keeps history isolated if the user switches tabs before delivery.
    pub fn record_submitted_command(
        &self,
        session: TerminalSessionId,
        command: &str,
    ) -> Option<RecordOutcome> {
        self.sessions.record_submitted_command(session, command)
    }

    /// Select a tab by its stable identity.
    pub fn activate_tab(
        &mut self,
        id: TerminalSessionId,
    ) -> Result<(), TerminalSessionManagerError> {
        self.sessions.activate(id)
    }

    /// Reorder a tab without restarting its PTY or losing its presentation state.
    pub fn reorder_tab(
        &mut self,
        id: TerminalSessionId,
        destination: usize,
    ) -> Result<(), TerminalSessionManagerError> {
        self.sessions.reorder(id, destination)
    }

    /// Renderer-neutral frame input for the active tab.
    pub fn active_render_snapshot(&self) -> Option<TerminalRenderSnapshot> {
        self.sessions.active().map(|runtime| runtime.snapshot())
    }

    /// Total rows in the combined scrollback and visible grid for viewport layout.
    pub fn active_total_rows(&self) -> Option<usize> {
        self.sessions.active().map(|runtime| {
            runtime
                .screen()
                .scrollback()
                .len()
                .saturating_add(runtime.screen().rows())
        })
    }

    /// Store selection for a specific tab, including background-tab state.
    pub fn set_tab_selection(
        &mut self,
        id: TerminalSessionId,
        selection: Option<TerminalSelection>,
    ) {
        if let Some(state) = self.presentation.get_mut(&id) {
            state.selection = selection;
        }
    }

    /// Resize all live sessions using the latest window-derived PTY geometry.
    /// The caller supplies validated character and pixel dimensions.
    pub fn resize(
        &mut self,
        size: TerminalSize,
    ) -> Vec<(TerminalSessionId, Result<(), TerminalRuntimeError>)> {
        self.size = size;
        self.sessions
            .session_ids()
            .collect::<Vec<_>>()
            .into_iter()
            .filter_map(|id| {
                self.sessions
                    .get_mut(id)
                    .map(|runtime| (id, runtime.resize(size)))
            })
            .collect()
    }

    /// Drain bounded PTY output for every tab. Each tab receives its own budget.
    pub fn poll(
        &mut self,
        event_budget_per_tab: usize,
    ) -> Vec<(
        TerminalSessionId,
        Result<TerminalPoll, TerminalRuntimeError>,
    )> {
        self.sessions.poll_all(event_budget_per_tab)
    }

    pub fn set_selection(&mut self, selection: Option<TerminalSelection>) {
        if let Some(id) = self.sessions.active_id()
            && let Some(state) = self.presentation.get_mut(&id)
        {
            state.selection = selection;
        }
    }

    pub fn selection(&self, id: TerminalSessionId) -> Option<TerminalSelection> {
        self.presentation.get(&id).and_then(|state| state.selection)
    }

    pub fn viewport(&self, id: TerminalSessionId) -> Option<TerminalViewport> {
        self.presentation.get(&id).map(|state| state.viewport)
    }

    pub fn scroll_viewport(
        &mut self,
        id: TerminalSessionId,
        rows: isize,
        total_rows: usize,
        viewport_rows: usize,
    ) {
        let Some(state) = self.presentation.get_mut(&id) else {
            return;
        };
        if rows < 0 {
            state
                .viewport
                .scroll_up(rows.unsigned_abs(), total_rows, viewport_rows);
        } else {
            state.viewport.scroll_down(rows as usize);
        }
        state.viewport.clamp(total_rows, viewport_rows);
    }

    /// Copy the active selection through the shared provider.
    pub fn copy_selection(&self, include_scrollback: bool) -> Result<bool, ClipboardError> {
        let Some(id) = self.sessions.active_id() else {
            return Ok(false);
        };
        let Some(selection) = self.selection(id) else {
            return Ok(false);
        };
        let Some(clipboard) = &self.clipboard else {
            return Err(ClipboardError::ProviderUnavailable);
        };
        let runtime = self
            .sessions
            .active()
            .ok_or(ClipboardError::ProviderUnavailable)?;
        if include_scrollback {
            clipboard.copy_history_selection(&selection, runtime.screen())
        } else {
            clipboard.copy_selection(&selection, runtime.screen())
        }
    }

    /// Begin paste without blocking. Collect this stream on a worker.
    pub fn request_paste(&self) -> Result<TerminalPasteRequest, ClipboardError> {
        let target = self
            .sessions
            .active_id()
            .ok_or(ClipboardError::ProviderUnavailable)?;
        let stream = self
            .clipboard
            .as_ref()
            .ok_or(ClipboardError::ProviderUnavailable)?
            .request_text_paste()?;
        Ok(TerminalPasteRequest { target, stream })
    }

    /// Deliver worker-collected text to the tab that originally requested it.
    /// If that tab has since closed, no other tab receives the clipboard data.
    pub fn deliver_paste(
        &self,
        payload: TerminalPastePayload,
    ) -> Result<bool, TerminalRuntimeError> {
        TerminalCommandDispatcher::paste_text(&self.sessions, payload.target, &payload.text)
    }

    pub fn search_active_output(&self, query: &str, case_sensitive: bool) -> Option<SearchResults> {
        self.sessions
            .active()
            .map(|runtime| runtime.search_output(query, case_sensitive))
    }

    pub fn set_active_viewport_to_row(
        &mut self,
        row: usize,
        total_rows: usize,
        viewport_rows: usize,
    ) {
        if let Some(id) = self.sessions.active_id()
            && let Some(state) = self.presentation.get_mut(&id)
        {
            state.viewport.scroll_to_row(row, total_rows, viewport_rows);
        }
    }

    pub fn close_tab(&mut self, id: TerminalSessionId) -> Result<(), TerminalApplicationError> {
        self.sessions.close(id)?;
        self.presentation.remove(&id);
        self.reconcile_presentation_state();
        Ok(())
    }

    /// Close all sessions before the native window is destroyed.
    pub fn close_all(
        &mut self,
    ) -> Vec<(TerminalSessionId, Result<(), TerminalSessionManagerError>)> {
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
        self.presentation
            .retain(|id, _| self.sessions.get(*id).is_some());
        for id in self.sessions.session_ids() {
            self.presentation
                .entry(id)
                .or_insert(TerminalTabPresentationState {
                    selection: None,
                    viewport: TerminalViewport::new(),
                });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn application_starts_with_safe_defaults_and_no_live_tabs() {
        let app = AureaTerminalApplication::new(TerminalSize::default());
        assert_eq!(app.preferences().font_size_tenths(), 120);
        assert!(app.tab_snapshots().is_empty());
        assert_eq!(app.active_session_id(), None);
    }

    #[test]
    fn super_shortcuts_remain_owned_by_the_desktop() {
        let mut app = AureaTerminalApplication::new(TerminalSize::default());
        let result = app
            .resolve_shortcut(
                &KeyCode::Character("a".into()),
                KeyModifiers {
                    super_key: true,
                    ..KeyModifiers::default()
                },
            )
            .unwrap();
        assert!(result.is_none());
    }

    #[test]
    fn unmatched_control_c_is_left_for_the_shell_input_path() {
        let mut app = AureaTerminalApplication::new(TerminalSize::default());
        let result = app
            .resolve_shortcut(
                &KeyCode::Character("c".into()),
                KeyModifiers {
                    control: true,
                    ..KeyModifiers::default()
                },
            )
            .unwrap();
        assert!(result.is_none());
    }
}
