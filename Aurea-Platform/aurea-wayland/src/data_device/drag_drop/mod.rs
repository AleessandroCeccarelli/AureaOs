// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! System drag-and-drop lifecycle and target tracking.

mod manager;
mod session;
mod visual;

pub(crate) use manager::DragDropManager;
pub(crate) use session::{DragSession, DragTarget};
pub use visual::DragIconSnapshot;
