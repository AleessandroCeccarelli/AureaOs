// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Protocol-level tests: a real `wayland-client` talks to the server over a
//! socket pair, so binds, requests and events are exercised end to end.

mod client;
mod harness;

mod clipboard;
mod output;
mod seat;
mod toplevel;
