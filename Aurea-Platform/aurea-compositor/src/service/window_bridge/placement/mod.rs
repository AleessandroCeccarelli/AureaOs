// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Where a new window appears.
//!
//! - A window opens centred in the work area of the display the pointer is on.
//! - The next window of the same application is offset down and to the right
//!   (a cascade); at the edge of the work area it starts again at the
//!   top-left corner.
//! - A dialog is centred on its parent window.
//! - The size is the one the client asked for or its first buffer has, or
//!   else 60% of the work area up to 1280x800, kept within the client's own
//!   limits and never larger than the work area.
//!
//! - `request`: what the client said, and the policy constants
//! - `size`: the size of the window
//! - `position`: centring, cascading and keeping a window on the display
//! - `cascade`: which applications have windows open, and where the last went

mod cascade;
mod position;
mod request;
mod size;

pub use cascade::Cascade;
pub use position::{cascade_position, centered, dialog_position};
pub use request::{CASCADE_STEP, DEFAULT_MAX_SIZE, DEFAULT_SIZE_PERCENT, PlacementRequest};
pub use size::choose_size;
