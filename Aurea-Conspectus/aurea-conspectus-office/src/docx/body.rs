// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use super::numbering::Numbering;
use super::styles::ParagraphStyles;
use crate::OfficeError;
use crate::word::{
    Align, Block, Inline, PageSetup, Paragraph, ParagraphKind, Placeholder, Run, Table,
    WordDocument,
};
use crate::xml::{Token, XmlReader};

#[derive(Default)]
struct TableBuilder {
    rows: Vec<Vec<Vec<Paragraph>>>,
    row: Vec<Vec<Paragraph>>,
    cell: Vec<Paragraph>,
}

#[derive(Default)]
struct ParagraphBuilder {
    paragraph: Paragraph,
    style: Option<ParagraphKind>,
    num_id: Option<String>,
    level: u8,
    page_break_after: bool,
}

pub(super) fn read(
    part: &[u8],
    styles: &ParagraphStyles,
    numbering: &Numbering,
) -> Result<WordDocument, OfficeError> {
    let mut reader = XmlReader::new(part)?;
    let mut document = WordDocument::default();
    let mut tables: Vec<TableBuilder> = Vec::new();
    let mut para: Option<ParagraphBuilder> = None;
    let mut run: Option<Run> = None;
    let mut in_ppr = false;
    let mut in_rpr = false;
    let mut in_text = false;
    let mut in_section = false;
    let mut section_in_paragraph = false;
    let mut body_section_seen = false;
    let mut page_from_paragraph = false;
    let mut drawing_depth = 0usize;
    let mut drawing_kind = Placeholder::Drawing;
    let mut skip_depth = 0usize;

    while let Some(token) = reader.next_token()? {
        if skip_depth > 0 {
            match token {
                Token::Start { .. } => skip_depth += 1,
                Token::End { .. } => skip_depth -= 1,
                Token::Text(_) => {}
            }
            continue;
        }
        match &token {
            Token::Start { name, .. } => {
                let name = name.as_str();
                // Word writes a picture twice: once in "Choice", once in a
                // "Fallback"; only the first counts.
                if name == "Fallback" {
                    skip_depth = 1;
                    continue;
                }
                if drawing_depth > 0 {
                    drawing_depth += 1;
                    if name == "graphicData" {
                        let uri = token.attr("uri").unwrap_or("");
                        drawing_kind = if uri.ends_with("/chart") {
                            Placeholder::Chart
                        } else if uri.ends_with("/picture") {
                            Placeholder::Image
                        } else {
                            Placeholder::Drawing
                        };
                    }
                    continue;
                }
                match name {
                    "drawing" | "pict" | "object" => {
                        drawing_depth = 1;
                        drawing_kind = if name == "pict" {
                            Placeholder::Image
                        } else {
                            Placeholder::Drawing
                        };
                    }
                    "tbl" => tables.push(TableBuilder::default()),
                    "tr" => {
                        if let Some(table) = tables.last_mut() {
                            table.row = Vec::new();
                        }
                    }
                    "tc" => {
                        if let Some(table) = tables.last_mut() {
                            table.cell = Vec::new();
                        }
                    }
                    "p" => para = Some(ParagraphBuilder::default()),
                    "pPr" => in_ppr = true,
                    "sectPr" => {
                        in_section = true;
                        section_in_paragraph = in_ppr;
                    }
                    "pgSz" if in_section => {
                        if !section_in_paragraph || !body_section_seen {
                            page_size(&token, &mut document.page);
                            page_from_paragraph = section_in_paragraph;
                        }
                    }
                    "pgMar" if in_section => {
                        if !section_in_paragraph || !body_section_seen {
                            margins(&token, &mut document.page);
                        }
                    }
                    "pStyle" if in_ppr => {
                        if let (Some(p), Some(id)) = (para.as_mut(), token.attr("val")) {
                            p.style = Some(styles.kind(id));
                        }
                    }
                    "jc" if in_ppr => {
                        if let Some(p) = para.as_mut() {
                            p.paragraph.align = match token.attr("val") {
                                Some("center") => Align::Center,
                                Some("right" | "end") => Align::Right,
                                Some("both" | "distribute") => Align::Justify,
                                _ => Align::Left,
                            };
                        }
                    }
                    "ilvl" if in_ppr => {
                        if let Some(p) = para.as_mut() {
                            p.level = token.attr("val").and_then(|v| v.parse().ok()).unwrap_or(0);
                        }
                    }
                    "numId" if in_ppr => {
                        if let Some(p) = para.as_mut() {
                            p.num_id = token.attr("val").map(str::to_owned);
                        }
                    }
                    "r" if para.is_some() => run = Some(Run::default()),
                    "rPr" if !in_ppr => in_rpr = true,
                    "b" | "i" | "u" | "strike" | "dstrike" if in_rpr => {
                        if let Some(r) = run.as_mut() {
                            let on = !matches!(token.attr("val"), Some("0" | "false" | "none"));
                            match name {
                                "b" => r.bold = on,
                                "i" => r.italic = on,
                                "u" => r.underline = on,
                                _ => r.strike = on,
                            }
                        }
                    }
                    "t" if run.is_some() => in_text = true,
                    "tab" if run.is_some() && !in_ppr => {
                        if let Some(r) = run.as_mut() {
                            r.text.push('\t');
                        }
                    }
                    "br" | "cr" if run.is_some() => {
                        if token.attr("type") == Some("page") {
                            if let Some(p) = para.as_mut() {
                                p.page_break_after = true;
                            }
                        } else if let Some(r) = run.as_mut() {
                            r.text.push('\n');
                        }
                    }
                    _ => {}
                }
            }
            Token::End { name } => {
                if drawing_depth > 0 {
                    drawing_depth -= 1;
                    if drawing_depth == 0
                        && let Some(p) = para.as_mut()
                    {
                        flush_run(&mut run, p);
                        p.paragraph.inlines.push(Inline::Placeholder(drawing_kind));
                    }
                    continue;
                }
                match name.as_str() {
                    "t" => in_text = false,
                    "rPr" => in_rpr = false,
                    "pPr" => in_ppr = false,
                    "sectPr" => {
                        if in_section && !section_in_paragraph {
                            body_section_seen = true;
                        }
                        let _ = page_from_paragraph;
                        in_section = false;
                    }
                    "r" => {
                        if let (Some(p), true) = (para.as_mut(), run.is_some()) {
                            flush_run(&mut run, p);
                        }
                    }
                    "p" => {
                        if let Some(builder) = para.take() {
                            finish_paragraph(builder, numbering, &mut tables, &mut document);
                        }
                    }
                    "tc" => {
                        if let Some(table) = tables.last_mut() {
                            let cell = std::mem::take(&mut table.cell);
                            table.row.push(cell);
                        }
                    }
                    "tr" => {
                        if let Some(table) = tables.last_mut() {
                            let row = std::mem::take(&mut table.row);
                            table.rows.push(row);
                        }
                    }
                    "tbl" => {
                        if let Some(done) = tables.pop() {
                            finish_table(done, &mut tables, &mut document);
                        }
                    }
                    _ => {}
                }
            }
            Token::Text(text) => {
                if in_text && let Some(r) = run.as_mut() {
                    r.text.push_str(text);
                }
            }
        }
    }
    Ok(document)
}

fn flush_run(run: &mut Option<Run>, builder: &mut ParagraphBuilder) {
    let Some(run) = run.take() else {
        return;
    };
    if run.text.is_empty() {
        return;
    }
    if let Some(Inline::Text(last)) = builder.paragraph.inlines.last_mut()
        && (last.bold, last.italic, last.underline, last.strike)
            == (run.bold, run.italic, run.underline, run.strike)
    {
        last.text.push_str(&run.text);
        return;
    }
    builder.paragraph.inlines.push(Inline::Text(run));
}

fn finish_paragraph(
    builder: ParagraphBuilder,
    numbering: &Numbering,
    tables: &mut [TableBuilder],
    document: &mut WordDocument,
) {
    let mut paragraph = builder.paragraph;
    paragraph.kind = builder.style.unwrap_or_default();
    if let Some(num_id) = builder.num_id.as_deref().filter(|id| *id != "0")
        && !matches!(
            paragraph.kind,
            ParagraphKind::Heading(_) | ParagraphKind::Title
        )
    {
        let ordered = numbering.is_ordered(num_id, builder.level).unwrap_or(false);
        paragraph.kind = ParagraphKind::ListItem {
            level: builder.level.min(8),
            ordered,
        };
    }
    match tables.last_mut() {
        Some(table) => table.cell.push(paragraph),
        None => {
            document.blocks.push(Block::Paragraph(paragraph));
            if builder.page_break_after {
                document.blocks.push(Block::PageBreak);
            }
        }
    }
}

/// A finished table goes into the document, or — when it sits inside another
/// table's cell — is flattened into that cell as one paragraph per row.
fn finish_table(done: TableBuilder, tables: &mut [TableBuilder], document: &mut WordDocument) {
    match tables.last_mut() {
        None => document
            .blocks
            .push(Block::Table(Table { rows: done.rows })),
        Some(parent) => {
            for row in done.rows {
                let mut paragraph = Paragraph::default();
                for (index, cell) in row.iter().enumerate() {
                    if index > 0 {
                        paragraph.inlines.push(Inline::Text(Run {
                            text: " | ".into(),
                            ..Run::default()
                        }));
                    }
                    let text: Vec<String> = cell.iter().map(Paragraph::plain_text).collect();
                    paragraph.inlines.push(Inline::Text(Run {
                        text: text.join(" "),
                        ..Run::default()
                    }));
                }
                parent.cell.push(paragraph);
            }
        }
    }
}

fn twips(token: &Token, key: &str) -> Option<f32> {
    token
        .attr(key)
        .and_then(|value| value.parse::<f32>().ok())
        .map(|twips| twips / 20.0)
        .filter(|points| points.is_finite() && *points >= 0.0)
}

fn page_size(token: &Token, page: &mut PageSetup) {
    if let (Some(width), Some(height)) = (twips(token, "w"), twips(token, "h"))
        && width >= 72.0
        && height >= 72.0
    {
        page.width = width;
        page.height = height;
    }
}

fn margins(token: &Token, page: &mut PageSetup) {
    for (key, slot) in [
        ("top", &mut page.margin_top),
        ("right", &mut page.margin_right),
        ("bottom", &mut page.margin_bottom),
        ("left", &mut page.margin_left),
    ] {
        if let Some(points) = twips(token, key) {
            *slot = points;
        }
    }
}
