// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal font backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! One loaded font face shared by shaping, metrics and rasterization.

use std::path::Path;
use std::sync::Arc;

use super::error::FontBackendError;

/// Upper bound for a single font file (64 MiB); larger files are refused.
pub(super) const MAX_FONT_FILE_BYTES: u64 = 64 * 1024 * 1024;

pub(super) struct Face {
    data: Arc<Vec<u8>>,
    index: u32,
    shaper_font: harfrust::Font,
}

impl Face {
    pub(super) fn load(path: &Path, index: u32) -> Result<Self, FontBackendError> {
        let metadata = std::fs::metadata(path).map_err(|_| FontBackendError::Unreadable)?;
        if metadata.len() > MAX_FONT_FILE_BYTES {
            return Err(FontBackendError::InvalidFont);
        }
        let data = std::fs::read(path).map_err(|_| FontBackendError::Unreadable)?;
        Self::from_bytes(data, index)
    }

    pub(super) fn from_bytes(data: Vec<u8>, index: u32) -> Result<Self, FontBackendError> {
        // Validate every parser we rely on up front so later calls cannot fail on open.
        skrifa::FontRef::from_index(&data, index).map_err(|_| FontBackendError::InvalidFont)?;
        swash::FontRef::from_index(&data, index as usize).ok_or(FontBackendError::InvalidFont)?;
        let shaper_font =
            harfrust::Font::new(data.clone(), index).ok_or(FontBackendError::InvalidFont)?;
        Ok(Self {
            data: Arc::new(data),
            index,
            shaper_font,
        })
    }

    pub(super) fn shaper_font(&self) -> &harfrust::Font {
        &self.shaper_font
    }

    pub(super) fn skrifa(&self) -> Option<skrifa::FontRef<'_>> {
        skrifa::FontRef::from_index(&self.data, self.index).ok()
    }

    pub(super) fn swash(&self) -> Option<swash::FontRef<'_>> {
        swash::FontRef::from_index(&self.data, self.index as usize)
    }
}
