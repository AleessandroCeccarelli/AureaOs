// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Screen Model
// Copyright (C) 2026 Alessandro Ceccarelli

//! Grapheme-aware terminal cell representation.

use crate::CellAttributes;

/// Display width of a cell in terminal columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellWidth {
    Single,
    Double,
    Continuation,
}

/// A single grapheme cluster and its rendering attributes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell {
    pub text: String,
    pub width: CellWidth,
    pub attributes: CellAttributes,
    /// First cell of a shell prompt (OSC 133;A); used to jump between prompts.
    pub prompt_start: bool,
    /// Target of an OSC 8 hyperlink this cell was printed under. The UI opens
    /// it only on an explicit user action, never automatically.
    pub link: Option<std::sync::Arc<str>>,
}

impl Cell {
    pub fn blank(attributes: CellAttributes) -> Self {
        Self {
            text: String::from(" "),
            width: CellWidth::Single,
            attributes,
            prompt_start: false,
            link: None,
        }
    }

    pub fn continuation(attributes: CellAttributes) -> Self {
        Self {
            text: String::new(),
            width: CellWidth::Continuation,
            attributes,
            prompt_start: false,
            link: None,
        }
    }
}

impl Default for Cell {
    fn default() -> Self {
        Self::blank(CellAttributes::default())
    }
}
