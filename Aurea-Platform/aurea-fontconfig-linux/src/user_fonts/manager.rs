// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Fontconfig Backend
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{
    env,
    path::{Path, PathBuf},
};

use crate::FontconfigDiscoveryError;

/// Restricts external font ingestion to explicit per-user font directories.
///
/// Canonicalization prevents symlinks from escaping an approved user root.
/// System font directories are never admitted, and no distribution package
/// manager or host repository is consulted to establish user-font provenance.
pub struct UserFontManager {
    roots: Vec<PathBuf>,
}

impl UserFontManager {
    pub fn new() -> Result<Self, FontconfigDiscoveryError> {
        let mut candidates = Vec::new();

        if let Some(data_home) = env::var_os("XDG_DATA_HOME").filter(|value| !value.is_empty()) {
            candidates.push(PathBuf::from(data_home).join("fonts"));
        } else if let Some(home) = env::var_os("HOME").filter(|value| !value.is_empty()) {
            candidates.push(PathBuf::from(home).join(".local/share/fonts"));
        }

        if let Some(home) = env::var_os("HOME").filter(|value| !value.is_empty()) {
            candidates.push(PathBuf::from(home).join(".fonts"));
        }

        Self::from_candidates(candidates)
    }

    fn from_candidates(
        candidates: impl IntoIterator<Item = PathBuf>,
    ) -> Result<Self, FontconfigDiscoveryError> {
        let mut roots = Vec::new();
        for candidate in candidates {
            match std::fs::symlink_metadata(&candidate) {
                Ok(_) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(source) => {
                    return Err(FontconfigDiscoveryError::Io {
                        path: candidate,
                        source,
                    });
                }
            }

            let canonical = std::fs::canonicalize(&candidate).map_err(|source| {
                FontconfigDiscoveryError::Io {
                    path: candidate.clone(),
                    source,
                }
            })?;
            if !canonical.is_dir() {
                continue;
            }
            if !roots.contains(&canonical) {
                roots.push(canonical);
            }
        }

        roots.sort();
        Ok(Self { roots })
    }

    /// Returns true only for files whose canonical path remains below an
    /// explicitly approved per-user font root.
    ///
    /// System directories and symlinks resolving outside those roots are
    /// rejected. This policy is distribution-independent and does not invoke
    /// RPM, dpkg or another host package manager.
    pub fn is_eligible(&self, path: &Path) -> Result<bool, FontconfigDiscoveryError> {
        let canonical = std::fs::canonicalize(path)
            .map_err(|_| FontconfigDiscoveryError::InvalidPath(path.to_path_buf()))?;
        Ok(self.roots.iter().any(|root| canonical.starts_with(root)))
    }

    pub fn roots(&self) -> &[PathBuf] {
        &self.roots
    }
}

#[cfg(test)]
#[path = "../../tests/unit/user_font_manager_tests.rs"]
mod tests;
