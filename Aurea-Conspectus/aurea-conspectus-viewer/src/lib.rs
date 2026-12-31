// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

//! What a Conspectus window needs between a document and the screen, with
//! no window and no drawing library: pages stacked for continuous scrolling,
//! the scroll position (kept steady while zooming), a cache of drawn pages
//! and the composition of one frame. Everything is in device pixels; the
//! caller multiplies zoom by the window scale before it asks.

mod cache;
mod compose;
mod layout;
mod scroll;

pub use cache::{CacheKey, PageCache};
pub use compose::{Colors, compose};
pub use layout::{PageLayout, Rect};
pub use scroll::Scroll;
