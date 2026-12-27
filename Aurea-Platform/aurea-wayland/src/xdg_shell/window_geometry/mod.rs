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

pub(in crate::xdg_shell) use bounds::SurfaceTreeBounds;
pub(in crate::xdg_shell) use effective::EffectiveWindowGeometry;
pub(in crate::xdg_shell) use manager::WindowGeometryManager;
pub(in crate::xdg_shell) use rectangle::WindowGeometry;
pub(in crate::xdg_shell) use state::WindowGeometryError;
