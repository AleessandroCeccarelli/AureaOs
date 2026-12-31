// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_core::DocumentError;
use lopdf::{Document, LoadOptions};

use crate::PagesError;

/// A PDF whose pages can be rotated, removed, reordered and combined.
pub struct PageEditor {
    pub(crate) document: Document,
}

impl PageEditor {
    /// Opens a PDF that is not protected.
    pub fn open(bytes: &[u8]) -> Result<Self, PagesError> {
        if bytes.is_empty() {
            return Err(DocumentError::Empty.into());
        }
        match Document::load_mem(bytes) {
            Ok(document) if document.is_encrypted() => Err(DocumentError::PasswordRequired.into()),
            Ok(document) => Self::checked(document),
            Err(_) if looks_encrypted(bytes) => Err(DocumentError::PasswordRequired.into()),
            Err(_) => Err(DocumentError::Corrupt.into()),
        }
    }

    /// Opens a PDF protected by a password.
    pub fn open_with_password(bytes: &[u8], password: &str) -> Result<Self, PagesError> {
        if bytes.is_empty() {
            return Err(DocumentError::Empty.into());
        }
        match Document::load_mem_with_options(bytes, LoadOptions::with_password(password)) {
            Ok(document) => Self::checked(document),
            Err(_) if looks_encrypted(bytes) => Err(DocumentError::WrongPassword.into()),
            Err(_) => Err(DocumentError::Corrupt.into()),
        }
    }

    fn checked(document: Document) -> Result<Self, PagesError> {
        if document.get_pages().is_empty() {
            return Err(DocumentError::Corrupt.into());
        }
        Ok(Self { document })
    }

    /// Number of pages.
    pub fn page_count(&self) -> usize {
        self.document.get_pages().len()
    }

    /// The document as PDF bytes.
    pub fn to_bytes(&mut self) -> Result<Vec<u8>, PagesError> {
        self.document.prune_objects();
        let mut out = Vec::new();
        self.document
            .save_to(&mut out)
            .map_err(|_| PagesError::Write)?;
        Ok(out)
    }
}

fn looks_encrypted(bytes: &[u8]) -> bool {
    bytes.windows(8).any(|window| window == b"/Encrypt")
}
