// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Input Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Keyboard-specific native identity translation.

mod hid_usage;
mod meaning;

pub use hid_usage::physical_key_identity_from_evdev;
pub use meaning::{keyboard_key_meaning_from_keysym, to_aurea_keyboard_event};
