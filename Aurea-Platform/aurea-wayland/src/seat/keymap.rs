// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! The keymap handed to keyboard clients as a file descriptor.

use std::{
    fs::{File, OpenOptions},
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::PathBuf,
    sync::Arc,
};

use super::error::SeatError;

/// Largest keymap accepted, in bytes. Real xkb keymaps are a few hundred KiB.
pub const MAX_KEYMAP_BYTES: usize = 1024 * 1024;

/// An xkb keymap in an unlinked file. Clients receive a duplicate of the
/// descriptor and map it read-only; the file has no name on disk.
#[derive(Clone, Debug)]
pub struct KeymapFile {
    file: Arc<File>,
    size: u32,
}

impl KeymapFile {
    /// Writes `text` (xkb text format v1) plus the terminating NUL that
    /// clients expect, and removes the file name at once.
    pub fn new(text: &str) -> Result<Self, SeatError> {
        if text.is_empty() || text.len() >= MAX_KEYMAP_BYTES || text.contains('\0') {
            return Err(SeatError::InvalidKeymap);
        }
        let secret = crate::generate_token_secret().ok_or_else(|| {
            SeatError::KeymapFile(std::io::Error::other("no random source for a file name"))
        })?;
        let mut path = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        path.push(format!("aurea-keymap-{secret}"));
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
            .map_err(SeatError::KeymapFile)?;
        let _ = std::fs::remove_file(&path);
        file.write_all(text.as_bytes())
            .and_then(|()| file.write_all(&[0]))
            .map_err(SeatError::KeymapFile)?;
        let size = u32::try_from(text.len() + 1).map_err(|_| SeatError::InvalidKeymap)?;
        Ok(Self {
            file: Arc::new(file),
            size,
        })
    }

    pub fn file(&self) -> &File {
        &self.file
    }

    /// Size in bytes including the NUL terminator.
    pub fn size(&self) -> u32 {
        self.size
    }
}
