// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Preview
// Copyright (C) 2026 Alessandro Ceccarelli

//! Appearance mode, mirroring `aurea_compositor::desktop::DesktopTheme`.
//!
//! The compositor type cannot be linked here (the crate pulls in the whole
//! Smithay stack), so the two-variant enum is restated; the raster code that
//! consumes it is the compositor's own.

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DesktopTheme {
    #[default]
    Light,
    Dark,
}
