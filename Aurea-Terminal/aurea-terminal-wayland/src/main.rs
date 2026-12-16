// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland window
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native Aurea Terminal executable. The reusable host entry points live in
//! the library so the trusted AureaOS launcher can inject application services.

fn main() -> Result<(), Box<dyn std::error::Error>> {
    aurea_terminal_wayland::host::run()
}
