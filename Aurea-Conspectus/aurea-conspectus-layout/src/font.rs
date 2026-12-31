// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use std::sync::Arc;

use skrifa::raw::{FontRef, TableProvider};
use skrifa::{GlyphId, MetadataProvider, instance::Size};

/// The looks the layout can ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Slot {
    Regular,
    Bold,
    Italic,
    BoldItalic,
    Mono,
}

impl Slot {
    pub(crate) const ALL: [Slot; 5] = [
        Slot::Regular,
        Slot::Bold,
        Slot::Italic,
        Slot::BoldItalic,
        Slot::Mono,
    ];

    pub(crate) fn index(self) -> usize {
        self as usize
    }

    pub(crate) fn from_style(bold: bool, italic: bool) -> Self {
        match (bold, italic) {
            (false, false) => Self::Regular,
            (true, false) => Self::Bold,
            (false, true) => Self::Italic,
            (true, true) => Self::BoldItalic,
        }
    }
}

/// Fonts to draw with, supplied by the caller (the application gets them from
/// the AureaOS font service). Only TrueType-outline fonts (`.ttf`) are
/// accepted. A missing bold, italic or monospace face falls back to the
/// regular one; nothing is ever faked.
#[derive(Clone)]
pub struct FontSet {
    faces: [Option<Arc<Vec<u8>>>; 5],
}

impl FontSet {
    /// `regular` is required; `None` when it is not a usable font.
    pub fn new(regular: Vec<u8>) -> Option<Self> {
        let mut set = Self {
            faces: Default::default(),
        };
        set.set(Slot::Regular, regular).then_some(set)
    }

    /// Sets one face; false (and nothing changes) when the data is not a
    /// TrueType-outline font.
    pub fn set(&mut self, slot: Slot, data: Vec<u8>) -> bool {
        if !is_truetype(&data) {
            return false;
        }
        self.faces[slot.index()] = Some(Arc::new(data));
        true
    }

    pub fn with(mut self, slot: Slot, data: Vec<u8>) -> Self {
        self.set(slot, data);
        self
    }

    /// The slot actually used when `slot` is asked for.
    pub(crate) fn resolve(&self, slot: Slot) -> Slot {
        if self.faces[slot.index()].is_some() {
            slot
        } else {
            Slot::Regular
        }
    }

    pub(crate) fn data(&self, slot: Slot) -> &Arc<Vec<u8>> {
        self.faces[self.resolve(slot).index()]
            .as_ref()
            .expect("the regular face always exists")
    }

    pub(crate) fn measure(&self, slot: Slot) -> Measure<'_> {
        let data = self.data(slot);
        let font = FontRef::new(data).expect("validated when stored");
        let metrics = font.metrics(Size::unscaled(), skrifa::instance::LocationRef::default());
        Measure {
            units_per_em: f32::from(metrics.units_per_em.max(1)),
            ascent: metrics.ascent,
            descent: metrics.descent,
            leading: metrics.leading.max(0.0),
            font,
        }
    }
}

fn is_truetype(data: &[u8]) -> bool {
    FontRef::new(data).is_ok_and(|font| font.glyf().is_ok() && font.head().is_ok())
}

/// Measures text in one face.
pub(crate) struct Measure<'a> {
    font: FontRef<'a>,
    pub units_per_em: f32,
    pub ascent: f32,
    pub descent: f32,
    pub leading: f32,
}

impl Measure<'_> {
    /// The glyph for `ch` and its advance in font units, or `None` when the
    /// font has no glyph for it.
    pub(crate) fn glyph(&self, ch: char) -> Option<(u16, f32)> {
        let gid = self.font.charmap().map(ch)?;
        let id = u16::try_from(gid.to_u32()).ok()?;
        Some((id, self.advance(gid)))
    }

    fn advance(&self, gid: GlyphId) -> f32 {
        self.font
            .glyph_metrics(Size::unscaled(), skrifa::instance::LocationRef::default())
            .advance_width(gid)
            .unwrap_or(0.0)
    }

    /// Width of `ch` at `size` points; characters the font lacks count as the
    /// width of the missing-glyph box.
    pub(crate) fn width(&self, ch: char, size: f32) -> f32 {
        let units = match self.glyph(ch) {
            Some((_, advance)) => advance,
            None => self.advance(GlyphId::NOTDEF),
        };
        units * size / self.units_per_em
    }

    /// Line height at `size`.
    pub(crate) fn line_height(&self, size: f32) -> f32 {
        (self.ascent - self.descent + self.leading) * size / self.units_per_em
    }

    pub(crate) fn ascent_at(&self, size: f32) -> f32 {
        self.ascent * size / self.units_per_em
    }
}
