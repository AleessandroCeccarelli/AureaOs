// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! xdg_wm_base resource lifecycle and client-scoped protocol state.

mod children;
mod ping;
mod state;

pub(super) use children::{WmBaseChildLease, WmBaseChildTracker};
pub(super) use state::WmBaseObjectData;
