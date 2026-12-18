// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal links
// Copyright (C) 2026 Alessandro Ceccarelli

//! Clickable links in terminal output. Files: `detect` (URLs in a row of
//! cells) and `open` (hand a URL to the desktop's default handler).

mod detect;
mod open;

pub use detect::{LinkSpan, link_at};
pub use open::open_link;
