// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Keyboard-focus indicator rendering modules.

#[path = "window_focus/geometry.rs"]
mod geometry;
#[path = "window_focus/manager.rs"]
mod manager;

pub use manager::GlesWindowFocusManager;
