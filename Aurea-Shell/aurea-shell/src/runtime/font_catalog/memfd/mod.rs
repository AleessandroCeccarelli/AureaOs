// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Linux immutable font descriptor preparation.

mod cache;
mod manager;
mod worker;

pub(crate) use cache::{PreparedFontCache, PreparedFontDescriptor, PreparedFontKey};
pub(crate) use manager::{SealedFontMemfd, create_sealed_font_memfd};
pub(crate) use worker::{FontDescriptorPreparer, FontPreparationError};
