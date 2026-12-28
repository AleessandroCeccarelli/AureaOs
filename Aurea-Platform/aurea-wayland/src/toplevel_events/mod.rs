// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Lifecycle of xdg_toplevel windows, reported to the compositor.
//!
//! The protocol layer owns the Wayland objects; the window policy owns window
//! identities. This module is the one-way channel between them: the protocol
//! pushes events, the compositor drains them with
//! `WaylandCoreState::take_toplevel_events` and mirrors them into its window
//! model.
//!
//! - `event`: what can happen to a toplevel
//! - `queue`: the bounded queue shared by the protocol objects

mod event;
mod queue;

pub use event::XdgToplevelEvent;
pub use queue::{BoundedSharedQueue, MAX_TOPLEVEL_EVENTS};

/// The queue the protocol objects push toplevel events into.
pub type ToplevelEventQueue = BoundedSharedQueue<XdgToplevelEvent>;
