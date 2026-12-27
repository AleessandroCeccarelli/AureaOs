// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Concrete desktop runtime construction on the Shell-owned compositor worker.

mod display;
mod session;
mod worker_entry;

pub use worker_entry::run_native_compositor;
