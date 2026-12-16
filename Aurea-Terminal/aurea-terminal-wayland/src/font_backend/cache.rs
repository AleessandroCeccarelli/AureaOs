// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal font backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded glyph-image cache with first-in-first-out eviction.

use std::collections::{HashMap, VecDeque};

use crate::GlyphBitmap;

pub(super) const MAX_CACHE_ENTRIES: usize = 8192;
pub(super) const MAX_CACHE_BYTES: usize = 32 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct GlyphKey {
    pub face: usize,
    pub glyph_id: u32,
    pub synthetic_bold: bool,
    pub synthetic_italic: bool,
}

/// `None` is cached too: whitespace glyphs have no image.
#[derive(Default)]
pub(super) struct GlyphCache {
    entries: HashMap<GlyphKey, Option<GlyphBitmap>>,
    order: VecDeque<GlyphKey>,
    bytes: usize,
}

impl GlyphCache {
    pub(super) fn get(&self, key: &GlyphKey) -> Option<&Option<GlyphBitmap>> {
        self.entries.get(key)
    }

    pub(super) fn insert(&mut self, key: GlyphKey, value: Option<GlyphBitmap>) {
        let cost = value.as_ref().map_or(0, |bitmap| bitmap.pixels.len());
        if cost > MAX_CACHE_BYTES {
            return;
        }
        while !self.order.is_empty()
            && (self.entries.len() >= MAX_CACHE_ENTRIES || self.bytes + cost > MAX_CACHE_BYTES)
        {
            self.evict_oldest();
        }
        if self.entries.insert(key, value).is_none() {
            self.order.push_back(key);
        }
        self.bytes += cost;
    }

    fn evict_oldest(&mut self) {
        if let Some(oldest) = self.order.pop_front()
            && let Some(Some(bitmap)) = self.entries.remove(&oldest)
        {
            self.bytes = self.bytes.saturating_sub(bitmap.pixels.len());
        }
    }

    pub(super) fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
        self.bytes = 0;
    }

    pub(super) fn len(&self) -> usize {
        self.entries.len()
    }

    pub(super) fn bytes(&self) -> usize {
        self.bytes
    }
}
