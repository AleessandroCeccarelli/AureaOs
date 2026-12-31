// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::canvas::Rgb;
use crate::font::{FontSet, Slot};

/// Horizontal alignment of a wrapped paragraph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Align {
    Left,
    Center,
    Right,
}

/// A stretch of text with one look.
#[derive(Debug, Clone)]
pub(crate) struct Span {
    pub text: String,
    pub slot: Slot,
    pub size: f32,
    pub underline: bool,
    pub strike: bool,
    pub color: Rgb,
}

/// A piece of a span placed on a line.
#[derive(Debug, Clone)]
pub(crate) struct Piece {
    pub text: String,
    pub slot: Slot,
    pub size: f32,
    pub underline: bool,
    pub strike: bool,
    pub color: Rgb,
    pub x: f32,
    pub width: f32,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Line {
    pub pieces: Vec<Piece>,
    /// Distance from the top of the line to its baseline.
    pub ascent: f32,
    pub height: f32,
}

/// Distance between tab stops.
const TAB_STOP: f32 = 36.0;

enum Token {
    Word(String),
    Space(String),
    Tab,
    Break,
}

fn tokens(text: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let mut word = String::new();
    let mut space = String::new();
    let flush = |out: &mut Vec<Token>, word: &mut String, space: &mut String| {
        if !word.is_empty() {
            out.push(Token::Word(std::mem::take(word)));
        }
        if !space.is_empty() {
            out.push(Token::Space(std::mem::take(space)));
        }
    };
    for ch in text.chars() {
        match ch {
            '\n' => {
                flush(&mut out, &mut word, &mut space);
                out.push(Token::Break);
            }
            '\t' => {
                flush(&mut out, &mut word, &mut space);
                out.push(Token::Tab);
            }
            '\r' => {}
            c if c.is_whitespace() => {
                if !word.is_empty() {
                    out.push(Token::Word(std::mem::take(&mut word)));
                }
                space.push(' ');
            }
            c => {
                if !space.is_empty() {
                    out.push(Token::Space(std::mem::take(&mut space)));
                }
                word.push(c);
            }
        }
    }
    flush(&mut out, &mut word, &mut space);
    out
}

fn text_width(fonts: &FontSet, slot: Slot, size: f32, text: &str) -> f32 {
    let measure = fonts.measure(slot);
    text.chars().map(|ch| measure.width(ch, size)).sum()
}

struct Builder<'a> {
    fonts: &'a FontSet,
    width: f32,
    lines: Vec<Line>,
    line: Line,
    x: f32,
    /// A space that is written only if something follows on the same line.
    pending_space: Option<(Span, f32)>,
    default_size: f32,
}

impl Builder<'_> {
    fn finish_line(&mut self) {
        let mut line = std::mem::take(&mut self.line);
        if line.height == 0.0 {
            let measure = self.fonts.measure(Slot::Regular);
            line.height = measure.line_height(self.default_size);
            line.ascent = measure.ascent_at(self.default_size);
        }
        self.lines.push(line);
        self.x = 0.0;
        self.pending_space = None;
    }

    fn place(&mut self, span: &Span, text: &str, width: f32) {
        let slot = self.fonts.resolve(span.slot);
        let measure = self.fonts.measure(slot);
        self.line.ascent = self.line.ascent.max(measure.ascent_at(span.size));
        self.line.height = self.line.height.max(measure.line_height(span.size));
        if let Some(last) = self.line.pieces.last_mut() {
            let same = last.slot == slot
                && last.size == span.size
                && last.underline == span.underline
                && last.strike == span.strike
                && last.color == span.color
                && (last.x + last.width - self.x).abs() < 0.001;
            if same {
                last.text.push_str(text);
                last.width += width;
                self.x += width;
                return;
            }
        }
        self.line.pieces.push(Piece {
            text: text.to_owned(),
            slot,
            size: span.size,
            underline: span.underline,
            strike: span.strike,
            color: span.color,
            x: self.x,
            width,
        });
        self.x += width;
    }

    fn flush_space(&mut self) {
        if let Some((span, width)) = self.pending_space.take() {
            self.place(&span, " ", width);
        }
    }
}

/// Breaks styled text into lines no wider than `width`.
///
/// Words are kept whole; a word wider than a line is cut by characters.
/// `\n` ends a line and `\t` jumps to the next tab stop. Spaces at a line end
/// are dropped.
pub(crate) fn wrap(
    spans: &[Span],
    width: f32,
    fonts: &FontSet,
    align: Align,
    default_size: f32,
) -> Vec<Line> {
    let width = width.max(1.0);
    let mut b = Builder {
        fonts,
        width,
        lines: Vec::new(),
        line: Line::default(),
        x: 0.0,
        pending_space: None,
        default_size,
    };
    for span in spans {
        let slot = fonts.resolve(span.slot);
        for token in tokens(&span.text) {
            match token {
                Token::Break => b.finish_line(),
                Token::Tab => {
                    b.pending_space = None;
                    let next = ((b.x / TAB_STOP).floor() + 1.0) * TAB_STOP;
                    b.x = next.min(b.width);
                }
                Token::Space(text) => {
                    let w = text_width(fonts, slot, span.size, &text);
                    if b.x > 0.0 || !b.line.pieces.is_empty() {
                        let carried = b.pending_space.as_ref().map_or(0.0, |(_, w)| *w);
                        b.pending_space = Some((
                            Span {
                                text: " ".into(),
                                ..span.clone()
                            },
                            carried + w,
                        ));
                    }
                }
                Token::Word(word) => {
                    let w = text_width(fonts, slot, span.size, &word);
                    let space = b.pending_space.as_ref().map_or(0.0, |(_, w)| *w);
                    let has_content = !b.line.pieces.is_empty();
                    if has_content && b.x + space + w > b.width {
                        b.finish_line();
                    }
                    b.flush_space();
                    if w <= b.width - b.x || b.x == 0.0 && w <= b.width {
                        b.place(span, &word, w);
                    } else {
                        // Too long for any line: cut by characters.
                        let measure = fonts.measure(slot);
                        let mut piece = String::new();
                        let mut piece_width = 0.0;
                        for ch in word.chars() {
                            let cw = measure.width(ch, span.size);
                            if b.x + piece_width + cw > b.width && (!piece.is_empty() || b.x > 0.0)
                            {
                                if !piece.is_empty() {
                                    b.place(span, &piece, piece_width);
                                    piece.clear();
                                    piece_width = 0.0;
                                }
                                b.finish_line();
                            }
                            piece.push(ch);
                            piece_width += cw;
                        }
                        if !piece.is_empty() {
                            b.place(span, &piece, piece_width);
                        }
                    }
                }
            }
        }
    }
    b.finish_line();
    let mut lines = b.lines;
    if lines.len() > 1 {
        // The empty line a trailing break leaves behind is real (it is how an
        // empty paragraph keeps its height) but one is enough.
        while lines.len() > 1 && lines.last().is_some_and(|l| l.pieces.is_empty()) {
            lines.pop();
        }
    }
    for line in &mut lines {
        let used = line.pieces.last().map_or(0.0, |p| p.x + p.width);
        let shift = match align {
            Align::Left => 0.0,
            Align::Center => ((width - used) / 2.0).max(0.0),
            Align::Right => (width - used).max(0.0),
        };
        for piece in &mut line.pieces {
            piece.x += shift;
        }
    }
    lines
}

/// Total height of wrapped lines.
pub(crate) fn height(lines: &[Line]) -> f32 {
    lines.iter().map(|l| l.height).sum()
}
