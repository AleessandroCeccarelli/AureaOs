// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Linux immutable font descriptor preparation.

mod manager;

pub(crate) use manager::{SealedFontMemfd, create_sealed_font_memfd};
