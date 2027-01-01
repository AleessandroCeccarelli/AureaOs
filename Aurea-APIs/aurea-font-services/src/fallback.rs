// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Font Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Backend-neutral face requests and complete-grapheme coverage contracts.

mod coverage;
mod request;

pub use coverage::{FontCoverageProvider, ParsedFontFace};
pub use request::{
    CoverageStatus, FallbackRequest, FallbackResult, FontRequest, MissingGlyphPolicy,
};
