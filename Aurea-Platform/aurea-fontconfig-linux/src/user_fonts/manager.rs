// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Fontconfig Backend
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{
    env,
    path::{Path, PathBuf},
    sync::RwLock,
};

use crate::FontconfigDiscoveryError;

/// Restricts external font ingestion to explicit per-user font directories.
///
/// Roots are rediscovered on each inventory pass. This allows a font directory
/// created after the Shell session starts to become eligible without restarting
/// the session. Canonicalization prevents symlinks from escaping an approved
/// user root; system font directories are never admitted.
pub struct UserFontManager {
    roots: RwLock<Vec<PathBuf>>,
}

impl UserFontManager {
    pub fn new() -> Result<Self, FontconfigDiscoveryError> {
        let manager = Self {
            roots: RwLock::new(Vec::new()),
        };
        manager.refresh_roots()?;
        Ok(manager)
    }

    /// Rebuilds the approved roots from the current user environment.
    ///
    /// Missing directories are normal: users may create them later. Other
    /// filesystem errors are surfaced and the previously valid snapshot stays
    /// intact.
    pub fn refresh_roots(&self) -> Result<(), FontconfigDiscoveryError> {
        let mut candidates = Vec::new();

        if let Some(data_home) = env::var_os("XDG_DATA_HOME").filter(|value| !value.is_empty()) {
            candidates.push(PathBuf::from(data_home).join("fonts"));
        } else if let Some(home) = env::var_os("HOME").filter(|value| !value.is_empty()) {
            candidates.push(PathBuf::from(home).join(".local/share/fonts"));
        }

        if let Some(home) = env::var_os("HOME").filter(|value| !value.is_empty()) {
            candidates.push(PathBuf::from(home).join(".fonts"));
        }

        self.replace_roots(candidates)
    }

    fn replace_roots(
        &self,
        candidates: impl IntoIterator<Item = PathBuf>,
    ) -> Result<(), FontconfigDiscoveryError> {
        let roots = Self::canonical_roots(candidates)?;
        let mut current = self.roots.write().map_err(|_| {
            FontconfigDiscoveryError::InvalidMetadata("user font root lock poisoned")
        })?;
        *current = roots;
        Ok(())
    }

    #[cfg(test)]
    fn from_candidates(
        candidates: impl IntoIterator<Item = PathBuf>,
    ) -> Result<Self, FontconfigDiscoveryError> {
        Ok(Self {
            roots: RwLock::new(Self::canonical_roots(candidates)?),
        })
    }

    fn canonical_roots(
        candidates: impl IntoIterator<Item = PathBuf>,
    ) -> Result<Vec<PathBuf>, FontconfigDiscoveryError> {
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
            if canonical.is_dir() && !roots.contains(&canonical) {
                roots.push(canonical);
            }
        }

        roots.sort();
        Ok(roots)
    }

    /// Returns true only for files whose canonical path remains below an
    /// explicitly approved per-user font root.
    pub fn is_eligible(&self, path: &Path) -> Result<bool, FontconfigDiscoveryError> {
        let canonical = std::fs::canonicalize(path)
            .map_err(|_| FontconfigDiscoveryError::InvalidPath(path.to_path_buf()))?;
        let roots = self.roots()?;
        Ok(roots.iter().any(|root| canonical.starts_with(root)))
    }

    /// Returns an owned, consistent root snapshot for bounded discovery.
    pub fn roots(&self) -> Result<Vec<PathBuf>, FontconfigDiscoveryError> {
        self.roots
            .read()
            .map(|roots| roots.clone())
            .map_err(|_| FontconfigDiscoveryError::InvalidMetadata("user font root lock poisoned"))
    }
}

#[cfg(test)]
#[path = "../../tests/unit/user_font_manager_tests.rs"]
mod tests;
