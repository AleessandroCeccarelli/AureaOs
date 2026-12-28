// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Publishing the displays to Wayland clients as `wl_output`.
//!
//! The display contract (`DisplayDescriptor`, `DisplayLayout`) is translated
//! here into the Wayland layer's own description, so `aurea-wayland` never
//! depends on display policy.
//!
//! - `identity`: the stable Wayland output id of a display
//! - `adapter`: one display and its placement to one output description
//! - `list`: the layout to the full list of outputs

mod adapter;
mod identity;
mod list;

pub use adapter::output_description;
pub use identity::output_id;
pub use list::output_descriptions;
