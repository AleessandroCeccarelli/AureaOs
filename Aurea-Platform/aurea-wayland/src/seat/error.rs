// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Why a seat operation was refused.

/// Failures reported to the compositor when it drives the seat.
#[derive(Debug)]
pub enum SeatError {
    /// The keyboard capability needs a keymap first.
    KeyboardNeedsKeymap,
    /// The keymap is empty, too large or contains a NUL byte.
    InvalidKeymap,
    /// The keymap could not be written to a file for the clients.
    KeymapFile(std::io::Error),
    /// The surface is not a live surface of this display.
    UnknownSurface,
}
