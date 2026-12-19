// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — image-installed native application identity catalog
// Copyright (C) 2026 Alessandro Ceccarelli

//! Authenticates first-party native applications shipped in the immutable
//! AureaOS image. The image manifest binds a stable application ID to an
//! exact executable path and SHA-256 digest; runtime attribution additionally
//! compares the opened executable's device/inode with kernel process evidence.

use std::{
    fs::OpenOptions,
    io::{self, Read},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Component, Path, PathBuf},
};

use aurea_desktop_api::application::{
    ApplicationCapability, ApplicationId, InstalledApplicationIdentity,
};
use sha2::{Digest, Sha256};

use super::{
    LinuxProcessApplicationEvidence, TrustedInstalledApplicationCatalog, VerifiedSystemdUnit,
};

const MANIFEST_PATH: &str = "/usr/share/aureaos/installed-applications.json";
const MAX_MANIFEST_BYTES: u64 = 64 * 1024;
const MAX_APPLICATIONS: usize = 128;
const MAX_EXECUTABLE_BYTES: u64 = 512 * 1024 * 1024;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ManifestDocument {
    schema_version: u32,
    applications: Vec<ImageApplicationRecord>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ImageApplicationRecord {
    application_id: String,
    executable: String,
    sha256: String,
    #[serde(default)]
    capabilities: Vec<ApplicationCapability>,
}

pub struct ImageInstalledApplicationCatalog {
    records: Vec<ValidatedImageApplication>,
}

struct ValidatedImageApplication {
    application_id: ApplicationId,
    executable: PathBuf,
    sha256: [u8; 32],
    capabilities: Vec<ApplicationCapability>,
}

fn denied(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, message)
}

fn parse_sha256(value: &str) -> Option<[u8; 32]> {
    if value.len() != 64 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let mut digest = [0_u8; 32];
    let (pairs, remainder) = value.as_bytes().as_chunks::<2>();
    if !remainder.is_empty() {
        return None;
    }
    for (index, pair) in pairs.iter().enumerate() {
        let high = (pair[0] as char).to_digit(16)? as u8;
        let low = (pair[1] as char).to_digit(16)? as u8;
        digest[index] = (high << 4) | low;
    }
    Some(digest)
}

fn safe_executable_path(value: &str) -> Option<PathBuf> {
    let path = Path::new(value);
    if !path.is_absolute()
        || !path.starts_with("/usr/bin")
        || path
            .components()
            .any(|component| !matches!(component, Component::RootDir | Component::Normal(_)))
        || path.file_name().is_none()
    {
        return None;
    }
    Some(path.to_path_buf())
}

fn read_manifest() -> io::Result<Vec<ValidatedImageApplication>> {
    let mut file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_CLOEXEC | libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(MANIFEST_PATH)?;
    let before = file.metadata()?;
    if !before.is_file()
        || before.uid() != 0
        || before.mode() & 0o022 != 0
        || before.nlink() != 1
        || before.len() == 0
        || before.len() > MAX_MANIFEST_BYTES
    {
        return Err(denied(
            "AureaOS image application manifest is not a protected regular file",
        ));
    }
    let mut bytes = Vec::with_capacity(before.len() as usize);
    file.by_ref()
        .take(MAX_MANIFEST_BYTES + 1)
        .read_to_end(&mut bytes)?;
    let after = file.metadata()?;
    if bytes.is_empty()
        || bytes.len() as u64 > MAX_MANIFEST_BYTES
        || before.dev() != after.dev()
        || before.ino() != after.ino()
        || before.uid() != after.uid()
        || before.gid() != after.gid()
        || before.mode() != after.mode()
        || before.nlink() != after.nlink()
        || before.len() != after.len()
        || before.mtime() != after.mtime()
        || before.ctime() != after.ctime()
    {
        return Err(denied(
            "AureaOS image application manifest changed during read",
        ));
    }
    let document: ManifestDocument = serde_json::from_slice(&bytes)
        .map_err(|_| denied("AureaOS image application manifest is invalid"))?;
    if document.schema_version != 1
        || document.applications.is_empty()
        || document.applications.len() > MAX_APPLICATIONS
    {
        return Err(denied(
            "AureaOS image application manifest schema is unsupported",
        ));
    }

    let mut records = Vec::with_capacity(document.applications.len());
    for record in document.applications {
        let application_id = ApplicationId::new(record.application_id)
            .ok_or_else(|| denied("AureaOS image application ID is invalid"))?;
        let executable = safe_executable_path(&record.executable)
            .ok_or_else(|| denied("AureaOS image executable path is invalid"))?;
        let sha256 = parse_sha256(&record.sha256)
            .ok_or_else(|| denied("AureaOS image executable digest is invalid"))?;
        if records.iter().any(|existing: &ValidatedImageApplication| {
            existing.application_id == application_id || existing.executable == executable
        }) {
            return Err(denied(
                "AureaOS image application manifest contains duplicate records",
            ));
        }
        records.push(ValidatedImageApplication {
            application_id,
            executable,
            sha256,
            capabilities: record.capabilities,
        });
    }
    Ok(records)
}

impl ImageInstalledApplicationCatalog {
    /// Loads the protected application manifest embedded in the installed image.
    pub fn open() -> io::Result<Self> {
        Ok(Self {
            records: read_manifest()?,
        })
    }

    fn matches_executable(
        record: &ValidatedImageApplication,
        evidence: &LinuxProcessApplicationEvidence,
    ) -> io::Result<bool> {
        if evidence.executable != record.executable {
            return Ok(false);
        }
        let mut file = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_CLOEXEC | libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&record.executable)?;
        let before = file.metadata()?;
        if !before.is_file()
            || before.uid() != 0
            || before.mode() & 0o022 != 0
            || before.len() == 0
            || before.len() > MAX_EXECUTABLE_BYTES
            || before.mode() & 0o111 == 0
            || before.dev() != evidence.executable_device
            || before.ino() != evidence.executable_inode
            || before.mode() != evidence.executable_mode
            || before.len() != evidence.executable_size
        {
            return Ok(false);
        }
        let mut hasher = Sha256::new();
        let mut buffer = [0_u8; 32 * 1024];
        loop {
            let count = file.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            hasher.update(&buffer[..count]);
        }
        let after = file.metadata()?;
        if before.dev() != after.dev()
            || before.ino() != after.ino()
            || before.len() != after.len()
            || before.mtime() != after.mtime()
            || before.ctime() != after.ctime()
        {
            return Err(denied(
                "AureaOS executable changed during identity verification",
            ));
        }
        let digest: [u8; 32] = hasher.finalize().into();
        Ok(digest == record.sha256)
    }
}

impl TrustedInstalledApplicationCatalog for ImageInstalledApplicationCatalog {
    fn resolve_process(
        &self,
        evidence: &LinuxProcessApplicationEvidence,
        _session_id: &str,
        _verified_systemd_units: &[VerifiedSystemdUnit],
    ) -> io::Result<Vec<InstalledApplicationIdentity>> {
        let mut matches = Vec::new();
        for record in &self.records {
            if Self::matches_executable(record, evidence)? {
                matches.push(InstalledApplicationIdentity {
                    application_id: record.application_id.clone(),
                    declared_capabilities: record.capabilities.clone(),
                });
                if matches.len() > 1 {
                    return Ok(matches);
                }
            }
        }
        Ok(matches)
    }
}
