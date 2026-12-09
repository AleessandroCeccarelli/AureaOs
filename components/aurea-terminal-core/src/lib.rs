// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Core
// Copyright (C) 2026 Alessandro Ceccarelli

//! Platform-isolated process and PTY foundation for Aurea Terminal.
//!
//! The core deliberately owns no window, renderer, toolkit or compositor
//! objects. UI code communicates with a session through bounded input and
//! output channels so child-process I/O never runs on the graphical thread.

mod dimensions;
mod error;
mod pty;
mod session;

pub use dimensions::TerminalSize;
pub use error::{SessionError, SessionResult};
pub use pty::PtyPair;
pub use session::{SessionEvent, TerminalSession};
