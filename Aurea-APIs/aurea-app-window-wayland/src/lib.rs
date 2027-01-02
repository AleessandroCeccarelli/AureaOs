// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — App Window (Wayland)
// Copyright (C) 2026 Alessandro Ceccarelli

//! Runs an [`aurea_app_window::App`] as a native Wayland client: an
//! xdg-shell window, shared-memory frames, keyboard with auto-repeat,
//! pointer, exact HiDPI scale and cursor shapes. Wayland only; there is no
//! X11 path. Protocols the compositor does not offer (fractional scale,
//! viewporter, server-side decoration, cursor shape) are optional: the
//! window falls back to what is there and says so through
//! [`aurea_app_window::WindowState`].

mod connection;
mod cursor_shape;
mod drop;
mod error;
mod globals;
mod host;
mod keyboard;
mod keymap;
mod output;
mod pointer;
mod requests;
mod run;
mod scaling;
mod seat;
mod shm;
mod surface;
mod window;

pub use error::RunError;
pub use run::run;
