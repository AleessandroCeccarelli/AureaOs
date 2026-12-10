// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal render plan
// Copyright (C) 2026 Alessandro Ceccarelli

//! Renderer-neutral draw plan bridging terminal cells to AureaOS visual tokens.
//!
//! This module performs no font rasterization, GPU calls or Wayland dispatch.
//! It converts immutable screen snapshots into bounded, visible-row draw data;
//! a later renderer owns shaping, glyph atlas management and pixel output.

use aurea_terminal_screen::{
    CellWidth, TerminalPalette as ScreenPalette, TerminalRenderSnapshot, TerminalRgba,
};

use crate::{Color, TerminalPalette};

/// Visible portion of the combined history + live terminal grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderViewport {
    pub first_row: usize,
    pub visible_rows: usize,
}

impl RenderViewport {
    pub fn clamped(self, snapshot: &TerminalRenderSnapshot) -> Self {
        let visible_rows = self.visible_rows.min(snapshot.total_rows());
        let max_start = snapshot.total_rows().saturating_sub(visible_rows);
        Self {
            first_row: self.first_row.min(max_start),
            visible_rows,
        }
    }

    pub fn follow_bottom(snapshot: &TerminalRenderSnapshot, visible_rows: usize) -> Self {
        let visible_rows = visible_rows.min(snapshot.total_rows());
        Self {
            first_row: snapshot.total_rows().saturating_sub(visible_rows),
            visible_rows,
        }
    }
}

/// One resolved terminal cell ready for text shaping and rasterization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderCell {
    pub column: usize,
    pub text: String,
    pub width: CellWidth,
    pub foreground: Color,
    pub background: Color,
    pub bold: bool,
    pub faint: bool,
    pub italic: bool,
    pub underline: aurea_terminal_screen::UnderlineStyle,
    pub strike: bool,
    pub hidden: bool,
}

/// A row retains its absolute history coordinate for selection/search mapping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderRow {
    pub absolute_row: usize,
    pub is_history: bool,
    pub cells: Vec<RenderCell>,
}

/// Complete immutable draw plan for one terminal surface frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalRenderPlan {
    pub columns: usize,
    pub first_row: usize,
    pub rows: Vec<RenderRow>,
    pub cursor: Option<(usize, usize)>,
    pub background: Color,
    pub foreground: Color,
}

impl TerminalRenderPlan {
    pub fn from_snapshot(
        snapshot: &TerminalRenderSnapshot,
        viewport: RenderViewport,
        palette: TerminalPalette,
    ) -> Self {
        let viewport = viewport.clamped(snapshot);
        let screen_palette = to_screen_palette(palette);
        let end = viewport
            .first_row
            .saturating_add(viewport.visible_rows)
            .min(snapshot.total_rows());
        let rows = snapshot.rows()[viewport.first_row..end]
            .iter()
            .map(|row| {
                let cells = row
                    .cells()
                    .iter()
                    .enumerate()
                    .map(|(column, cell)| {
                        let style = screen_palette.resolve_style(cell.attributes);
                        RenderCell {
                            column,
                            text: cell.text.clone(),
                            width: cell.width,
                            foreground: from_screen_color(style.foreground),
                            background: from_screen_color(style.background),
                            bold: style.bold,
                            faint: cell.attributes.faint,
                            italic: style.italic,
                            underline: style.underline,
                            strike: style.strike,
                            hidden: style.hidden,
                        }
                    })
                    .collect();
                RenderRow {
                    absolute_row: row.index(),
                    is_history: row.is_history(),
                    cells,
                }
            })
            .collect();

        let cursor = if snapshot.cursor().visible {
            let row = snapshot.cursor_history_row();
            (row >= viewport.first_row && row < end)
                .then_some((row - viewport.first_row, snapshot.cursor().column))
        } else {
            None
        };

        Self {
            columns: snapshot.columns(),
            first_row: viewport.first_row,
            rows,
            cursor,
            background: palette.terminal_background,
            foreground: palette.terminal_foreground,
        }
    }
}

fn to_screen_palette(palette: TerminalPalette) -> ScreenPalette {
    let ansi = [
        Color::rgb(40, 42, 54),
        palette.terminal_red,
        palette.terminal_green,
        palette.terminal_yellow,
        palette.terminal_blue,
        palette.terminal_magenta,
        palette.terminal_cyan,
        palette.terminal_white,
        Color::rgb(98, 102, 118),
        Color::rgb(255, 110, 110),
        Color::rgb(110, 230, 145),
        Color::rgb(255, 215, 90),
        Color::rgb(115, 175, 255),
        Color::rgb(215, 145, 245),
        Color::rgb(110, 225, 225),
        Color::rgb(255, 255, 255),
    ];
    ScreenPalette {
        foreground: to_screen_color(palette.terminal_foreground),
        background: to_screen_color(palette.terminal_background),
        cursor: to_screen_color(palette.terminal_cursor),
        selection_foreground: TerminalRgba::rgb(255, 255, 255),
        selection_background: to_screen_color(palette.terminal_selection),
        ansi: ansi.map(to_screen_color),
    }
}

fn to_screen_color(color: Color) -> TerminalRgba {
    TerminalRgba {
        red: color.red,
        green: color.green,
        blue: color.blue,
        alpha: color.alpha,
    }
}

fn from_screen_color(color: TerminalRgba) -> Color {
    Color {
        red: color.red,
        green: color.green,
        blue: color.blue,
        alpha: color.alpha,
    }
}
