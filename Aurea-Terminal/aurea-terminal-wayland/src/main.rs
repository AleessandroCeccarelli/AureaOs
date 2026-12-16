// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland window
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native Aurea Terminal executable. All behavior lives in the library's
//! display-independent view controller; `host` only speaks Wayland.

mod host;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    host::run()
}
