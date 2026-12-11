// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Runtime
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinates the PTY, VT parser and renderer-independent screen model.
//!
//! This crate is the application-facing session boundary. It deliberately
//! knows nothing about Wayland surfaces, widgets, fonts or GPU resources.

mod clipboard;
mod command_dispatch;
mod preferences;
mod session_manager;
mod shortcuts;

pub use command_dispatch::{
    TerminalCommandDispatchError, TerminalCommandDispatcher, TerminalCommandEffect,
    TerminalFrontendCommand,
};

pub use clipboard::{
    MAX_TERMINAL_CLIPBOARD_TEXT_BYTES, TERMINAL_CLIPBOARD_READ_TIMEOUT, TerminalClipboard,
};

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
    KeyCode, KeyModifiers, KeyboardMode, SessionError, SessionEvent, TerminalGeometry,
    TerminalSession, TerminalSize, encode_key, encode_paste,
};
use aurea_terminal_screen::{GridError, TerminalMetadata, TerminalRenderSnapshot, TerminalScreen};
pub use aurea_terminal_screen::{SearchMatch, SearchPoint, SearchResults};
use aurea_terminal_vt::{VtInputError, VtParser};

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

    fn spawn_inner(
        shell: Option<&Path>,
        size: TerminalSize,
        scrollback_lines: usize,
    ) -> Result<Self, TerminalRuntimeError> {
        let screen = TerminalScreen::new(
            usize::from(size.rows()),
            usize::from(size.columns()),
            scrollback_lines,
        )?;
        let session = match shell {
            Some(path) => TerminalSession::spawn(path, size)?,
            None => TerminalSession::spawn_configured(size)?,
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
        })
    }

    /// Queue keyboard or paste bytes without blocking the compositor thread.
    pub fn send_input(&self, bytes: &[u8]) -> Result<(), TerminalRuntimeError> {
        self.session.send_input(bytes)?;
        Ok(())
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
mod tests {
    use super::*;
    use aurea_terminal_core::TerminalSize;
    use aurea_terminal_vt::VtParser;

    fn apply_bytes(screen: &mut TerminalScreen, parser: &mut VtParser, bytes: &[u8]) {
        for action in parser.advance(bytes).unwrap() {
            screen.apply(&action);
        }
    }

    #[test]
    fn parser_and_screen_are_connected_without_a_renderer_dependency() {
        let mut parser = VtParser::new();
        let mut screen = TerminalScreen::new(2, 12, 4).unwrap();
        apply_bytes(&mut screen, &mut parser, b"hello\r\nworld");
        assert!(screen.visible_text().starts_with("hello"));
        assert!(screen.visible_text().contains("world"));
    }

    #[test]
    fn osc_window_title_is_exposed_as_safe_runtime_metadata() {
        let mut parser = VtParser::new();
        let mut screen = TerminalScreen::new(1, 24, 0).unwrap();
        apply_bytes(&mut screen, &mut parser, b"\x1b]0;Aurea Terminal\x07");

        assert_eq!(screen.metadata().title(), Some("Aurea Terminal"));
        assert_eq!(screen.metadata().icon_name(), Some("Aurea Terminal"));
    }

    #[test]
    fn split_escape_sequences_keep_parser_state_across_runtime_batches() {
        let mut parser = VtParser::new();
        let mut screen = TerminalScreen::new(1, 8, 0).unwrap();
        apply_bytes(&mut screen, &mut parser, b"\x1b[31");
        apply_bytes(&mut screen, &mut parser, b"mR");
        assert_eq!(screen.cell(0, 0).unwrap().text, "R");
        assert_eq!(
            screen.cell(0, 0).unwrap().attributes.foreground,
            aurea_terminal_screen::TerminalColor::Indexed(1)
        );
    }

    #[test]
    fn screen_protocol_modes_drive_keyboard_and_paste_encoding() {
        let mut parser = VtParser::new();
        let mut screen = TerminalScreen::new(1, 8, 0).unwrap();
        apply_bytes(&mut screen, &mut parser, b"\x1b[?1h\x1b[?2004h");
        let mode = KeyboardMode {
            application_cursor: screen.application_cursor_mode(),
            bracketed_paste: screen.bracketed_paste_mode(),
        };
        assert_eq!(
            encode_key(&KeyCode::Up, KeyModifiers::default(), mode),
            b"\x1bOA"
        );
        assert_eq!(encode_paste("dato", mode), b"\x1b[200~dato\x1b[201~");
        apply_bytes(&mut screen, &mut parser, b"\x1b[?1l\x1b[?2004l");
        assert!(!screen.application_cursor_mode());
        assert!(!screen.bracketed_paste_mode());
    }

    #[test]
    fn real_pty_session_round_trips_child_output_and_exit_status() {
        let size = TerminalSize::new(24, 80, 800, 384).unwrap();
        let mut runtime = TerminalRuntime::spawn(Path::new("/bin/sh"), size, 128).unwrap();
        runtime
            .send_input(b"printf 'AUREA_RUNTIME_OK\\n'; exit 7\n")
            .unwrap();

        for _ in 0..200 {
            runtime.poll_pending().unwrap();
            if runtime.exit().is_some() && runtime.output_closed() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }

        assert!(runtime.screen().export_text().contains("AUREA_RUNTIME_OK"));
        assert_eq!(runtime.exit().and_then(|exit| exit.code), Some(7));
        assert!(runtime.output_closed());
        assert!(runtime.send_input(b"must-not-be-queued").is_err());
    }

    #[test]
    fn large_pty_output_is_backpressured_without_losing_terminal_bytes() {
        const OUTPUT_BYTES: usize = 1024 * 1024;
        let size = TerminalSize::new(8, 80, 800, 128).unwrap();
        let mut runtime = TerminalRuntime::spawn(Path::new("/bin/sh"), size, 64).unwrap();
        runtime
            .send_input(b"head -c 1048576 /dev/zero | tr '\\000' 'x'; printf '\\nAUREA_BACK''PRESSURE_OK\\n'\n")
            .unwrap();

        let mut received_bytes = 0usize;
        for _ in 0..20_000 {
            let update = runtime.poll(4).unwrap();
            received_bytes = received_bytes.saturating_add(update.output_bytes);
            if received_bytes >= OUTPUT_BYTES
                && runtime
                    .screen()
                    .export_text()
                    .contains("AUREA_BACKPRESSURE_OK")
            {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }

        assert!(received_bytes >= OUTPUT_BYTES);
        assert!(
            runtime
                .screen()
                .export_text()
                .contains("AUREA_BACKPRESSURE_OK")
        );
        runtime.close().unwrap();
    }

    #[test]
    fn committed_text_is_forwarded_as_utf8_without_key_reencoding() {
        let size = TerminalSize::new(24, 80, 800, 384).unwrap();
        let mut runtime = TerminalRuntime::spawn(Path::new("/bin/sh"), size, 32).unwrap();
        runtime.send_text("printf 'AUREA_TEXT_è🙂\\n'").unwrap();
        runtime
            .send_key(&KeyCode::Enter, KeyModifiers::default())
            .unwrap();

        for _ in 0..200 {
            runtime.poll_pending().unwrap();
            if runtime.screen().export_text().contains("AUREA_TEXT_è🙂") {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }

        assert!(runtime.screen().export_text().contains("AUREA_TEXT_è🙂"));
        runtime.close().unwrap();
    }

    #[test]
    fn close_preserves_exit_status_when_child_exited_before_poll() {
        let size = TerminalSize::new(24, 80, 800, 384).unwrap();
        let mut runtime = TerminalRuntime::spawn(Path::new("/bin/sh"), size, 16).unwrap();
        runtime.send_input(b"exit 9\n").unwrap();

        // Observe process termination at the session boundary without
        // consuming the runtime's queued Exited event. This removes scheduler
        // timing from the test while preserving the close-before-runtime-poll
        // scenario the regression is intended to cover.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        loop {
            if runtime.session.try_wait().unwrap().is_some() {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "terminal child did not exit within the test deadline"
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        runtime.close().unwrap();

        assert_eq!(runtime.exit().and_then(|exit| exit.code), Some(9));
    }

    #[test]
    fn zero_budget_poll_does_not_advance_screen_revision() {
        let size = TerminalSize::new(24, 80, 0, 0).unwrap();
        let mut runtime = TerminalRuntime::spawn(Path::new("/bin/sh"), size, 16).unwrap();
        let revision = runtime.screen_revision();
        let update = runtime.poll(0).unwrap();
        assert!(!update.screen_changed);
        assert_eq!(update.screen_revision, revision);
        assert_eq!(runtime.screen_revision(), revision);
        runtime.close().unwrap();
    }

    #[test]
    fn default_poll_budget_is_bounded() {
        assert_eq!(DEFAULT_POLL_EVENT_BUDGET, 32);
        assert_eq!(MAX_POLL_EVENT_BUDGET, 256);
        let size = TerminalSize::new(24, 80, 0, 0).unwrap();
        assert_eq!(size.rows(), 24);
    }
}
