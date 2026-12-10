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
mod grid;
mod grapheme;
mod metadata;
mod screen;
mod search;
mod scrollback;
mod selection;
mod render_snapshot;
mod palette;
mod layout;
mod text;
mod viewport;

pub use attributes::{CellAttributes, UnderlineStyle};
pub use cell::{Cell, CellWidth};
pub use color::TerminalColor;
pub use cursor::Cursor;
pub(crate) use grid::Grid;
pub use grid::{GridError, MAX_GRID_CELLS};
pub use metadata::{Hyperlink, TerminalMetadata};
pub use screen::TerminalScreen;
pub use search::{SearchMatch, SearchPoint, SearchResults};
pub use scrollback::{DEFAULT_SCROLLBACK_BYTE_BUDGET, Scrollback};
pub use selection::{SelectionPoint, TerminalSelection};
pub use render_snapshot::{TerminalRenderRow, TerminalRenderSnapshot};
pub use palette::{ResolvedCellStyle, TerminalPalette, TerminalRgba};
pub use layout::{TerminalCellMetrics, TerminalCellPlacement, TerminalLayoutError, TerminalPixelRect, TerminalRenderLayout};
pub use viewport::TerminalViewport;
