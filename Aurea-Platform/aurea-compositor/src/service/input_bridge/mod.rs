// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! From input events to the seat.
//!
//! The input stack reports what the hardware did (`InputEvent`); the seat
//! tells Wayland clients. Between them the compositor decides where the
//! pointer is, which window is under it, and which window has the keyboard.
//!
//! - `port`: what the router needs from the seat
//! - `pointer`: the pointer position and the area it may move in
//! - `hit_test`: the window under a point
//! - `modifiers`: the modifier state sent to clients
//! - `router`: the decisions for each event

mod hit_test;
mod modifiers;
mod pointer;
mod port;
mod router;

pub use hit_test::{WindowHit, window_at};
pub use modifiers::ModifierTracker;
pub use pointer::{PointerArea, PointerPosition};
pub use port::SeatPort;
pub use router::{InputRouter, RoutedInput};
