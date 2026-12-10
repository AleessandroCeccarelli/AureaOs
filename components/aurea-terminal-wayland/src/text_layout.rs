// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal row/run text contract
// Copyright (C) 2026 Alessandro Ceccarelli

//! Aurea-owned contract between the terminal cell grid and a private font backend.
//!
//! The terminal grid remains authoritative. A backend receives contiguous,
//! style-homogeneous cell runs and returns glyphs positioned in run-local
//! 26.6 fixed-point pixel coordinates. It never owns terminal cursor,
//! selection, cell backgrounds, row wrapping or window geometry.

use crate::{Color, GlyphBitmap};

/// Maximum number of leading cells accepted in one shaping run.
pub const MAX_TEXT_RUN_CELLS: usize = 4096;
/// Maximum UTF-8 bytes accepted in one shaping run (1 MiB).
pub const MAX_TEXT_RUN_BYTES: usize = 1024 * 1024;
/// Maximum glyph images returned for one shaping run.
pub const MAX_SHAPED_GLYPHS: usize = 16_384;
/// Maximum combined bitmap storage returned for one shaping run (16 MiB).
pub const MAX_SHAPED_RUN_BYTES: usize = 16 * 1024 * 1024;

/// Text direction requested for a run. Auto delegates paragraph/run analysis
/// to the backend; the terminal still owns the visual row and cell mapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextDirection {
    #[default]
    Auto,
    LeftToRight,
    RightToLeft,
}

/// Resolved style shared by every cell in a shaping run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextRunStyle {
    pub foreground: Color,
    pub bold: bool,
    pub italic: bool,
    pub faint: bool,
}

/// One leading terminal cell supplied to the shaper.
///
/// Continuation cells are intentionally omitted: a double-width leading cell
/// has column_span = 2 and owns the corresponding two-column advance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextRunCell<'a> {
    pub column: usize,
    pub column_span: u8,
    pub text: &'a str,
}

/// A contiguous sequence of terminal cells with identical shaping style.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextRun<'a> {
    pub row: usize,
    pub start_column: usize,
    pub direction: TextDirection,
    pub style: TextRunStyle,
    pub cells: Vec<TextRunCell<'a>>,
}

/// Build style-homogeneous shaping runs from one immutable render row.
///
/// Hidden and continuation cells are not sent to the font backend. A
/// double-width leading cell remains present with a two-column span.
pub fn build_text_runs(row: &crate::RenderRow, direction: TextDirection) -> Vec<TextRun<'_>> {
    let mut runs = Vec::new();
    let mut active_style: Option<TextRunStyle> = None;
    let mut active_cells: Vec<TextRunCell<'_>> = Vec::new();
    let mut active_start = 0usize;
    let mut active_bytes = 0usize;

    for cell in &row.cells {
        if cell.width == aurea_terminal_screen::CellWidth::Continuation {
            continue;
        }
        if cell.hidden {
            if let Some(style) = active_style.take() {
                runs.push(TextRun {
                    row: row.absolute_row,
                    start_column: active_start,
                    direction,
                    style,
                    cells: std::mem::take(&mut active_cells),
                });
                active_bytes = 0;
            }
            continue;
        }

        let style = TextRunStyle {
            foreground: cell.foreground,
            bold: cell.bold,
            italic: cell.italic,
            faint: cell.faint,
        };
        let span = if cell.width == aurea_terminal_screen::CellWidth::Double {
            2
        } else {
            1
        };
        let expected_column = active_cells
            .last()
            .map(|previous| previous.column + usize::from(previous.column_span));

        let exceeds_run_limit = active_cells.len() >= MAX_TEXT_RUN_CELLS
            || active_bytes.saturating_add(cell.text.len()) > MAX_TEXT_RUN_BYTES;
        if active_style != Some(style)
            || expected_column.is_some_and(|column| column != cell.column)
            || exceeds_run_limit
        {
            if let Some(previous_style) = active_style.take() {
                runs.push(TextRun {
                    row: row.absolute_row,
                    start_column: active_start,
                    direction,
                    style: previous_style,
                    cells: std::mem::take(&mut active_cells),
                });
            }
            active_bytes = 0;
            active_start = cell.column;
            active_style = Some(style);
        }

        active_cells.push(TextRunCell {
            column: cell.column,
            column_span: span,
            text: &cell.text,
        });
        active_bytes = active_bytes.saturating_add(cell.text.len());
    }

    if let Some(style) = active_style {
        runs.push(TextRun {
            row: row.absolute_row,
            start_column: active_start,
            direction,
            style,
            cells: active_cells,
        });
    }

    runs
}

impl TextRun<'_> {
    /// Validate bounded input, monotonic cell mapping and grapheme ownership.
    ///
    /// The screen model already stores one extended grapheme per leading cell.
    /// This check prevents accidental empty cells, gaps, overlaps and
    /// unbounded text from crossing the font-backend boundary.
    pub fn validate(&self) -> Result<(), TextRunError> {
        if self.cells.is_empty() || self.cells.len() > MAX_TEXT_RUN_CELLS {
            return Err(TextRunError::InvalidCellCount);
        }
        let mut expected_column = self.start_column;
        let mut total_bytes = 0usize;
        for cell in &self.cells {
            if cell.text.is_empty()
                || !matches!(cell.column_span, 1 | 2)
                || cell.column != expected_column
            {
                return Err(TextRunError::InvalidCellMapping);
            }
            total_bytes = total_bytes
                .checked_add(cell.text.len())
                .ok_or(TextRunError::TextTooLarge)?;
            if total_bytes > MAX_TEXT_RUN_BYTES {
                return Err(TextRunError::TextTooLarge);
            }
            expected_column = expected_column
                .checked_add(usize::from(cell.column_span))
                .ok_or(TextRunError::InvalidCellMapping)?;
        }
        Ok(())
    }

    pub fn byte_len(&self) -> usize {
        self.cells
            .iter()
            .fold(0usize, |total, cell| total.saturating_add(cell.text.len()))
    }

    pub fn end_column(&self) -> Option<usize> {
        self.cells
            .last()
            .and_then(|cell| cell.column.checked_add(usize::from(cell.column_span)))
    }

    /// Map a complete UTF-8 byte cluster back to the leading cell range.
    /// Returns cell indices, not terminal columns; use the cells' column and
    /// column_span fields to obtain the corresponding terminal geometry.
    pub fn cell_range_for_cluster(
        &self,
        byte_start: usize,
        byte_end: usize,
    ) -> Option<std::ops::Range<usize>> {
        if byte_start >= byte_end {
            return None;
        }
        let mut offset = 0usize;
        let mut start = None;
        let mut end = None;
        for (index, cell) in self.cells.iter().enumerate() {
            let next = offset.checked_add(cell.text.len())?;
            if offset == byte_start {
                start = Some(index);
            }
            if next == byte_end {
                end = Some(index + 1);
            }
            offset = next;
        }
        let range = start?..end?;
        (range.start < range.end).then_some(range)
    }
}

/// Rasterized glyph positioned relative to the beginning of its shaping run.
///
/// Coordinates and advances use 26.6 fixed-point pixels to preserve
/// subpixel shaping metrics. Origins are relative to the run's first cell;
/// cluster_start/end are UTF-8 byte offsets into
/// the concatenation of TextRunCell::text values and must cover complete
/// grapheme boundaries; a ligature may cover multiple adjacent cells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PositionedGlyph {
    pub image: GlyphBitmap,
    pub cluster_start: usize,
    pub cluster_end: usize,
    pub origin_x_26_6: i32,
    pub origin_y_26_6: i32,
    pub advance_x_26_6: i32,
}

/// Complete result for one shaped run.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ShapedTextRun {
    pub glyphs: Vec<PositionedGlyph>,
    pub advance_x_26_6: i32,
}

impl ShapedTextRun {
    /// Validate backend output before any bitmap is composited.
    pub fn validate(&self, input: &TextRun<'_>) -> Result<(), TextRunError> {
        input.validate()?;
        if self.glyphs.len() > MAX_SHAPED_GLYPHS {
            return Err(TextRunError::TooManyGlyphs);
        }
        let text_len = input.byte_len();
        let mut bitmap_bytes = 0usize;
        for glyph in &self.glyphs {
            if glyph.cluster_start >= glyph.cluster_end
                || glyph.cluster_end > text_len
                || input
                    .cell_range_for_cluster(glyph.cluster_start, glyph.cluster_end)
                    .is_none()
            {
                return Err(TextRunError::InvalidClusterRange);
            }
            glyph
                .image
                .validate()
                .map_err(|_| TextRunError::InvalidGlyphImage)?;
            bitmap_bytes = bitmap_bytes
                .checked_add(glyph.image.pixels.len())
                .ok_or(TextRunError::TooManyGlyphs)?;
            if bitmap_bytes > MAX_SHAPED_RUN_BYTES {
                return Err(TextRunError::TooManyGlyphs);
            }
        }
        Ok(())
    }
}

/// Backend boundary implemented by a private AureaOS font adapter.
pub trait TextShaper {
    fn shape(
        &mut self,
        run: &TextRun<'_>,
        cell_width: u16,
        cell_height: u16,
    ) -> Result<ShapedTextRun, TextShaperError>;
}

/// Typed failures crossing the font-backend boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextShaperError {
    InvalidInput(TextRunError),
    BackendUnavailable,
    FontUnavailable,
    RasterizationFailed,
    ResourceLimit,
}

/// Failures detected before any font backend is invoked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextRunError {
    InvalidCellCount,
    InvalidCellMapping,
    TextTooLarge,
    TooManyGlyphs,
    InvalidClusterRange,
    InvalidGlyphImage,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style() -> TextRunStyle {
        TextRunStyle {
            foreground: Color::rgb(240, 240, 240),
            bold: false,
            italic: false,
            faint: false,
        }
    }

    #[test]
    fn row_builder_groups_styles_and_preserves_wide_cell_spans() {
        use crate::{RenderCell, RenderRow};
        use aurea_terminal_screen::{CellWidth, UnderlineStyle};

        let base = Color::rgb(240, 240, 240);
        let accent = Color::rgb(90, 160, 240);
        let row = RenderRow {
            absolute_row: 7,
            is_history: false,
            cells: vec![
                RenderCell {
                    column: 0,
                    text: "A".into(),
                    width: CellWidth::Single,
                    foreground: base,
                    background: Color::rgb(0, 0, 0),
                    bold: false,
                    faint: false,
                    italic: false,
                    underline: UnderlineStyle::None,
                    strike: false,
                    hidden: false,
                },
                RenderCell {
                    column: 1,
                    text: "B".into(),
                    width: CellWidth::Single,
                    foreground: accent,
                    background: Color::rgb(0, 0, 0),
                    bold: false,
                    faint: false,
                    italic: false,
                    underline: UnderlineStyle::None,
                    strike: false,
                    hidden: false,
                },
                RenderCell {
                    column: 2,
                    text: "界".into(),
                    width: CellWidth::Double,
                    foreground: accent,
                    background: Color::rgb(0, 0, 0),
                    bold: false,
                    faint: false,
                    italic: false,
                    underline: UnderlineStyle::None,
                    strike: false,
                    hidden: false,
                },
                RenderCell {
                    column: 3,
                    text: "".into(),
                    width: CellWidth::Continuation,
                    foreground: accent,
                    background: Color::rgb(0, 0, 0),
                    bold: false,
                    faint: false,
                    italic: false,
                    underline: UnderlineStyle::None,
                    strike: false,
                    hidden: false,
                },
            ],
        };

        let runs = build_text_runs(&row, TextDirection::Auto);
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0].start_column, 0);
        assert_eq!(runs[0].cells.len(), 1);
        assert_eq!(runs[1].start_column, 1);
        assert_eq!(runs[1].cells.len(), 2);
        assert_eq!(runs[1].cells[1].column_span, 2);
        assert_eq!(runs[1].validate(), Ok(()));
    }

    #[test]
    fn accepts_contiguous_single_and_double_width_cells() {
        let run = TextRun {
            row: 3,
            start_column: 2,
            direction: TextDirection::Auto,
            style: style(),
            cells: vec![
                TextRunCell {
                    column: 2,
                    column_span: 1,
                    text: "A",
                },
                TextRunCell {
                    column: 3,
                    column_span: 2,
                    text: "界",
                },
                TextRunCell {
                    column: 5,
                    column_span: 1,
                    text: "B",
                },
            ],
        };
        assert_eq!(run.validate(), Ok(()));
        assert_eq!(run.end_column(), Some(6));
        assert_eq!(run.byte_len(), 5);
    }

    #[test]
    fn rejects_gaps_overlaps_and_invalid_spans() {
        for cells in [
            vec![
                TextRunCell {
                    column: 1,
                    column_span: 1,
                    text: "A",
                },
                TextRunCell {
                    column: 3,
                    column_span: 1,
                    text: "B",
                },
            ],
            vec![
                TextRunCell {
                    column: 1,
                    column_span: 2,
                    text: "界",
                },
                TextRunCell {
                    column: 2,
                    column_span: 1,
                    text: "B",
                },
            ],
            vec![TextRunCell {
                column: 1,
                column_span: 0,
                text: "A",
            }],
        ] {
            let run = TextRun {
                row: 0,
                start_column: 1,
                direction: TextDirection::Auto,
                style: style(),
                cells,
            };
            assert_eq!(run.validate(), Err(TextRunError::InvalidCellMapping));
        }
    }

    #[test]
    fn rejects_empty_text_and_unbounded_runs() {
        let empty = TextRun {
            row: 0,
            start_column: 0,
            direction: TextDirection::Auto,
            style: style(),
            cells: vec![TextRunCell {
                column: 0,
                column_span: 1,
                text: "",
            }],
        };
        assert_eq!(empty.validate(), Err(TextRunError::InvalidCellMapping));

        let oversized_text = "x".repeat(MAX_TEXT_RUN_BYTES + 1);
        let oversized = TextRun {
            row: 0,
            start_column: 0,
            direction: TextDirection::Auto,
            style: style(),
            cells: vec![TextRunCell {
                column: 0,
                column_span: 1,
                text: &oversized_text,
            }],
        };
        assert_eq!(oversized.validate(), Err(TextRunError::TextTooLarge));
    }
}
