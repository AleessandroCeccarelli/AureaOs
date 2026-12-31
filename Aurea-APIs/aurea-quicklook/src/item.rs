// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Quick Look
// Copyright (C) 2026 Alessandro Ceccarelli

use std::path::PathBuf;

use crate::PreviewKind;

/// One selected file or folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickLookItem {
    pub path: PathBuf,
    /// What it is, when it is something Quick Look can present; `None` for
    /// folders and for files it cannot (they get an information card).
    pub kind: Option<PreviewKind>,
    pub is_folder: bool,
}

impl QuickLookItem {
    pub fn file(path: impl Into<PathBuf>, kind: Option<PreviewKind>) -> Self {
        Self {
            path: path.into(),
            kind,
            is_folder: false,
        }
    }

    pub fn folder(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            kind: None,
            is_folder: true,
        }
    }
}
