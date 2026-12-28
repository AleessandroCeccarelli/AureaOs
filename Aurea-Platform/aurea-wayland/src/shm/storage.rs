// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Reading a client's pool file without mapping it.

use std::fs::File;
use std::os::fd::OwnedFd;
use std::os::unix::fs::FileExt;

/// Why the pool file could not be used or read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StorageError {
    /// The descriptor is not a regular file or memfd.
    NotRegularFile,
    /// The file is shorter than the size the client announced.
    TooSmall,
    /// The file shrank after it was shared, so the data is gone.
    Truncated,
    Io,
}

/// The pool's backing file. Reads use `pread`, never `mmap`.
#[derive(Debug)]
pub struct ShmStorage {
    file: File,
}

impl ShmStorage {
    /// Takes the client's descriptor; `size` is the length it announced.
    pub fn new(fd: OwnedFd, size: u64) -> Result<Self, StorageError> {
        let file = File::from(fd);
        let metadata = file.metadata().map_err(|_| StorageError::Io)?;
        if !metadata.is_file() {
            return Err(StorageError::NotRegularFile);
        }
        let storage = Self { file };
        storage.ensure_len(size)?;
        Ok(storage)
    }

    /// Fails unless the file is currently at least `size` bytes long.
    pub fn ensure_len(&self, size: u64) -> Result<(), StorageError> {
        let length = self.file.metadata().map_err(|_| StorageError::Io)?.len();
        if length >= size {
            Ok(())
        } else {
            Err(StorageError::TooSmall)
        }
    }

    /// Fills `buffer` from `offset`; a short read means the file was truncated.
    pub fn read_exact_at(&self, offset: u64, buffer: &mut [u8]) -> Result<(), StorageError> {
        let mut done = 0;
        while done < buffer.len() {
            match self.file.read_at(&mut buffer[done..], offset + done as u64) {
                Ok(0) => return Err(StorageError::Truncated),
                Ok(read) => done += read,
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => return Err(StorageError::Io),
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../tests/unit/shm_storage_tests.rs"]
mod tests;
