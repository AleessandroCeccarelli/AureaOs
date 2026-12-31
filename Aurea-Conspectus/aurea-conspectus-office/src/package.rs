// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use std::io::{Cursor, Read};

use zip::ZipArchive;

use crate::OfficeError;

/// Largest package accepted (256 MiB).
pub const MAX_PACKAGE_BYTES: usize = 256 * 1024 * 1024;
/// Largest single part read after decompression (128 MiB); stops zip bombs.
pub const MAX_PART_BYTES: u64 = 128 * 1024 * 1024;

/// An opened ZIP package (the container of `.docx`, `.xlsx`, ...).
pub(crate) struct Package<'a> {
    archive: ZipArchive<Cursor<&'a [u8]>>,
}

impl<'a> Package<'a> {
    pub(crate) fn open(bytes: &'a [u8]) -> Result<Self, OfficeError> {
        if bytes.len() > MAX_PACKAGE_BYTES {
            return Err(OfficeError::TooLarge);
        }
        if !bytes.starts_with(b"PK") {
            // Encrypted Office packages are not ZIP: they start with the
            // OLE2 signature.
            return Err(if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) {
                OfficeError::Encrypted
            } else {
                OfficeError::NotThisFormat
            });
        }
        let archive = ZipArchive::new(Cursor::new(bytes)).map_err(|_| OfficeError::Corrupt)?;
        Ok(Self { archive })
    }

    pub(crate) fn has_part(&self, name: &str) -> bool {
        self.archive
            .file_names()
            .any(|part| part.is_ok_and(|part| part == name))
    }

    /// The decompressed part, or `None` when the package has no such part.
    pub(crate) fn read_part(&mut self, name: &str) -> Result<Option<Vec<u8>>, OfficeError> {
        let file = match self.archive.by_name(name) {
            Ok(file) => file,
            Err(zip::result::ZipError::FileNotFound) => return Ok(None),
            Err(_) => return Err(OfficeError::Corrupt),
        };
        let mut out = Vec::new();
        file.take(MAX_PART_BYTES + 1)
            .read_to_end(&mut out)
            .map_err(|_| OfficeError::Corrupt)?;
        if out.len() as u64 > MAX_PART_BYTES {
            return Err(OfficeError::TooLarge);
        }
        Ok(Some(out))
    }

    pub(crate) fn require_part(&mut self, name: &str) -> Result<Vec<u8>, OfficeError> {
        self.read_part(name)?.ok_or(OfficeError::NotThisFormat)
    }
}
