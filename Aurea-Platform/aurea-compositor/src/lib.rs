// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native compositor reconstruction boundary.
//!
//! The compositor owns its event loop and registers platform readiness sources
//! on the thread that creates and dispatches it. Wayland protocol resources,
//! window policy, input policy and display policy remain in their respective
//! AureaOS-owned services.

pub mod event_loop;
pub mod renderer;
pub mod scene;
pub mod service;
pub mod wayland;
