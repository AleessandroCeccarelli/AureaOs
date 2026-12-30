// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_media::{DEFAULT_DECODE_LIMITS, DecodedImage, decode};

use crate::{DocumentError, DocumentKind, PageSize, detect_kind};

/// A decoded still image. It has exactly one page.
#[derive(Debug, Clone)]
pub struct ImageDocument {
    image: DecodedImage,
}

impl ImageDocument {
    /// Decodes `bytes` under the media service's limits. Call from a worker
    /// thread: decoding can take long.
    pub fn open(bytes: &[u8]) -> Result<Self, DocumentError> {
        if bytes.is_empty() {
            return Err(DocumentError::Empty);
        }
        let Some(DocumentKind::Image(format)) = detect_kind("", bytes) else {
            return Err(DocumentError::Unsupported);
        };
        Ok(Self {
            image: decode(format, bytes, DEFAULT_DECODE_LIMITS)?,
        })
    }

    pub fn image(&self) -> &DecodedImage {
        &self.image
    }

    pub fn page_size(&self) -> PageSize {
        PageSize {
            width: self.image.width() as f32,
            height: self.image.height() as f32,
        }
    }
}
