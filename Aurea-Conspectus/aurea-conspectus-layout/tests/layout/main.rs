// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

//! Public-API tests of the layout. Pages are checked by drawing the PDF with
//! the real PDF back end and looking at the pixels.
//!
//! The tests need a TrueType font. They look for Liberation, DejaVu or Noto
//! in the usual system places and are skipped, with a message, when the
//! machine has none.

mod image;
mod plain;
mod sheet;
mod support;
mod word;
