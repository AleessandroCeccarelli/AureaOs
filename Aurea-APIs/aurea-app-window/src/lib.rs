// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — App Window
// Copyright (C) 2026 Alessandro Ceccarelli

//! The window model of AureaOS applications.
//!
//! An application implements [`App`]: it receives [`Event`]s, answers with
//! [`Request`]s through a [`Context`], and hands over a finished [`Frame`]
//! when it is asked to paint. It never sees Wayland, file descriptors or the
//! compositor. A back end (today `aurea-app-window-wayland`) owns the
//! connection and runs the application; the same application can therefore
//! be tested without a display and moved to another back end unchanged.
//!
//! This crate has no window, no drawing and no I/O. Coordinates are logical
//! pixels; a frame has `scale` device pixels per logical pixel.

mod app;
mod clicks;
mod context;
mod cursor;
mod edge;
mod event;
mod frame;
mod key;
mod pointer;
mod repeat;
mod scale;
mod scroll;
mod state;

pub use app::{App, PaintInfo, WindowConfig};
pub use clicks::{ClickCount, ClickTracker};
pub use context::{Context, Request};
pub use cursor::Cursor;
pub use edge::{ResizeEdge, edge_at};
pub use event::Event;
pub use frame::{Frame, FrameError};
pub use key::{KeyEvent, Modifiers};
pub use pointer::{PointerButton, PointerEvent};
pub use repeat::{RepeatTiming, repeat_timing};
pub use scale::ScaleTracker;
pub use scroll::{ScrollAccumulator, ScrollDelta};
pub use state::WindowState;
pub use xkeysym::Keysym;
