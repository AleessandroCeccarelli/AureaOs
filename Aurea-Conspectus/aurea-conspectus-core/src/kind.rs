// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

/// The families of document Conspectus can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentKind {
    /// A still image (JPEG, PNG, BMP, TIFF, WebP, AVIF).
    Image(aurea_media::ImageFormat),
    /// A paged PDF document.
    Pdf,
    /// Plain text.
    Text,
}
