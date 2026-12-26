// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Double-buffered xdg_surface window geometry state.

mod bounds;
mod effective;
mod manager;
mod rectangle;
mod state;

pub(super) use bounds::SurfaceTreeBounds;
pub(super) use effective::EffectiveWindowGeometry;
pub(super) use manager::WindowGeometryManager;
pub(super) use rectangle::WindowGeometry;
pub(super) use state::WindowGeometryError;
