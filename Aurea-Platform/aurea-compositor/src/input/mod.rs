// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Input policy and routing for desktop interactions.

pub mod coordinator;
pub mod cursor_animation;
pub mod cursor_theme;
pub mod cursor_trail;
pub mod interaction;
#[cfg(feature = "drm")]
pub mod pointer_acceleration;
pub mod pointer_settings;
pub mod pointer_shake;
pub mod pointing;
pub mod providers;
pub mod shortcuts;
pub(crate) mod xcursor_file;
