// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Core
// Copyright (C) 2026 Alessandro Ceccarelli

//! Platform-isolated process and PTY foundation for Aurea Terminal.
//!
//! The core deliberately owns no window, renderer, toolkit or compositor
//! objects. UI code communicates with a session through bounded input and
//! output channels so child-process I/O never runs on the graphical thread.

mod decoder;
mod dimensions;
mod engine;
mod error;
mod pty;
mod screen;
mod session;
mod vt;
mod welcome;

pub use decoder::Utf8Decoder;
pub use dimensions::TerminalSize;
pub use engine::TerminalEngine;
pub use error::{SessionError, SessionResult};
pub use pty::PtyPair;
pub use screen::{Cell, CellStyle, TerminalColor, TerminalScreen};
pub use session::{SessionEvent, TerminalSession};
pub use vt::{TerminalModes, VtEmulator};
pub use welcome::SystemSummary;
