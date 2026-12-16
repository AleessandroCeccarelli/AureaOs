// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — read-only RPM catalog adapter
// Copyright (C) 2026 Alessandro Ceccarelli

//! Read-only installed-file ownership queries through the Rust librpm API.
//!
//! This adapter deliberately returns candidates, not authenticated packages.
//! RPM database ownership, file digests and live filesystem identity are
//! separate evidence. Signature and installer provenance verification remain
//! mandatory before a candidate can become a trusted application.

use std::{
    path::Path,
    sync::OnceLock,
};

use librpm::{Db, FileState, Index, PackageHeader, Tag};

const MAX_OWNER_CANDIDATES: usize = 2;
const MAX_RPM_PATH_BYTES: usize = 4096;
const MAX_FILE_DIGEST_BYTES: usize = 64;

static RPM_INITIALIZATION: OnceLock<Result<(), String>> = OnceLock::new();

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RpmCatalogError {
    Initialization(String),
    Database(String),
    InvalidPath,
    InvalidPackageMetadata,
    InvalidFileDigest,
}

impl std::fmt::Display for RpmCatalogError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Initialization(message) => write!(formatter, "RPM initialization failed: {message}"),
            Self::Database(message) => write!(formatter, "RPM database query failed: {message}"),
            Self::InvalidPath => formatter.write_str("RPM file lookup path is invalid"),
            Self::InvalidPackageMetadata => formatter.write_str("RPM package metadata is invalid"),
            Self::InvalidFileDigest => formatter.write_str("RPM file digest metadata is invalid"),
        }
    }
}

impl std::error::Error for RpmCatalogError {}

/// Metadata returned for one exact RPM file-owner candidate.
///
/// This is intentionally not a `VerifiedRpmPackage`: it does not prove
/// package signature, installer origin, header identity or live file identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RpmFileOwnerCandidate {
    pub name: String,
    pub epoch: Option<u64>,
    pub version: String,
    pub release: String,
    pub architecture: String,
    pub file_path: String,
    pub file_size: u64,
    pub file_mode: u16,
    /// RPM digest algorithm identifier. It is not assumed to be SHA-256.
    pub file_digest_algorithm: i32,
    /// Lowercase hexadecimal encoding of the RPM file digest.
    pub file_digest_hex: Option<String>,
    pub file_state_is_normal: bool,
}

fn initialize_rpm() -> Result<(), RpmCatalogError> {
    let result = RPM_INITIALIZATION.get_or_init(|| {
        librpm::init().map_err(|error| error.to_string())
    });
    result
        .as_ref()
        .map_err(|message| RpmCatalogError::Initialization(message.clone()))
}

fn valid_lookup_path(path: &Path) -> Result<&str, RpmCatalogError> {
    let value = path.to_str().ok_or(RpmCatalogError::InvalidPath)?;
    if !path.is_absolute()
        || value.len() > MAX_RPM_PATH_BYTES
        || value.as_bytes().contains(&0)
        || value.split('/').any(|component| component == "..")
    {
        return Err(RpmCatalogError::InvalidPath);
    }
    Ok(value)
}

fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(HEX[(byte >> 4) as usize] as char);
        output.push(HEX[(byte & 0x0f) as usize] as char);
    }
    output
}

fn validate_executable_file_metadata(
    size: u64,
    mode: u16,
    digest_algorithm: i32,
    digest: Option<&[u8]>,
    state: FileState,
) -> Result<(), RpmCatalogError> {
    // The catalog is used to attribute live executable processes. A missing,
    // replaced, non-regular or non-executable file record cannot establish
    // that attribution and must not be treated as weak-but-usable evidence.
    const S_IFMT: u16 = 0o170000;
    const S_IFREG: u16 = 0o100000;
    if size == 0
        || mode & S_IFMT != S_IFREG
        || mode & 0o111 == 0
        || state != FileState::Normal
    {
        return Err(RpmCatalogError::InvalidPackageMetadata);
    }

    let digest = digest.ok_or(RpmCatalogError::InvalidFileDigest)?;
    if digest.is_empty()
        || digest.len() > MAX_FILE_DIGEST_BYTES
        || digest_algorithm <= 0
    {
        return Err(RpmCatalogError::InvalidFileDigest);
    }

    Ok(())
}

fn candidate_from_header(
    package: &PackageHeader,
    path: &str,
) -> Result<Option<RpmFileOwnerCandidate>, RpmCatalogError> {
    let files = package.files();
    let Some(file) = files.find(path) else {
        return Ok(None);
    };
    let digest = file.digest();
    let file_size = file.size();
    let file_mode = file.mode();
    let digest_algorithm = files.digest_algo();
    let file_state = file.state();
    validate_executable_file_metadata(
        file_size,
        file_mode,
        digest_algorithm,
        digest,
        file_state,
    )?;
    // Avoid PackageHeader convenience accessors here: librpm.rs implements
    // several of them with expect(), which can panic on malformed database
    // headers. The catalog must convert malformed metadata into a fail-closed
    // error instead of terminating its caller.
    let name = package
        .get(Tag::NAME)
        .and_then(|value| value.as_str().ok())
        .filter(|value| !value.is_empty())
        .ok_or(RpmCatalogError::InvalidPackageMetadata)?
        .to_owned();
    let version = package
        .get(Tag::VERSION)
        .and_then(|value| value.as_str().ok())
        .filter(|value| !value.is_empty())
        .ok_or(RpmCatalogError::InvalidPackageMetadata)?
        .to_owned();
    let release = package
        .get(Tag::RELEASE)
        .and_then(|value| value.as_str().ok())
        .filter(|value| !value.is_empty())
        .ok_or(RpmCatalogError::InvalidPackageMetadata)?
        .to_owned();
    let epoch = if package.has_tag(Tag::EPOCH) {
        let value = package
            .get(Tag::EPOCH)
            .and_then(|value| value.as_int32().ok())
            .ok_or(RpmCatalogError::InvalidPackageMetadata)?;
        Some(u64::try_from(value).map_err(|_| RpmCatalogError::InvalidPackageMetadata)?)
    } else {
        None
    };
    let architecture = package
        .get(Tag::ARCH)
        .and_then(|value| value.as_str().ok())
        .filter(|value| !value.is_empty())
        .ok_or(RpmCatalogError::InvalidPackageMetadata)?
        .to_owned();

    Ok(Some(RpmFileOwnerCandidate {
        name,
        epoch,
        version,
        release,
        architecture,
        file_path: path.to_owned(),
        file_size,
        file_mode,
        file_digest_algorithm: digest_algorithm,
        file_digest_hex: digest.map(encode_hex),
        file_state_is_normal: true,
    }))
}

/// Query the installed RPM database for packages declaring exact ownership of
/// an absolute executable path.
///
/// At most two results are collected: zero means no owner, one means a unique
/// owner candidate, and two means ambiguous ownership. Callers must still
/// compare the actual descriptor-derived device/inode and file digest, and
/// authenticate the package against the installer provenance ledger. This
/// function never marks a package as trusted.
pub fn query_installed_file_owners(
    path: &Path,
) -> Result<Vec<RpmFileOwnerCandidate>, RpmCatalogError> {
    initialize_rpm()?;
    let path = valid_lookup_path(path)?;
    let database = Db::open().map_err(|error| RpmCatalogError::Database(error.to_string()))?;
    let mut matches = database.find(Index::Instfilenames, path);
    let mut owners = Vec::with_capacity(MAX_OWNER_CANDIDATES);

    while owners.len() < MAX_OWNER_CANDIDATES {
        let Some(package) = matches.next() else {
            break;
        };
        if let Some(candidate) = candidate_from_header(&package, path)? {
            owners.push(candidate);
        }
    }

    Ok(owners)
}

#[cfg(test)]
#[path = "../../tests/unit/linux/rpm_catalog_tests.rs"]
mod tests;
