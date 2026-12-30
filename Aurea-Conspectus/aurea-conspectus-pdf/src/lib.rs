// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

//! PDF back end of Conspectus: opens a PDF and draws its pages through the
//! pure-Rust `hayro` renderer. Only this crate knows about `hayro`.

mod document;

pub use document::PdfDocument;
