// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Quick Look
// Copyright (C) 2026 Alessandro Ceccarelli

//! Quick Look: select a file, press Space, see it at once; press Space or Esc
//! to put it away.
//!
//! This crate holds the parts that do not depend on a window: deciding what a
//! file is and whether it can really be previewed today, and the small state
//! machine of the Space-bar preview (open, close, step through a selection).
//! The preview window itself, and the file manager that asks for it, build on
//! this API. Third-party file managers can use it too.

mod classify;
mod item;
mod kind;
mod session;
mod support;

pub use classify::{Classification, classify, classify_package};
pub use item::QuickLookItem;
pub use kind::PreviewKind;
pub use session::{Effect, Key, QuickLook};
pub use support::{Support, Unavailable, support};
