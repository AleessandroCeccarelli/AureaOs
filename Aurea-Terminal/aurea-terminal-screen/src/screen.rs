// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Screen Model
// Copyright (C) 2026 Alessandro Ceccarelli

//! Public screen facade and first-pass VT action interpreter.

use aurea_terminal_vt::VtAction;
use unicode_width::UnicodeWidthChar;

use crate::metadata::TerminalMetadata;
use crate::replies::ReplyQueue;
use crate::shell_marks::{MAX_PENDING_EVENTS, ShellEvent, ShellMark, parse_mark};
use crate::tabstops::TabStops;
use crate::text::cells_to_text;
use crate::{Cell, Grid, GridError, TerminalModes};

mod alternate;
mod csi;
mod escape;
mod execute;
mod private_modes;
mod reports;
mod sgr;

/// Stateful terminal screen with an independently bounded scrollback buffer.
#[derive(Debug, Clone)]
pub struct TerminalScreen {
    grid: Grid,
    inactive_grid: Option<Grid>,
    alternate_active: bool,
    modes: TerminalModes,
    tab_stops: TabStops,
    replies: ReplyQueue,
    metadata: TerminalMetadata,
    shell_events: Vec<ShellEvent>,
}

impl TerminalScreen {
    pub fn new(rows: usize, columns: usize, scrollback_lines: usize) -> Result<Self, GridError> {
        Ok(Self {
            grid: Grid::new(rows, columns, scrollback_lines)?,
            inactive_grid: None,
            alternate_active: false,
            modes: TerminalModes::default(),
            tab_stops: TabStops::new(columns),
            replies: ReplyQueue::default(),
            metadata: TerminalMetadata::default(),
            shell_events: Vec::new(),
        })
    }

    /// Command start/finish events since the last call, oldest first.
    pub fn take_shell_events(&mut self) -> Vec<ShellEvent> {
        std::mem::take(&mut self.shell_events)
    }

    fn apply_shell_mark(&mut self, params: &[Vec<u8>]) {
        let event = match parse_mark(params) {
            Some(ShellMark::PromptStart) => {
                self.grid.pending_prompt = true;
                None
            }
            Some(ShellMark::CommandStart) => Some(ShellEvent::CommandStarted),
            Some(ShellMark::CommandEnd { exit_code }) => {
                Some(ShellEvent::CommandFinished { exit_code })
            }
            Some(ShellMark::InputStart) | None => None,
        };
        if let Some(event) = event
            && self.shell_events.len() < MAX_PENDING_EVENTS
        {
            self.shell_events.push(event);
        }
    }

    pub fn rows(&self) -> usize {
        self.grid.rows()
    }
    pub fn columns(&self) -> usize {
        self.grid.columns()
    }
    pub fn cursor(&self) -> crate::Cursor {
        self.grid.cursor
    }
    pub fn cell(&self, row: usize, column: usize) -> Option<&Cell> {
        self.grid.cell(row, column)
    }
    pub fn cells(&self) -> &[Cell] {
        self.grid.cells()
    }
    pub fn scrollback(&self) -> &crate::Scrollback {
        &self.grid.scrollback
    }
    /// Approximate retained history allocation, excluding allocator overhead.
    pub fn scrollback_retained_bytes(&self) -> usize {
        self.grid.scrollback.retained_bytes()
    }
    /// Number of complete rows no longer available because of retention limits.
    pub fn scrollback_evicted_lines(&self) -> u64 {
        self.grid.scrollback.evicted_lines()
    }
    /// Approximate text/cell bytes no longer retained.
    pub fn scrollback_evicted_bytes(&self) -> u64 {
        self.grid.scrollback.evicted_bytes()
    }
    pub fn is_alternate_screen_active(&self) -> bool {
        self.alternate_active
    }
    pub fn application_cursor_mode(&self) -> bool {
        self.modes.application_cursor
    }
    pub fn bracketed_paste_mode(&self) -> bool {
        self.modes.bracketed_paste
    }
    /// Input, mouse, focus and presentation modes requested by the application.
    pub fn modes(&self) -> &TerminalModes {
        &self.modes
    }
    /// Remove and return bytes the terminal must send back to the application
    /// (device attributes, status and cursor-position reports).
    pub fn take_replies(&mut self) -> Vec<u8> {
        self.replies.take()
    }
    pub fn metadata(&self) -> &TerminalMetadata {
        &self.metadata
    }

    /// Capture an owned, renderer-neutral snapshot for a render pass.
    pub fn render_snapshot(&self) -> crate::TerminalRenderSnapshot {
        crate::TerminalRenderSnapshot::from_screen(self)
    }

    /// Export the visible grid from top to bottom, preserving blank rows.
    pub fn visible_text(&self) -> String {
        self.grid
            .cells()
            .chunks(self.columns())
            .map(cells_to_text)
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Export all currently retained scrollback followed by the visible grid.
    ///
    /// The result is complete for the data still retained by this screen.
    /// Lines evicted by the configured scrollback capacity cannot be recovered;
    /// callers should expose that retention boundary in any export UI.
    pub fn export_text(&self) -> String {
        let history = self.grid.scrollback.to_text();
        let visible = self.visible_text();
        if self.grid.scrollback.is_empty() {
            visible
        } else {
            format!("{history}\n{visible}")
        }
    }

    pub fn resize(&mut self, rows: usize, columns: usize) -> Result<(), GridError> {
        self.grid.resize(rows, columns)?;
        if let Some(inactive) = &mut self.inactive_grid {
            inactive.resize(rows, columns)?;
        }
        self.tab_stops.resize(columns);
        Ok(())
    }

    /// Discard retained scrollback without altering the visible grid or terminal modes.
    pub fn clear_scrollback(&mut self) {
        self.grid.scrollback.clear();
    }

    pub fn reset(&mut self) {
        if self.alternate_active
            && let Some(inactive) = &mut self.inactive_grid
        {
            std::mem::swap(&mut self.grid, inactive);
        }
        self.alternate_active = false;
        self.modes = TerminalModes::default();
        self.tab_stops.reset();
        self.replies.clear();
        self.grid.reset();
        if let Some(inactive) = &mut self.inactive_grid {
            inactive.reset();
        }
        // RIS resets terminal presentation metadata as well as screen modes.
        self.metadata = TerminalMetadata::default();
    }

    /// Apply one parsed protocol action to the terminal screen state.
    pub fn apply(&mut self, action: &VtAction) {
        match action {
            VtAction::Print(character) => self.print(*character),
            VtAction::Execute(byte) => self.execute(*byte),
            VtAction::Csi {
                params,
                intermediates,
                ignore,
                action,
            } => {
                if !ignore {
                    self.csi(params, intermediates, *action);
                }
            }
            VtAction::Escape {
                intermediates,
                ignore,
                byte,
            } => {
                if !ignore {
                    self.escape(intermediates, *byte);
                }
            }
            VtAction::Osc { params, .. } => {
                self.apply_shell_mark(params);
                self.metadata.apply_osc(params);
            }
            VtAction::DcsStart { .. } | VtAction::DcsPut(_) | VtAction::DcsEnd => {
                // DCS payloads are deliberately not executed by the screen model.
                // A dedicated, policy-checked feature module may consume them.
            }
        }
    }

    fn print(&mut self, character: char) {
        if self.modes.insert
            && let Some(width) = UnicodeWidthChar::width(character)
            && width > 0
        {
            self.grid.insert_chars(width);
        }
        self.grid.active_link = self
            .metadata
            .active_hyperlink()
            .map(|hyperlink| hyperlink.uri.clone());
        self.grid.write_char(character);
    }
}

#[cfg(test)]
#[path = "../tests/unit/screen_export_tests.rs"]
mod export_tests;

#[cfg(test)]
#[path = "../tests/unit/screen_edit_tests.rs"]
mod edit_tests;

#[cfg(test)]
#[path = "../tests/unit/screen_modes_tests.rs"]
mod modes_tests;

#[cfg(test)]
#[path = "../tests/unit/screen_reports_tests.rs"]
mod reports_tests;

#[cfg(test)]
#[path = "../tests/unit/screen_hyperlink_tests.rs"]
mod hyperlink_tests;
