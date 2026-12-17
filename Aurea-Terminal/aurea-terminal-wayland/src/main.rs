// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland window
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native Wayland Terminal. Clipboard access is provided by the standard
//! Wayland data-device protocol, like every other Wayland application.

fn main() -> Result<(), Box<dyn std::error::Error>> {
    aurea_terminal_wayland::host::run()
}
