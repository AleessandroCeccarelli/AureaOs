// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Input Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Hardware-neutral keyboard domain.
//!
//! This module owns keyboard policy and logical state without depending on a
//! platform backend, device protocol, XKB implementation or compositor.

mod identification;
mod layout;
mod seat;

pub use identification::KeyboardIdentificationAssistant;
pub use layout::KeyboardLayoutService;
pub use seat::{KeyboardSeatKey, KeyboardSeatState, KeyboardTransition};
