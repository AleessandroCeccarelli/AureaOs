// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

/// Horizontal alignment of a paragraph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
    Justify,
}

/// What a paragraph is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ParagraphKind {
    #[default]
    Normal,
    /// The document title.
    Title,
    /// A heading, level 1 (largest) to 9.
    Heading(u8),
    /// An item of a bulleted or numbered list; `level` starts at 0.
    ListItem { level: u8, ordered: bool },
}

/// Something the reader met but cannot show. It is kept so the preview can
/// say so ("image", "chart") instead of silently losing it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placeholder {
    Image,
    Chart,
    Drawing,
}

/// A stretch of text with one look.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Run {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Inline {
    Text(Run),
    Placeholder(Placeholder),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Paragraph {
    pub kind: ParagraphKind,
    pub align: Align,
    pub inlines: Vec<Inline>,
}

impl Paragraph {
    /// The text of the paragraph without any formatting.
    pub fn plain_text(&self) -> String {
        self.inlines
            .iter()
            .filter_map(|inline| match inline {
                Inline::Text(run) => Some(run.text.as_str()),
                Inline::Placeholder(_) => None,
            })
            .collect()
    }
}

/// A table: rows of cells, each cell holding paragraphs.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Table {
    pub rows: Vec<Vec<Vec<Paragraph>>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Paragraph(Paragraph),
    Table(Table),
    PageBreak,
}

/// Paper size and margins, in points (1/72 inch).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageSetup {
    pub width: f32,
    pub height: f32,
    pub margin_top: f32,
    pub margin_right: f32,
    pub margin_bottom: f32,
    pub margin_left: f32,
}

impl Default for PageSetup {
    /// A4 with 2.54 cm margins.
    fn default() -> Self {
        Self {
            width: 595.0,
            height: 842.0,
            margin_top: 72.0,
            margin_right: 72.0,
            margin_bottom: 72.0,
            margin_left: 72.0,
        }
    }
}

/// A Word document reduced to what is needed to read it.
///
/// Not read: headers, footers, footnotes, comments, text boxes, fields'
/// results beyond their stored text, and style-defined fonts and sizes.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WordDocument {
    pub page: PageSetup,
    pub blocks: Vec<Block>,
}

impl WordDocument {
    /// All the text of the document, one paragraph per line (tables: one
    /// cell per line). Useful for search and tests.
    pub fn plain_text(&self) -> String {
        let mut lines = Vec::new();
        for block in &self.blocks {
            match block {
                Block::Paragraph(paragraph) => lines.push(paragraph.plain_text()),
                Block::Table(table) => {
                    for row in &table.rows {
                        for cell in row {
                            for paragraph in cell {
                                lines.push(paragraph.plain_text());
                            }
                        }
                    }
                }
                Block::PageBreak => {}
            }
        }
        lines.join("\n")
    }
}
