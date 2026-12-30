// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Streaming access to offered drag data.

use std::io::{self, Read, Write};

/// Supplies one advertised representation to a destination.
///
/// Implementations should stream data to `writer`; the compositor does not
/// need to buffer an entire file or directory payload in memory.
pub trait DragDataProvider: Send + Sync {
    fn mime_types(&self) -> Vec<String>;
    fn write_representation(&self, mime_type: &str, writer: &mut dyn Write) -> io::Result<()>;
}

/// Reads one representation received from a drag source.
pub trait DragDataReader: Send {
    fn mime_type(&self) -> &str;
    fn read_to(&mut self, reader: &mut dyn Read) -> io::Result<()>;
}
