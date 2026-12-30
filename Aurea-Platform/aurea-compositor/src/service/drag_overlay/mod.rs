// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Renderer-facing drag icon overlay and buffer lease lifecycle.

mod manager;
mod snapshot;

pub use manager::DragOverlayManager;
pub use snapshot::DragOverlayFrame;
