// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Clipboard transfer limits shared by trusted providers and application clients.

use std::time::Duration;

/// Maximum number of MIME representations in one clipboard offer.
pub const MAX_CLIPBOARD_MIME_TYPES: usize = 32;
/// Maximum UTF-8 length of one MIME type identifier.
pub const MAX_CLIPBOARD_MIME_TYPE_BYTES: usize = 255;
/// Maximum size of one transfer chunk.
pub const MAX_CLIPBOARD_CHUNK_BYTES: usize = 64 * 1024;
/// Maximum total size of one clipboard transfer (256 MiB).
pub const MAX_CLIPBOARD_TRANSFER_BYTES: u64 = 256 * 1024 * 1024;
/// Maximum idle time without a clipboard payload chunk before a transfer is closed.
pub const CLIPBOARD_TRANSFER_IDLE_TIMEOUT: Duration = Duration::from_secs(30);
/// Bounded in-flight chunks per transfer (at most 512 KiB per direction).
pub const CLIPBOARD_TRANSFER_QUEUE_CHUNKS: usize = 8;

/// Opaque generation-aware identity for the current clipboard offer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
