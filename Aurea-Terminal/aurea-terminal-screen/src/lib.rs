// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Screen Model
// Copyright (C) 2026 Alessandro Ceccarelli

//! Renderer-independent terminal screen state.
//!
//! The crate owns cells, cursor, attributes, color interpretation, the active
//! grid and bounded scrollback. It does not own PTYs, VT byte parsing, fonts,
//! GPU resources, Wayland surfaces or UI widgets.

mod attributes;
mod cell;
mod color;
mod cursor;
mod grapheme;
mod grid;
mod layout;
mod metadata;
mod modes;
mod palette;
mod render_snapshot;
mod replies;
mod screen;
mod scrollback;
mod search;
mod search_options;
mod selection;
mod selection_expand;
mod shell_marks;
mod tabstops;
mod text;
mod viewport;

pub use attributes::{CellAttributes, UnderlineStyle};
pub use cell::{Cell, CellWidth};
pub use color::TerminalColor;
pub use cursor::Cursor;
pub(crate) use grid::Grid;
pub use grid::{GridError, MAX_GRID_CELLS};
pub use layout::{
    TerminalCellMetrics, TerminalCellPlacement, TerminalLayoutError, TerminalPixelRect,
    TerminalRenderLayout,
};
pub use metadata::{Hyperlink, TerminalMetadata};
pub use modes::{CursorShape, MouseEncoding, MouseTracking, TerminalModes};
pub use palette::{ResolvedCellStyle, TerminalPalette, TerminalRgba};
pub use render_snapshot::{TerminalRenderRow, TerminalRenderSnapshot};
pub use screen::TerminalScreen;
pub use scrollback::{DEFAULT_SCROLLBACK_BYTE_BUDGET, Scrollback};
pub use search::{SearchMatch, SearchPoint, SearchResults};
pub use search_options::SearchOptions;
pub use selection::{SelectionPoint, TerminalSelection};
pub use selection_expand::{select_line, select_word};
pub use shell_marks::ShellEvent;
pub use viewport::TerminalViewport;
