// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_office::{
    Align as WordAlign, Block, Inline, Paragraph, ParagraphKind, Placeholder, Table, WordDocument,
};

use crate::Layout;
use crate::canvas::{BLACK, Canvas, Rgb};
use crate::font::{FontSet, Slot};
use crate::labels::Labels;
use crate::wrap::{Align, Line, Span, height, wrap};

const BODY_SIZE: f32 = 11.0;
const GRAY: Rgb = (0.45, 0.45, 0.45);
const BORDER: Rgb = (0.6, 0.6, 0.6);
const PARAGRAPH_GAP: f32 = 6.0;
const LIST_INDENT: f32 = 18.0;
const CELL_PADDING: f32 = 4.0;

/// Lays a Word document out on pages of the size the document asks for.
///
/// Justified paragraphs are set left-aligned. Table columns are equally wide.
/// A table row taller than a page is cut at the page bottom.
pub fn layout_word(
    document: &WordDocument,
    fonts: &FontSet,
    labels: &Labels,
    title: Option<&str>,
) -> Layout {
    let mut page = document.page;
    if page.width - page.margin_left - page.margin_right < 72.0
        || page.height - page.margin_top - page.margin_bottom < 72.0
    {
        page = Default::default();
    }
    let mut pager = Pager {
        canvas: Canvas::new(fonts),
        fonts,
        labels,
        width: page.width,
        height: page.height,
        left: page.margin_left,
        content_width: page.width - page.margin_left - page.margin_right,
        top: page.margin_top,
        bottom: page.height - page.margin_bottom,
        y: page.margin_top,
        counters: [0; 9],
    };
    if let Some(title) = title {
        pager.canvas.set_title(title);
    }
    pager.canvas.new_page(pager.width, pager.height);
    for block in &document.blocks {
        if pager.canvas.is_full() {
            break;
        }
        match block {
            Block::Paragraph(paragraph) => pager.paragraph(paragraph),
            Block::Table(table) => {
                pager.counters = [0; 9];
                pager.table(table);
            }
            Block::PageBreak => {
                pager.counters = [0; 9];
                pager.break_page();
            }
        }
    }
    pager.canvas.finish()
}

struct Pager<'a> {
    canvas: Canvas<'a>,
    fonts: &'a FontSet,
    labels: &'a Labels,
    width: f32,
    height: f32,
    left: f32,
    content_width: f32,
    top: f32,
    bottom: f32,
    y: f32,
    counters: [u32; 9],
}

impl Pager<'_> {
    fn break_page(&mut self) {
        if self.canvas.new_page(self.width, self.height) {
            self.y = self.top;
        }
    }

    /// Makes room for `needed` points, starting a page when it does not fit.
    fn ensure(&mut self, needed: f32) {
        if self.y + needed > self.bottom && self.y > self.top {
            self.break_page();
        }
    }

    fn paragraph(&mut self, paragraph: &Paragraph) {
        let (size, bold, italic, before) = match paragraph.kind {
            ParagraphKind::Title => (26.0, true, false, 0.0),
            ParagraphKind::Heading(1) => (20.0, true, false, 12.0),
            ParagraphKind::Heading(2) => (16.0, true, false, 10.0),
            ParagraphKind::Heading(3) => (14.0, true, false, 8.0),
            ParagraphKind::Heading(4) => (12.0, true, false, 6.0),
            ParagraphKind::Heading(_) => (BODY_SIZE, true, true, 6.0),
            _ => (BODY_SIZE, false, false, 0.0),
        };
        let heading = matches!(
            paragraph.kind,
            ParagraphKind::Title | ParagraphKind::Heading(_)
        );
        let (indent, marker) = match paragraph.kind {
            ParagraphKind::ListItem { level, ordered } => {
                let level = usize::from(level.min(8));
                // Only numbered items count; a bulleted item ends a numbered
                // run at its level, so the next numbered list starts at 1.
                self.counters[level] = if ordered { self.counters[level] + 1 } else { 0 };
                for deeper in &mut self.counters[level + 1..] {
                    *deeper = 0;
                }
                let marker = if ordered {
                    format!("{}.", self.counters[level])
                } else {
                    self.bullet()
                };
                (LIST_INDENT * (level as f32 + 1.0), Some(marker))
            }
            _ => {
                self.counters = [0; 9];
                (0.0, None)
            }
        };
        let width = (self.content_width - indent).max(36.0);
        let lines = paragraph_lines(
            paragraph,
            width,
            self.fonts,
            self.labels,
            size,
            bold,
            italic,
        );
        if self.y > self.top {
            self.y += before;
        }
        if heading {
            // Keep a heading with the first lines that follow it.
            self.ensure(height(&lines) + 3.0 * BODY_SIZE);
        }
        let mut first = true;
        for line in &lines {
            self.ensure(line.height);
            if self.canvas.is_full() {
                return;
            }
            if first {
                if let Some(marker) = &marker {
                    let x = self.left + indent - LIST_INDENT * 0.75;
                    self.canvas
                        .text(Slot::Regular, size, x, self.y + line.ascent, marker, BLACK);
                }
                first = false;
            }
            self.draw_line(line, self.left + indent, self.y);
            self.y += line.height;
        }
        self.y += PARAGRAPH_GAP;
    }

    /// A bullet the face can draw.
    fn bullet(&self) -> String {
        let measure = self.fonts.measure(Slot::Regular);
        if measure.glyph('•').is_some() {
            "•"
        } else {
            "-"
        }
        .to_owned()
    }

    fn draw_line(&mut self, line: &Line, x: f32, top: f32) {
        let baseline = top + line.ascent;
        for piece in &line.pieces {
            self.canvas.text(
                piece.slot,
                piece.size,
                x + piece.x,
                baseline,
                &piece.text,
                piece.color,
            );
            if piece.underline {
                let y = baseline + piece.size * 0.12;
                self.canvas.line(
                    x + piece.x,
                    y,
                    x + piece.x + piece.width,
                    y,
                    0.6,
                    piece.color,
                );
            }
            if piece.strike {
                let y = baseline - piece.size * 0.3;
                self.canvas.line(
                    x + piece.x,
                    y,
                    x + piece.x + piece.width,
                    y,
                    0.6,
                    piece.color,
                );
            }
        }
    }

    fn table(&mut self, table: &Table) {
        let columns = table.rows.iter().map(Vec::len).max().unwrap_or(0);
        if columns == 0 {
            return;
        }
        let column_width = self.content_width / columns as f32;
        let inner = (column_width - 2.0 * CELL_PADDING).max(18.0);
        for row in &table.rows {
            let cells: Vec<Vec<Line>> = row
                .iter()
                .map(|cell| {
                    cell.iter()
                        .flat_map(|paragraph| {
                            paragraph_lines(
                                paragraph,
                                inner,
                                self.fonts,
                                self.labels,
                                BODY_SIZE,
                                false,
                                false,
                            )
                        })
                        .collect()
                })
                .collect();
            let content = cells.iter().map(|lines| height(lines)).fold(0.0, f32::max);
            let wanted = content + 2.0 * CELL_PADDING;
            self.ensure(wanted);
            if self.canvas.is_full() {
                return;
            }
            let row_height = wanted.min(self.bottom - self.y);
            for column in 0..columns {
                let x = self.left + column as f32 * column_width;
                self.canvas
                    .rect_stroke(x, self.y, column_width, row_height, 0.5, BORDER);
                if let Some(lines) = cells.get(column) {
                    let mut y = self.y + CELL_PADDING;
                    self.canvas.clip(x, self.y, column_width, row_height);
                    for line in lines {
                        self.draw_line(line, x + CELL_PADDING, y);
                        y += line.height;
                    }
                    self.canvas.restore();
                }
            }
            self.y += row_height;
        }
        self.y += PARAGRAPH_GAP;
    }
}

fn paragraph_lines(
    paragraph: &Paragraph,
    width: f32,
    fonts: &FontSet,
    labels: &Labels,
    size: f32,
    bold: bool,
    italic: bool,
) -> Vec<Line> {
    let spans: Vec<Span> = paragraph
        .inlines
        .iter()
        .map(|inline| match inline {
            Inline::Text(run) => Span {
                text: run.text.clone(),
                slot: Slot::from_style(bold || run.bold, italic || run.italic),
                size,
                underline: run.underline,
                strike: run.strike,
                color: BLACK,
            },
            Inline::Placeholder(kind) => Span {
                text: format!(
                    "[{}]",
                    match kind {
                        Placeholder::Image => &labels.image,
                        Placeholder::Chart => &labels.chart,
                        Placeholder::Drawing => &labels.drawing,
                    }
                ),
                slot: Slot::Italic,
                size,
                underline: false,
                strike: false,
                color: GRAY,
            },
        })
        .collect();
    let align = match paragraph.align {
        WordAlign::Center => Align::Center,
        WordAlign::Right => Align::Right,
        WordAlign::Left | WordAlign::Justify => Align::Left,
    };
    wrap(&spans, width, fonts, align, size)
}
