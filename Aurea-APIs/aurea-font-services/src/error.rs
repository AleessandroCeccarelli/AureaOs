// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Font Services
// Copyright (C) 2026 Alessandro Ceccarelli

/// Result type used by the shared font service.
pub type FontServiceResult<T> = Result<T, FontServiceError>;

/// Typed failures exposed without leaking backend implementation details.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FontServiceError {
    EmptyFontData,
    FontSourceUnavailable,
    FontFileTooLarge,
    CatalogBudgetExceeded,
    DuplicateFaceId,
    DuplicateSourceFace,
    MultiplePrimaryFaces,
    InvalidFaceMetadata,
    DuplicateVariationAxis,
    UnsupportedVariationAxis,
    CatalogUnavailable,
    CatalogGenerationNotNewer,
    CatalogGenerationExhausted,
    CatalogLockUnavailable,
    RefreshLockUnavailable,
    RefreshDeadlineOverflow,
    RefreshRequestSequenceExhausted,
    InvalidRefreshTicket,
    FaceUnavailable,
    MissingGlyphCoverage,
    EmptyGrapheme,
    ResourceLimit,
    CacheUnavailable,
}
