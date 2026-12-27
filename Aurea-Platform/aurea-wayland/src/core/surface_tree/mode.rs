// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Client-selected subsurface commit mode.

/// Requested mode. Effective synchronization also depends on every ancestor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::core) enum SubsurfaceMode {
    #[default]
    Synchronized,
    Desynchronized,
}
