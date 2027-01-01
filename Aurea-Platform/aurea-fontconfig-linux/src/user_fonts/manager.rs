// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Fontconfig Backend
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{
    env,
    path::{Path, PathBuf},
    process::Command,
};

use crate::FontconfigDiscoveryError;

/// Restricts external font ingestion to explicit per-user font directories.
///
/// A candidate is admitted only when it is below an approved user font root
/// and RPM positively reports that no installed package owns the file.
/// Missing RPM tooling, RPM database failures and ambiguous responses fail
/// closed: they never turn a system font into a user font.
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

        let mut roots = Vec::new();
        for candidate in candidates {
            if !candidate.exists() {
                continue;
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

    /// Returns true only for an unambiguously user-installed, non-RPM file.
    /// RPM-owned files and paths outside approved user roots are rejected.
    pub fn is_eligible(&self, path: &Path) -> Result<bool, FontconfigDiscoveryError> {
        let canonical = std::fs::canonicalize(path)
            .map_err(|_| FontconfigDiscoveryError::InvalidPath(path.to_path_buf()))?;
        if !self.roots.iter().any(|root| canonical.starts_with(root)) {
            return Ok(false);
        }

        let output = Command::new("rpm")
            .env("LC_ALL", "C")
            .arg("-qf")
            .arg("--qf")
            .arg("%{NAME}\\n")
            .arg("--")
            .arg(&canonical)
            .output()
            .map_err(|source| FontconfigDiscoveryError::Io {
                path: canonical.clone(),
                source,
            })?;

        if output.status.success() {
            // Any package owner excludes the file, including an RPM that
            // happens to install payloads below a user's home directory.
            return Ok(false);
        }

        let stderr = String::from_utf8_lossy(&output.stderr);
        if stderr.contains("is not owned by any package") {
            return Ok(true);
        }

        Err(FontconfigDiscoveryError::OwnershipUnknown(canonical))
    }

    pub fn roots(&self) -> &[PathBuf] {
        &self.roots
    }
}
