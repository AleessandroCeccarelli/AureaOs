// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use std::sync::Arc;

use aurea_font_client::FontCatalogWatch;
use aurea_ui_paint::{Canvas, Color, TextError, TextRunManager};

/// The text of the window: the shared AureaOS font catalog through
/// `aurea-ui-paint`, with the system's glyph and emoji fallback. The window
/// never looks for fonts itself; it only receives them.
///
/// Drawing never fails the window: text that cannot be laid out is left out
/// and measures as nothing, so a broken catalog shows an empty bar, not a
/// crash.
pub struct Typography {
    manager: TextRunManager,
    ascent: f32,
    line_height: f32,
}

impl Typography {
    pub fn new(manager: TextRunManager) -> Result<Self, TextError> {
        let (ascent, line_height) = manager.primary_metrics()?;
        Ok(Self {
            manager,
            ascent,
            line_height,
        })
    }

    /// Distance from the top of a line to its baseline, in logical pixels.
    pub fn ascent(&self) -> f32 {
        self.ascent
    }

    pub fn line_height(&self) -> f32 {
        self.line_height
    }

    /// Width of one line in logical pixels.
    pub fn measure(&mut self, text: &str) -> f32 {
        self.manager.measure(text).unwrap_or(0.0)
    }

    /// `text` shortened with an ellipsis to fit `max_width`.
    pub fn fit(&mut self, text: &str, max_width: f32) -> String {
        self.manager
            .fit(text, max_width)
            .unwrap_or_else(|_| String::new())
    }

    /// `text` broken into lines no wider than `max_width`, at spaces; a
    /// single word wider than the line is shortened with an ellipsis.
    pub fn wrap(&mut self, text: &str, max_width: f32) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        let mut line = String::new();
        for word in text.split_whitespace() {
            let candidate = if line.is_empty() {
                word.to_owned()
            } else {
                format!("{line} {word}")
            };
            if line.is_empty() || self.measure(&candidate) <= max_width {
                line = candidate;
            } else {
                lines.push(std::mem::take(&mut line));
                line = word.to_owned();
            }
        }
        if !line.is_empty() {
            lines.push(line);
        }
        lines.into_iter().map(|l| self.fit(&l, max_width)).collect()
    }

    pub fn draw(&mut self, canvas: &mut Canvas, x: f32, baseline_y: f32, text: &str, color: Color) {
        let _ = self.manager.draw(canvas, x, baseline_y, text, color);
    }
}

/// Where a running window gets a newer font catalog from.
pub trait FontFeed {
    /// A renderer for a newer catalog generation, once; `None` while the
    /// catalog has not changed or a complete replacement is not ready.
    fn replacement(&mut self) -> Option<TextRunManager>;
}

/// A [`FontFeed`] over the live session catalog (`FontCatalogWatch`): the
/// catalog is replaced whole, only after it validated.
pub struct CatalogFeed {
    watch: Arc<FontCatalogWatch>,
    size: f32,
}

impl CatalogFeed {
    pub fn new(watch: Arc<FontCatalogWatch>, size: f32) -> Self {
        Self { watch, size }
    }
}

impl FontFeed for CatalogFeed {
    fn replacement(&mut self) -> Option<TextRunManager> {
        self.watch.try_changed()?;
        let snapshot = self.watch.snapshot();
        TextRunManager::from_snapshot(snapshot.as_ref(), self.size).ok()
    }
}
