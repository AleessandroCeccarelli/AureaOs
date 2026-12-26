// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Runtime
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinates independent terminal runtimes as user-visible tabs.
//!
//! Each tab owns its own PTY, parser, screen, history and completion state.
//! This manager contains no UI or renderer dependencies.

use std::fmt;
use std::path::Path;

use aurea_terminal_core::TerminalSize;

use crate::{
    RecordOutcome, TerminalPoll, TerminalPreferences, TerminalRuntime, TerminalRuntimeError,
};

/// Maximum number of live terminal tabs owned by one application window.
pub const MAX_TERMINAL_SESSIONS: usize = 16;

/// Stable identifier for one terminal tab during the manager's lifetime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TerminalSessionId(u64);

impl TerminalSessionId {
    /// Numeric value intended for stable frontend-side tab identity.
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// Errors produced while creating or managing terminal tabs.
#[derive(Debug)]
pub enum TerminalSessionManagerError {
    Runtime(TerminalRuntimeError),
    CapacityReached,
    IdentifierExhausted,
    UnknownSession(TerminalSessionId),
}

impl fmt::Display for TerminalSessionManagerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Runtime(error) => write!(formatter, "terminal tab creation: {error}"),
            Self::CapacityReached => write!(formatter, "maximum number of terminal tabs reached"),
            Self::IdentifierExhausted => write!(formatter, "terminal tab identifiers exhausted"),
            Self::UnknownSession(id) => write!(formatter, "unknown terminal tab {}", id.get()),
        }
    }
}

impl std::error::Error for TerminalSessionManagerError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Runtime(error) => Some(error),
            _ => None,
        }
    }
}

impl From<TerminalRuntimeError> for TerminalSessionManagerError {
    fn from(error: TerminalRuntimeError) -> Self {
        Self::Runtime(error)
    }
}

struct TerminalTab {
    id: TerminalSessionId,
    runtime: TerminalRuntime,
}

/// Renderer-independent information needed to present one terminal tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalTabSnapshot {
    pub id: TerminalSessionId,
    pub title: Option<String>,
    pub icon_name: Option<String>,
    pub working_directory: Option<String>,
    pub exit_code: Option<i32>,
    pub exit_signal: Option<i32>,
    pub is_active: bool,
}

/// Owns the live terminal tabs in one Aurea Terminal window.
///
/// The manager deliberately stores runtimes in display order. Closing the
/// active tab selects the tab now occupying its former position, or the
/// previous final tab when the closed tab was last.
pub struct TerminalSessionManager {
    tabs: Vec<TerminalTab>,
    active: Option<TerminalSessionId>,
    next_id: u64,
}

impl Default for TerminalSessionManager {
    fn default() -> Self {
        Self::new()
    }
}

impl TerminalSessionManager {
    pub const fn new() -> Self {
        Self {
            tabs: Vec::new(),
            active: None,
            next_id: 1,
        }
    }

    /// Start a new tab using the user's configured login shell.
    pub fn spawn_configured(
        &mut self,
        size: TerminalSize,
        scrollback_lines: usize,
    ) -> Result<TerminalSessionId, TerminalSessionManagerError> {
        self.ensure_capacity()?;
        let runtime = TerminalRuntime::spawn_configured(size, scrollback_lines)?;
        self.insert(runtime)
    }

    /// Start a tab in the working directory of the active tab.
    pub fn spawn_duplicate(
        &mut self,
        size: TerminalSize,
        preferences: &TerminalPreferences,
    ) -> Result<TerminalSessionId, TerminalSessionManagerError> {
        self.ensure_capacity()?;
        let directory = self.active().and_then(TerminalRuntime::working_directory);
        let runtime = TerminalRuntime::spawn_configured_in(
            size,
            preferences.scrollback_lines(),
            directory.as_deref(),
        )?;
        self.insert(runtime)
    }

    /// Start a tab using the shared application preferences.
    ///
    /// The scrollback budget is captured when the tab is created; changing
    /// application preferences later affects newly created tabs only.
    pub fn spawn_configured_with_preferences(
        &mut self,
        size: TerminalSize,
        preferences: &TerminalPreferences,
    ) -> Result<TerminalSessionId, TerminalSessionManagerError> {
        self.spawn_configured(size, preferences.scrollback_lines())
    }

    /// Start a tab with an explicit executable.
    pub fn spawn(
        &mut self,
        shell: &Path,
        size: TerminalSize,
        scrollback_lines: usize,
    ) -> Result<TerminalSessionId, TerminalSessionManagerError> {
        self.ensure_capacity()?;
        let runtime = TerminalRuntime::spawn(shell, size, scrollback_lines)?;
        self.insert(runtime)
    }

    /// Start an explicit executable using the shared application preferences.
    pub fn spawn_with_preferences(
        &mut self,
        shell: &Path,
        size: TerminalSize,
        preferences: &TerminalPreferences,
    ) -> Result<TerminalSessionId, TerminalSessionManagerError> {
        self.spawn(shell, size, preferences.scrollback_lines())
    }

    fn ensure_capacity(&self) -> Result<(), TerminalSessionManagerError> {
        if self.tabs.len() >= MAX_TERMINAL_SESSIONS {
            return Err(TerminalSessionManagerError::CapacityReached);
        }
        Ok(())
    }

    fn insert(
        &mut self,
        runtime: TerminalRuntime,
    ) -> Result<TerminalSessionId, TerminalSessionManagerError> {
        let next = self
            .next_id
            .checked_add(1)
            .ok_or(TerminalSessionManagerError::IdentifierExhausted)?;
        let id = TerminalSessionId(self.next_id);
        self.next_id = next;
        self.tabs.push(TerminalTab { id, runtime });
        self.active = Some(id);
        Ok(id)
    }

    /// Move a tab to a new display position without restarting its shell.
    ///
    /// The destination is clamped to the last valid position. The active tab
    /// remains the same session even when its position changes.
    pub fn reorder(
        &mut self,
        id: TerminalSessionId,
        destination: usize,
    ) -> Result<(), TerminalSessionManagerError> {
        let source = self
            .tabs
            .iter()
            .position(|tab| tab.id == id)
            .ok_or(TerminalSessionManagerError::UnknownSession(id))?;
        let tab = self.tabs.remove(source);
        let destination = destination.min(self.tabs.len());
        self.tabs.insert(destination, tab);
        Ok(())
    }

    /// Reset the emulator state of the active tab (modes, screen, history).
    pub fn reset_active(&mut self) -> Option<TerminalSessionId> {
        let id = self.active?;
        self.get_mut(id)?.reset_screen();
        Some(id)
    }

    /// Move the active tab one position left or right; false at either end.
    pub fn move_active(&mut self, forward: bool) -> bool {
        let Some(id) = self.active else { return false };
        let Some(position) = self.tabs.iter().position(|tab| tab.id == id) else {
            return false;
        };
        let destination = if forward {
            position + 1
        } else {
            match position.checked_sub(1) {
                Some(value) => value,
                None => return false,
            }
        };
        if destination >= self.tabs.len() {
            return false;
        }
        self.tabs.swap(position, destination);
        true
    }

    /// Ids of the tabs other than the active one (`right_only`: only those after it).
    pub fn other_ids(&self, right_only: bool) -> Vec<TerminalSessionId> {
        let Some(active) = self.active else {
            return Vec::new();
        };
        let position = self.tabs.iter().position(|tab| tab.id == active);
        self.tabs
            .iter()
            .enumerate()
            .filter(|(index, tab)| {
                tab.id != active && (!right_only || position.is_some_and(|at| *index > at))
            })
            .map(|(_, tab)| tab.id)
            .collect()
    }

    /// Change the selected tab. Returns an error instead of silently
    /// selecting a different tab when the supplied identity is stale.
    pub fn activate(&mut self, id: TerminalSessionId) -> Result<(), TerminalSessionManagerError> {
        if !self.tabs.iter().any(|tab| tab.id == id) {
            return Err(TerminalSessionManagerError::UnknownSession(id));
        }
        self.active = Some(id);
        Ok(())
    }

    /// Gracefully close a tab and update active-tab selection.
    ///
    /// The tab remains managed if runtime shutdown reports an error, allowing
    /// the caller to surface the failure and retry rather than losing access.
    pub fn close(&mut self, id: TerminalSessionId) -> Result<(), TerminalSessionManagerError> {
        let index = self
            .tabs
            .iter()
            .position(|tab| tab.id == id)
            .ok_or(TerminalSessionManagerError::UnknownSession(id))?;

        self.tabs[index].runtime.close()?;
        self.tabs.remove(index);

        if self.active == Some(id) {
            self.active = self
                .tabs
                .get(index)
                .or_else(|| {
                    index
                        .checked_sub(1)
                        .and_then(|previous| self.tabs.get(previous))
                })
                .map(|tab| tab.id);
        }
        Ok(())
    }

    /// Capture lightweight tab presentation data in display order.
    ///
    /// The snapshot owns its strings, so frontends can retain it after the
    /// manager is mutably borrowed again. Shell-provided titles are already
    /// bounded and sanitized by the terminal metadata parser.
    pub fn tab_snapshots(&self) -> Vec<TerminalTabSnapshot> {
        self.tabs
            .iter()
            .map(|tab| {
                let metadata = tab.runtime.metadata();
                let exit = tab.runtime.exit();
                TerminalTabSnapshot {
                    id: tab.id,
                    title: metadata.title().map(str::to_owned),
                    icon_name: metadata.icon_name().map(str::to_owned),
                    working_directory: metadata.working_directory().map(str::to_owned),
                    exit_code: exit.and_then(|status| status.code),
                    exit_signal: exit.and_then(|status| status.signal),
                    is_active: self.active == Some(tab.id),
                }
            })
            .collect()
    }

    pub fn active_id(&self) -> Option<TerminalSessionId> {
        self.active
    }

    pub fn len(&self) -> usize {
        self.tabs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }

    /// Tab identities in their current display order.
    pub fn session_ids(&self) -> impl ExactSizeIterator<Item = TerminalSessionId> + '_ {
        self.tabs.iter().map(|tab| tab.id)
    }

    pub fn get(&self, id: TerminalSessionId) -> Option<&TerminalRuntime> {
        self.tabs
            .iter()
            .find(|tab| tab.id == id)
            .map(|tab| &tab.runtime)
    }

    pub fn get_mut(&mut self, id: TerminalSessionId) -> Option<&mut TerminalRuntime> {
        self.tabs
            .iter_mut()
            .find(|tab| tab.id == id)
            .map(|tab| &mut tab.runtime)
    }

    /// Record a submitted command in the history belonging to its originating tab.
    ///
    /// Unknown or already-closed tabs are reported as `None`; history never
    /// falls through to the currently active tab.
    pub fn record_submitted_command(
        &self,
        id: TerminalSessionId,
        command: &str,
    ) -> Option<RecordOutcome> {
        self.get(id)
            .map(|runtime| runtime.record_submitted_command(command))
    }

    pub fn active(&self) -> Option<&TerminalRuntime> {
        self.active.and_then(|id| self.get(id))
    }

    pub fn active_mut(&mut self) -> Option<&mut TerminalRuntime> {
        let id = self.active?;
        self.get_mut(id)
    }

    /// Activate the next or previous tab in display order, wrapping at either end.
    /// Returns the active identity unchanged when fewer than two tabs exist.
    pub fn activate_relative(&mut self, forward: bool) -> Option<TerminalSessionId> {
        if self.tabs.is_empty() {
            self.active = None;
            return None;
        }
        let current = self
            .tabs
            .iter()
            .position(|tab| Some(tab.id) == self.active)
            .unwrap_or(0);
        let next = if forward {
            (current + 1) % self.tabs.len()
        } else {
            (current + self.tabs.len() - 1) % self.tabs.len()
        };
        let id = self.tabs[next].id;
        self.active = Some(id);
        Some(id)
    }

    /// Clear retained history for the active tab. Returns its identity when present.
    pub fn clear_active_scrollback(&mut self) -> Option<TerminalSessionId> {
        let id = self.active?;
        self.get_mut(id)?.clear_scrollback();
        Some(id)
    }

    /// Poll every tab with an independent event budget.
    ///
    /// Background tabs continue draining their PTYs, while one noisy process
    /// cannot consume another tab's budget. A failure in one tab is returned
    /// alongside the other results and does not prevent their polling.
    pub fn poll_all(
        &mut self,
        event_budget_per_session: usize,
    ) -> Vec<(
        TerminalSessionId,
        Result<TerminalPoll, TerminalRuntimeError>,
    )> {
        self.tabs
            .iter_mut()
            .map(|tab| (tab.id, tab.runtime.poll(event_budget_per_session)))
            .collect()
    }
}
