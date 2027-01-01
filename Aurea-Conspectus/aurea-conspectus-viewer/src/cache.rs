// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_core::{RasterPage, Rotation};

/// Which picture of which page: pages are drawn at a scale (in thousandths,
/// so keys compare exactly) and a rotation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CacheKey {
    pub page: usize,
    pub scale_milli: u32,
    pub rotation: Rotation,
}

impl CacheKey {
    pub fn new(page: usize, scale: f32, rotation: Rotation) -> Self {
        Self {
            page,
            scale_milli: (scale * 1000.0).round().max(1.0) as u32,
            rotation,
        }
    }
}

struct Entry {
    key: CacheKey,
    raster: RasterPage,
    used: u64,
}

/// Drawn pages, least recently used first out, within a byte budget.
pub struct PageCache {
    budget: usize,
    bytes: usize,
    clock: u64,
    entries: Vec<Entry>,
}

impl PageCache {
    pub fn new(budget_bytes: usize) -> Self {
        Self {
            budget: budget_bytes,
            bytes: 0,
            clock: 0,
            entries: Vec::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn bytes(&self) -> usize {
        self.bytes
    }

    pub fn contains(&self, key: CacheKey) -> bool {
        self.entries.iter().any(|entry| entry.key == key)
    }

    /// The picture for `key`, marked as just used.
    pub fn get(&mut self, key: CacheKey) -> Option<&RasterPage> {
        self.clock += 1;
        let clock = self.clock;
        let entry = self.entries.iter_mut().find(|entry| entry.key == key)?;
        entry.used = clock;
        Some(&entry.raster)
    }

    /// The best picture of `page` at any scale, for a quick stand-in while the
    /// right one is being drawn: the one nearest to `scale`.
    pub fn nearest(&mut self, page: usize, rotation: Rotation, scale: f32) -> Option<&RasterPage> {
        self.clock += 1;
        let clock = self.clock;
        let wanted = (scale * 1000.0).round() as i64;
        let entry = self
            .entries
            .iter_mut()
            .filter(|entry| entry.key.page == page && entry.key.rotation == rotation)
            .min_by_key(|entry| (i64::from(entry.key.scale_milli) - wanted).abs())?;
        entry.used = clock;
        Some(&entry.raster)
    }

    /// Like [`PageCache::nearest`] but only looks: it does not count as a use,
    /// so it can be called while other pictures are borrowed.
    pub fn nearest_ref(&self, page: usize, rotation: Rotation, scale: f32) -> Option<&RasterPage> {
        let wanted = (scale * 1000.0).round() as i64;
        self.entries
            .iter()
            .filter(|entry| entry.key.page == page && entry.key.rotation == rotation)
            .min_by_key(|entry| (i64::from(entry.key.scale_milli) - wanted).abs())
            .map(|entry| &entry.raster)
    }

    /// Counts every picture of `page` as just used, so what is on screen is
    /// the last to be dropped.
    pub fn mark_used(&mut self, page: usize) {
        self.clock += 1;
        let clock = self.clock;
        for entry in self
            .entries
            .iter_mut()
            .filter(|entry| entry.key.page == page)
        {
            entry.used = clock;
        }
    }

    /// Adds a picture, replacing one with the same key, and drops the least
    /// recently used ones until the budget holds. A picture larger than the
    /// whole budget is still kept, alone.
    pub fn insert(&mut self, key: CacheKey, raster: RasterPage) {
        self.remove(key);
        self.clock += 1;
        self.bytes += raster.rgba().len();
        self.entries.push(Entry {
            key,
            raster,
            used: self.clock,
        });
        while self.bytes > self.budget && self.entries.len() > 1 {
            let oldest = self
                .entries
                .iter()
                .enumerate()
                .min_by_key(|(_, entry)| entry.used)
                .map(|(index, _)| index)
                .unwrap_or(0);
            let removed = self.entries.swap_remove(oldest);
            self.bytes -= removed.raster.rgba().len();
        }
    }

    fn remove(&mut self, key: CacheKey) {
        if let Some(index) = self.entries.iter().position(|entry| entry.key == key) {
            let removed = self.entries.swap_remove(index);
            self.bytes -= removed.raster.rgba().len();
        }
    }

    /// Forgets everything (the document changed).
    pub fn clear(&mut self) {
        self.entries.clear();
        self.bytes = 0;
    }
}
