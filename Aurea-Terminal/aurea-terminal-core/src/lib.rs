// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Core
// Copyright (C) 2026 Alessandro Ceccarelli

//! Platform-specific process and PTY primitives for Aurea Terminal.
//!
//! This crate deliberately contains no Wayland client, widget toolkit or
//! terminal presentation code. The application shell owns presentation;
//! this crate owns the Unix PTY and child-session boundary.

mod error;
mod keyboard;
mod metrics;
mod pty;
mod session;
mod size;

pub use error::{SessionError, SessionResult};
pub use keyboard::{KeyCode, KeyModifiers, KeyboardMode, encode_key, encode_paste};
pub use metrics::{CellMetrics, GeometryError, PixelSize, TerminalGeometry};
pub use pty::PtyPair;
pub use session::{MAX_INPUT_CHUNK_BYTES, SessionEvent, TerminalSession};
pub use size::{DEFAULT_COLUMNS, DEFAULT_ROWS, TerminalSize};
