// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — App Window (Wayland)
// Copyright (C) 2026 Alessandro Ceccarelli

//! Runs a real application window against a real compositor (`weston` with
//! its headless back end). The test is skipped, with a message, when
//! `weston` is not installed.

mod headless;
mod window;
