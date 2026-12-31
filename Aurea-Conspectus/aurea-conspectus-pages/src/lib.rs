// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

//! Page operations on PDF files for Conspectus: rotate, delete, reorder,
//! extract, insert and merge pages, then write the result as a new PDF.
//! Only this crate knows about `lopdf`. Page numbers are zero-based.
//!
//! Files that were opened with a password are written back **without**
//! protection; encrypting on export is a separate feature.

mod arrange;
mod editor;
mod error;
mod insert;
mod rotate;
mod tree;

pub use editor::PageEditor;
pub use error::PagesError;
