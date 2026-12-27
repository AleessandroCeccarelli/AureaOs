// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Runtime
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinates the PTY, VT parser and renderer-independent screen model.
//!
//! This crate is the application-facing session boundary. It deliberately
//! knows nothing about Wayland surfaces, widgets, fonts or GPU resources.

mod color_scheme;
mod command_dispatch;
mod input_outbox;
mod mouse;
mod preference_file;
mod preferences;
mod session_manager;
mod shortcuts;

pub use command_dispatch::{
    TerminalCommandDispatchError, TerminalCommandDispatcher, TerminalCommandEffect,
    TerminalFrontendCommand,
};

pub use mouse::{TerminalMouseAction, TerminalMouseButton, TerminalMouseEvent, encode_mouse};

pub use color_scheme::TerminalColorScheme;
pub use preference_file::{parse_preferences, render_preferences};
pub use preferences::{
    DEFAULT_TERMINAL_SCROLLBACK_LINES, MAX_TERMINAL_FONT_SIZE_TENTHS,
    MAX_TERMINAL_SCROLLBACK_LINES, MIN_TERMINAL_FONT_SIZE_TENTHS, TerminalCursorStyle,
    TerminalPreferences,
};

pub use shortcuts::{
    TERMINAL_COMMANDS, TerminalCommand, TerminalCommandDescriptor, TerminalKeyChord,
    TerminalMenuGroup, TerminalShortcutBinding, TerminalShortcutConflict, TerminalShortcutError,
    TerminalShortcutMap,
};

pub use session_manager::{
    MAX_TERMINAL_SESSIONS, TerminalSessionId, TerminalSessionManager, TerminalSessionManagerError,
    TerminalTabSnapshot,
};

use std::path::Path;
use std::sync::Mutex;

use aurea_terminal_completion::{
    CompletionEngine, FilesystemPathProvider, HistoryCompletionProvider, PathCommandProvider,
    SessionHistory,
};
pub use aurea_terminal_completion::{
    CompletionError, CompletionRequest, CompletionResult, CompletionSettings, HistoryEntry,
    HistoryNavigator, RecordOutcome,
};
use std::os::unix::process::ExitStatusExt;
use std::process::ExitStatus;

use aurea_terminal_core::{
    KeyCode, KeyModifiers, KeyboardMode, MAX_INPUT_CHUNK_BYTES, SessionError, SessionEvent,
    TerminalGeometry, TerminalSession, TerminalSize, encode_key, encode_paste,
};
use aurea_terminal_screen::{GridError, TerminalMetadata, TerminalRenderSnapshot, TerminalScreen};
pub use aurea_terminal_screen::{
    SearchMatch, SearchOptions, SearchPoint, SearchResults, ShellEvent,
};
use aurea_terminal_vt::{VtInputError, VtParser};

use input_outbox::InputOutbox;

/// Maximum number of PTY events processed by one non-blocking poll.
pub const DEFAULT_POLL_EVENT_BUDGET: usize = 32;
/// Hard upper bound so a caller cannot monopolize one compositor dispatch.
pub const MAX_POLL_EVENT_BUDGET: usize = 256;

/// A stable, renderer-independent process exit description.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminalExit {
    pub code: Option<i32>,
    pub signal: Option<i32>,
}

impl From<ExitStatus> for TerminalExit {
    fn from(status: ExitStatus) -> Self {
        Self {
            code: status.code(),
            signal: status.signal(),
        }
    }
}

/// Errors crossing the terminal runtime boundary.
#[derive(Debug)]
pub enum TerminalRuntimeError {
    Session(SessionError),
    Grid(GridError),
    Parser(VtInputError),
    Geometry(aurea_terminal_core::GeometryError),
}

impl std::fmt::Display for TerminalRuntimeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Session(error) => write!(formatter, "terminal session: {error}"),
            Self::Grid(error) => write!(formatter, "terminal screen: {error}"),
            Self::Parser(error) => write!(formatter, "terminal parser: {error}"),
            Self::Geometry(error) => write!(formatter, "terminal geometry: {error}"),
        }
    }
}

impl std::error::Error for TerminalRuntimeError {}

impl From<SessionError> for TerminalRuntimeError {
    fn from(error: SessionError) -> Self {
        Self::Session(error)
    }
}
impl From<GridError> for TerminalRuntimeError {
    fn from(error: GridError) -> Self {
        Self::Grid(error)
    }
}
impl From<VtInputError> for TerminalRuntimeError {
    fn from(error: VtInputError) -> Self {
        Self::Parser(error)
    }
}
impl From<aurea_terminal_core::GeometryError> for TerminalRuntimeError {
    fn from(error: aurea_terminal_core::GeometryError) -> Self {
        Self::Geometry(error)
    }
}

/// Result of one bounded, non-blocking runtime poll.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TerminalPoll {
    pub events_processed: usize,
    pub output_bytes: usize,
    pub actions_applied: usize,
    /// Whether this batch changed the renderable screen contents or geometry.
    pub screen_changed: bool,
    /// Monotonic screen generation observed after this batch, when available.
    pub screen_revision: u64,
    pub output_closed: bool,
    pub exit: Option<TerminalExit>,
    pub errors: Vec<String>,
    /// Shell command start/finish marks (OSC 133) seen in this batch.
    pub shell_events: Vec<ShellEvent>,
}

/// Owns one PTY process, its stateful VT parser and its terminal screen.
pub struct TerminalRuntime {
    session: TerminalSession,
    parser: VtParser,
    screen: TerminalScreen,
    screen_revision: u64,
    output_closed: bool,
    exit: Option<TerminalExit>,
    completion: CompletionEngine,
    completion_settings: CompletionSettings,
    history: SessionHistory,
    outbox: Mutex<InputOutbox>,
}

impl TerminalRuntime {
    fn keyboard_mode(&self) -> KeyboardMode {
        KeyboardMode {
            application_cursor: self.screen.application_cursor_mode(),
            bracketed_paste: self.screen.bracketed_paste_mode(),
        }
    }

    /// Start the user's configured login shell with a fresh screen model.
    pub fn spawn_configured(
        size: TerminalSize,
        scrollback_lines: usize,
    ) -> Result<Self, TerminalRuntimeError> {
        Self::spawn_inner(None, size, scrollback_lines)
    }

    /// Start an explicit executable. Useful for controlled app launch and tests.
    pub fn spawn(
        shell: &Path,
        size: TerminalSize,
        scrollback_lines: usize,
    ) -> Result<Self, TerminalRuntimeError> {
        Self::spawn_inner(Some(shell), size, scrollback_lines)
    }

    /// Start the login shell in `directory` (a duplicated tab keeps its place).
    pub fn spawn_configured_in(
        size: TerminalSize,
        scrollback_lines: usize,
        directory: Option<&Path>,
    ) -> Result<Self, TerminalRuntimeError> {
        Self::spawn_inner_in(None, size, scrollback_lines, directory)
    }

    /// Reset modes, screen and retained history, like the VT `RIS` sequence.
    pub fn reset_screen(&mut self) {
        self.screen.reset();
        self.screen.clear_scrollback();
        self.screen_revision = self.screen_revision.wrapping_add(1);
    }

    /// Current directory of the shell, when the system can tell.
    pub fn working_directory(&self) -> Option<std::path::PathBuf> {
        self.session.working_directory()
    }

    fn spawn_inner(
        shell: Option<&Path>,
        size: TerminalSize,
        scrollback_lines: usize,
    ) -> Result<Self, TerminalRuntimeError> {
        Self::spawn_inner_in(shell, size, scrollback_lines, None)
    }

    fn spawn_inner_in(
        shell: Option<&Path>,
        size: TerminalSize,
        scrollback_lines: usize,
        directory: Option<&Path>,
    ) -> Result<Self, TerminalRuntimeError> {
        let screen = TerminalScreen::new(
            usize::from(size.rows()),
            usize::from(size.columns()),
            scrollback_lines,
        )?;
        let session = match shell {
            Some(path) => TerminalSession::spawn_in(path, size, directory)?,
            None => TerminalSession::spawn_configured_in(size, directory)?,
        };
        let history = SessionHistory::default();
        let mut completion = CompletionEngine::new();
        completion
            .register(HistoryCompletionProvider::new(history.clone()))
            .expect("one history provider per terminal runtime");
        completion
            .register(PathCommandProvider::default())
            .expect("one PATH provider per terminal runtime");
        completion
            .register(FilesystemPathProvider::default())
            .expect("one filesystem provider per terminal runtime");

        Ok(Self {
            session,
            parser: VtParser::new(),
            screen,
            screen_revision: 0,
            output_closed: false,
            exit: None,
            completion,
            completion_settings: CompletionSettings::default(),
            history,
            outbox: Mutex::new(InputOutbox::default()),
        })
    }

    /// Queue keyboard or paste bytes without blocking the compositor thread.
    ///
    /// Input of any size is accepted: what the session queue cannot take yet
    /// waits in order and is handed over by later calls and by [`Self::poll`].
    pub fn send_input(&self, bytes: &[u8]) -> Result<(), TerminalRuntimeError> {
        let mut outbox = self.lock_outbox();
        if outbox.is_empty() && bytes.len() <= MAX_INPUT_CHUNK_BYTES {
            match self.session.send_input(bytes) {
                Ok(()) => return Ok(()),
                Err(SessionError::InputQueueFull) => {}
                Err(error) => return Err(error.into()),
            }
        }
        if !outbox.push(bytes) {
            return Err(SessionError::InputQueueFull.into());
        }
        outbox
            .flush(MAX_INPUT_CHUNK_BYTES, |chunk| {
                self.session.send_input(chunk)
            })
            .map_err(Into::into)
    }

    /// Bytes of input (typically a large paste) still waiting for the shell.
    pub fn pending_input_bytes(&self) -> usize {
        self.lock_outbox().pending()
    }

    fn lock_outbox(&self) -> std::sync::MutexGuard<'_, InputOutbox> {
        self.outbox
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Continue handing waiting input to the shell; a closed session drops it.
    fn flush_input(&self) -> Result<(), TerminalRuntimeError> {
        let mut outbox = self.lock_outbox();
        if outbox.is_empty() {
            return Ok(());
        }
        match outbox.flush(MAX_INPUT_CHUNK_BYTES, |chunk| {
            self.session.send_input(chunk)
        }) {
            Err(SessionError::SessionClosed) => {
                outbox.clear();
                Ok(())
            }
            other => other.map_err(Into::into),
        }
    }

    /// Resize both the visible grid and the child PTY.
    ///
    /// A candidate screen is resized first, then the PTY ioctl is applied.
    /// The live screen is replaced only after both operations succeed.
    pub fn resize(&mut self, size: TerminalSize) -> Result<(), TerminalRuntimeError> {
        let mut resized_screen = self.screen.clone();
        resized_screen.resize(usize::from(size.rows()), usize::from(size.columns()))?;
        self.session.resize(size)?;
        self.screen = resized_screen;
        self.screen_revision = self.screen_revision.wrapping_add(1);
        Ok(())
    }

    /// Resize from the exact physical surface and cell metrics used by rendering.
    pub fn resize_to_geometry(
        &mut self,
        geometry: TerminalGeometry,
    ) -> Result<(), TerminalRuntimeError> {
        let size = geometry.terminal_size();
        let mut resized_screen = self.screen.clone();
        resized_screen.resize(usize::from(size.rows()), usize::from(size.columns()))?;
        self.session.resize_to_geometry(geometry)?;
        self.screen = resized_screen;
        self.screen_revision = self.screen_revision.wrapping_add(1);
        Ok(())
    }

    /// Queue committed text from the active Wayland input method as UTF-8.
    ///
    /// This path is intentionally separate from logical key encoding: composed
    /// text, dead keys, IME candidates and Unicode input must not be reconstructed
    /// from physical key events or altered by terminal modifier handling.
    /// True while the shell asks for a password (echo off, line mode).
    pub fn password_prompt_active(&self) -> bool {
        self.session.password_prompt_active()
    }

    pub fn send_text(&self, text: &str) -> Result<(), TerminalRuntimeError> {
        self.send_input(text.as_bytes())
    }

    /// Encode a logical key using the modes most recently negotiated by the child.
    /// Super remains reserved for desktop shortcuts.
    pub fn send_key(
        &self,
        key: &KeyCode,
        modifiers: KeyModifiers,
    ) -> Result<(), TerminalRuntimeError> {
        let bytes = encode_key(key, modifiers, self.keyboard_mode());
        if !bytes.is_empty() {
            self.send_input(&bytes)?;
        }
        Ok(())
    }

    /// Report a pointer event when the application enabled mouse tracking.
    ///
    /// Returns whether the event was sent. When it was not, the frontend keeps
    /// the event for its own use (selection, scrolling, context menu).
    pub fn send_mouse(&self, event: &TerminalMouseEvent) -> Result<bool, TerminalRuntimeError> {
        let modes = self.screen.modes();
        match encode_mouse(event, modes.mouse_tracking, modes.mouse_encoding) {
            Some(bytes) => {
                self.send_input(&bytes)?;
                Ok(true)
            }
            None => Ok(false),
        }
    }

    /// Whether the application asked to receive pointer events.
    pub fn mouse_reporting_active(&self) -> bool {
        self.screen.modes().mouse_tracking != aurea_terminal_screen::MouseTracking::Off
    }

    /// Tell the application about window focus when it enabled focus reporting.
    pub fn send_focus(&self, focused: bool) -> Result<(), TerminalRuntimeError> {
        if self.screen.modes().focus_reporting {
            self.send_input(if focused { b"\x1b[I" } else { b"\x1b[O" })?;
        }
        Ok(())
    }

    /// Encode clipboard text according to the active bracketed-paste mode.
    pub fn paste(&self, text: &str) -> Result<(), TerminalRuntimeError> {
        self.send_input(&encode_paste(text, self.keyboard_mode()))
    }

    /// Process the default bounded batch of already-buffered PTY events.
    pub fn poll_pending(&mut self) -> Result<TerminalPoll, TerminalRuntimeError> {
        self.poll(DEFAULT_POLL_EVENT_BUDGET)
    }

    /// Process at most `event_budget` already-buffered PTY events.
    ///
    /// This method never waits for output. A zero budget is a no-op, allowing
    /// the caller to control frame-time work explicitly.
    pub fn poll(&mut self, event_budget: usize) -> Result<TerminalPoll, TerminalRuntimeError> {
        let mut update = TerminalPoll::default();
        self.flush_input()?;
        for _ in 0..event_budget.min(MAX_POLL_EVENT_BUDGET) {
            let Some(event) = self.session.try_recv() else {
                break;
            };
            update.events_processed += 1;
            match event {
                SessionEvent::Output(bytes) => {
                    update.output_bytes += bytes.len();
                    let actions = self.parser.advance(&bytes)?;
                    update.actions_applied += actions.len();
                    if !actions.is_empty() {
                        for action in actions {
                            self.screen.apply(&action);
                        }
                        update.screen_changed = true;
                        self.screen_revision = self.screen_revision.wrapping_add(1);
                        update.shell_events.extend(self.screen.take_shell_events());
                        let replies = self.screen.take_replies();
                        if !replies.is_empty()
                            && let Err(error) = self.send_input(&replies)
                        {
                            update.errors.push(format!("terminal reply: {error}"));
                        }
                    }
                }
                SessionEvent::OutputClosed => {
                    self.output_closed = true;
                    update.output_closed = true;
                }
                SessionEvent::OutputError(error) => {
                    update.errors.push(format!("PTY output: {error}"))
                }
                SessionEvent::InputError(error) => {
                    self.session.finish_input();
                    update.errors.push(format!("PTY input: {error}"));
                }
                SessionEvent::Exited(status) => {
                    self.session.finish_input();
                    let exit = TerminalExit::from(status);
                    self.exit = Some(exit);
                    update.exit = Some(exit);
                }
            }
        }

        if self.exit.is_none()
            && let Some(status) = self.session.try_wait()?
        {
            self.session.finish_input();
            let exit = TerminalExit::from(status);
            self.exit = Some(exit);
            update.exit = Some(exit);
        }
        update.screen_revision = self.screen_revision;
        Ok(update)
    }

    /// Clear retained history while preserving the visible terminal contents.
    pub fn clear_scrollback(&mut self) {
        self.screen.clear_scrollback();
        self.screen_revision = self.screen_revision.wrapping_add(1);
    }

    pub fn screen(&self) -> &TerminalScreen {
        &self.screen
    }
    pub fn screen_mut(&mut self) -> &mut TerminalScreen {
        &mut self.screen
    }

    /// Metadata advertised by the running shell/application through safe OSC
    /// sequences. The frontend may use this for the tab/window title and
    /// working-directory presentation; hyperlinks remain inert until clicked.
    pub fn metadata(&self) -> &TerminalMetadata {
        self.screen.metadata()
    }

    /// Record a command only after the user submits it. Sensitive-looking
    /// commands are rejected by the bounded, in-memory per-session history.
    pub fn record_submitted_command(&self, command: &str) -> RecordOutcome {
        self.history.record_submitted(command)
    }

    /// Return local and session-history suggestions for the current edit line.
    /// Providers are synchronous and bounded; callers should dispatch this
    /// method away from the compositor/UI event loop.
    pub fn complete(
        &self,
        request: &CompletionRequest,
    ) -> Result<CompletionResult, CompletionError> {
        self.completion.complete(request, &self.completion_settings)
    }

    /// Replace completion preferences for this terminal session.
    pub fn set_completion_settings(&mut self, settings: CompletionSettings) {
        self.completion_settings = settings;
    }

    pub fn completion_settings(&self) -> &CompletionSettings {
        &self.completion_settings
    }

    pub fn clear_history(&self) {
        self.history.clear();
    }

    pub fn history_len(&self) -> usize {
        self.history.len()
    }

    /// Search this tab's in-memory command history, newest matches first.
    /// The result limit is capped to keep UI requests predictably bounded.
    pub fn search_history(&self, query: &str, limit: usize) -> Vec<HistoryEntry> {
        self.history.search(query, limit.min(200))
    }

    /// Create an independent navigator for the active input line. The
    /// navigator snapshots matching history on first use and preserves its draft.
    pub fn history_navigator(&self) -> HistoryNavigator {
        HistoryNavigator::new()
    }

    /// Search visible output and retained scrollback without mutating the screen.
    /// The returned coordinates use oldest-first history rows and terminal columns.
    pub fn search_output(&self, query: &str, case_sensitive: bool) -> SearchResults {
        self.screen.search(query, case_sensitive)
    }

    /// Search with whole-word and regular-expression modes.
    pub fn search_output_with(&self, query: &str, options: SearchOptions) -> SearchResults {
        self.screen.search_with(query, options)
    }

    pub fn snapshot(&self) -> TerminalRenderSnapshot {
        self.screen.render_snapshot()
    }
    /// Generation of the renderable screen; changes only after content or geometry updates.
    pub fn screen_revision(&self) -> u64 {
        self.screen_revision
    }
    pub fn output_closed(&self) -> bool {
        self.output_closed
    }
    pub fn exit(&self) -> Option<TerminalExit> {
        self.exit
    }

    /// Begin bounded child-process shutdown. Dropping the runtime does the same.
    pub fn close(&mut self) -> Result<(), TerminalRuntimeError> {
        self.session.close()?;
        if self.exit.is_none()
            && let Some(status) = self.session.take_exit_status()
        {
            self.exit = Some(TerminalExit::from(status));
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "../tests/unit/lib_tests.rs"]
mod tests;
