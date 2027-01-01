// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Font Services
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::{catalog::FontCatalog, face::FontFaceId, fallback::request::CoverageStatus};
/// selectors, emoji modifiers, flags, keycaps or ZWJ sequences. Backends that
/// cannot prove complete-cluster output must return `Unverified`.
///
/// The concrete parser and shaper types remain private to the adapter.
pub trait FontCoverageProvider: Send + Sync {
    fn coverage(
        &self,
        catalog: &FontCatalog,
        face_id: FontFaceId,
        grapheme: &str,
    ) -> crate::FontServiceResult<CoverageStatus>;
}

/// Parsed backend face capable of verifying the shaped output for one complete
/// extended grapheme cluster. Implementations must not report `Covered` from
/// scalar cmap membership alone. `Unverified` is the safe result whenever the
/// backend cannot establish complete-cluster output.
pub trait ParsedFontFace: Send + Sync {
    fn shape_cluster_coverage(&self, grapheme: &str) -> crate::FontServiceResult<CoverageStatus>;
}

