// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_core::TextDocument;

use crate::Layout;
use crate::canvas::{BLACK, Canvas};
use crate::font::{FontSet, Slot};
use crate::wrap::{Align, Span, wrap};

const PAGE_WIDTH: f32 = 595.0;
const PAGE_HEIGHT: f32 = 842.0;
const MARGIN: f32 = 54.0;
const SIZE: f32 = 10.0;

/// Sets plain text in the monospace face (the regular face when the set has
/// none) on A4 pages. Long lines wrap; nothing is cut.
pub fn layout_text(document: &TextDocument, fonts: &FontSet, title: Option<&str>) -> Layout {
    let mut canvas = Canvas::new(fonts);
    if let Some(title) = title {
        canvas.set_title(title);
    }
    canvas.new_page(PAGE_WIDTH, PAGE_HEIGHT);
    let width = PAGE_WIDTH - 2.0 * MARGIN;
    let bottom = PAGE_HEIGHT - MARGIN;
    let mut y = MARGIN;
    'lines: for text in document.lines() {
        let span = Span {
            text: text.clone(),
            slot: Slot::Mono,
            size: SIZE,
            underline: false,
            strike: false,
            color: BLACK,
        };
        for line in wrap(&[span], width, fonts, Align::Left, SIZE) {
            if y + line.height > bottom && y > MARGIN {
                if !canvas.new_page(PAGE_WIDTH, PAGE_HEIGHT) {
                    break 'lines;
                }
                y = MARGIN;
            }
            for piece in &line.pieces {
                canvas.text(
                    piece.slot,
                    piece.size,
                    MARGIN + piece.x,
                    y + line.ascent,
                    &piece.text,
                    piece.color,
                );
            }
            y += line.height;
        }
    }
    canvas.finish()
}
