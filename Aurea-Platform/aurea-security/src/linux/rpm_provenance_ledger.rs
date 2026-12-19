// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — strict RPM provenance ledger reader
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded parser and descriptor-authenticated reader for the installer's RPM
//! provenance ledger.
//!
//! This module authenticates the fixed directory chain and ledger file
//! metadata before parsing. It does not write records, query RPM, or verify
//! package signatures.

use std::{
    collections::BTreeSet,
    fs::File,
    io::{self, Read},
    os::fd::{AsFd, OwnedFd},
};

use nix::{
    fcntl::{OFlag, openat},
    sys::stat::{SFlag, fstat},
};

use super::{
    application_manifest::validate_json_structure,
    rpm_provenance::{
        RpmFileIdentity, RpmInstallProvenance, RpmPackageInstance, RpmProvenancePolicy,
        VerifiedRpmPackage,
    },
};

const MAX_LEDGER_BYTES: usize = 1024 * 1024;
const MAX_LEDGER_RECORDS: usize = 4096;
const LEDGER_FILE_NAME: &str = "rpm-provenance.json";
const LEDGER_DIRECTORY_COMPONENTS: &[&str] = &["var", "lib", "aureaos", "installer"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RpmProvenanceLedger {
    pub records: Vec<RpmInstallProvenance>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RpmProvenanceLedgerError {
    Empty,
    TooLarge,
    InvalidUtf8,
    InvalidJson,
    UnsupportedVersion,
    MissingRecords,
    TooManyRecords,
    InvalidRecord,
    DuplicatePackageInstance,
}

/// Versioned ledger envelope. Unknown fields are rejected to prevent
/// accidental interpretation differences between installer and catalog.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct LedgerDocument {
    schema_version: u32,
    records: Vec<RpmInstallProvenance>,
}

fn permission_denied(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, message)
}

fn verify_ledger_directory<Fd: AsFd>(directory: Fd) -> io::Result<()> {
    let stat = fstat(directory).map_err(io::Error::other)?;
    if !SFlag::from_bits_truncate(stat.st_mode).contains(SFlag::S_IFDIR)
        || stat.st_uid != 0
        || stat.st_mode & 0o022 != 0
    {
        return Err(permission_denied(
            "RPM provenance directory must be root-owned and not group/world writable",
        ));
    }
    Ok(())
}

fn same_file_snapshot(before: &nix::libc::stat, after: &nix::libc::stat) -> bool {
    before.st_dev == after.st_dev
        && before.st_ino == after.st_ino
        && before.st_uid == after.st_uid
        && before.st_gid == after.st_gid
        && before.st_mode == after.st_mode
        && before.st_nlink == after.st_nlink
        && before.st_size == after.st_size
        && before.st_mtime == after.st_mtime
        && before.st_mtime_nsec == after.st_mtime_nsec
        && before.st_ctime == after.st_ctime
        && before.st_ctime_nsec == after.st_ctime_nsec
}

fn open_trusted_directory_child(parent: &OwnedFd, component: &str) -> io::Result<OwnedFd> {
    let child = openat(
        parent,
        component,
        OFlag::O_RDONLY
            | OFlag::O_CLOEXEC
            | OFlag::O_NOFOLLOW
            | OFlag::O_DIRECTORY
            | OFlag::O_NONBLOCK,
        nix::sys::stat::Mode::empty(),
    )
    .map_err(io::Error::other)?;
    verify_ledger_directory(&child)?;
    Ok(child)
}

/// Opens AureaOS' fixed RPM installer-state directory without following any
/// symlink in the path. Every component is opened relative to the preceding
/// pinned descriptor and checked as a root-owned, non-group/world-writable
/// directory. The installer is responsible for creating this directory tree
/// with restrictive permissions before writing the ledger.
pub fn open_system_rpm_provenance_directory() -> io::Result<OwnedFd> {
    let root = File::open("/")?;
    verify_ledger_directory(&root)?;
    let mut current: OwnedFd = root.into();
    for component in LEDGER_DIRECTORY_COMPONENTS {
        current = open_trusted_directory_child(&current, component)?;
    }
    Ok(current)
}

/// Reads the fixed RPM provenance ledger leaf relative to an already-open,
/// trusted installer-state directory. The caller must obtain that directory
/// descriptor by no-follow traversal from a trusted root; a pathname supplied
/// by an application is never accepted here.
///
/// The leaf is opened with O_NOFOLLOW and checked through fstat before and
/// after the bounded read. A symlink, non-regular file, writable file,
/// multiply-linked file, oversized file or in-place mutation fails closed.
pub fn read_rpm_provenance_ledger(
    trusted_directory: &OwnedFd,
    policy: &RpmProvenancePolicy,
) -> io::Result<RpmProvenanceLedger> {
    verify_ledger_directory(trusted_directory)?;
    let ledger_fd = openat(
        trusted_directory,
        LEDGER_FILE_NAME,
        OFlag::O_RDONLY | OFlag::O_CLOEXEC | OFlag::O_NOFOLLOW | OFlag::O_NONBLOCK,
        nix::sys::stat::Mode::empty(),
    )
    .map_err(io::Error::other)?;

    let before = fstat(&ledger_fd).map_err(io::Error::other)?;
    if !SFlag::from_bits_truncate(before.st_mode).contains(SFlag::S_IFREG)
        || before.st_uid != 0
        || before.st_mode & 0o022 != 0
        || before.st_nlink != 1
        || before.st_size <= 0
        || before.st_size as u64 > MAX_LEDGER_BYTES as u64
    {
        return Err(permission_denied(
            "RPM provenance ledger must be a bounded, root-owned regular file",
        ));
    }

    let mut file = File::from(ledger_fd);
    let mut bytes = Vec::with_capacity(before.st_size as usize);
    file.by_ref()
        .take(MAX_LEDGER_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.is_empty() || bytes.len() > MAX_LEDGER_BYTES {
        return Err(permission_denied("RPM provenance ledger size is invalid"));
    }

    let after = fstat(&file).map_err(io::Error::other)?;
    if !same_file_snapshot(&before, &after) {
        return Err(permission_denied(
            "RPM provenance ledger changed while it was being read",
        ));
    }

    parse_rpm_provenance_ledger(&bytes, policy)
        .map_err(|_| permission_denied("RPM provenance ledger content is invalid"))
}

/// Opens AureaOS' fixed installer-state directory and reads its RPM
/// provenance ledger using the descriptor-anchored, no-follow path. This is
/// the preferred entry point for catalog code: callers cannot accidentally
/// substitute an arbitrary directory pathname or forget the directory-chain
/// verification step.
pub fn load_system_rpm_provenance_ledger(
    policy: &RpmProvenancePolicy,
) -> io::Result<RpmProvenanceLedger> {
    let directory = open_system_rpm_provenance_directory()?;
    read_rpm_provenance_ledger(&directory, policy)
}

/// Parses a ledger snapshot and validates every record against the active
/// signer/origin policy. The caller must separately authenticate the file
/// descriptor, ownership, permissions and trusted parent directory.
pub fn parse_rpm_provenance_ledger(
    bytes: &[u8],
    policy: &RpmProvenancePolicy,
) -> Result<RpmProvenanceLedger, RpmProvenanceLedgerError> {
    if bytes.is_empty() {
        return Err(RpmProvenanceLedgerError::Empty);
    }
    if bytes.len() > MAX_LEDGER_BYTES {
        return Err(RpmProvenanceLedgerError::TooLarge);
    }
    std::str::from_utf8(bytes).map_err(|_| RpmProvenanceLedgerError::InvalidUtf8)?;
    validate_json_structure(bytes).map_err(|_| RpmProvenanceLedgerError::InvalidJson)?;

    let document: LedgerDocument =
        serde_json::from_slice(bytes).map_err(|_| RpmProvenanceLedgerError::InvalidJson)?;
    if document.schema_version != 1 {
        return Err(RpmProvenanceLedgerError::UnsupportedVersion);
    }
    if document.records.is_empty() {
        return Err(RpmProvenanceLedgerError::MissingRecords);
    }
    if document.records.len() > MAX_LEDGER_RECORDS {
        return Err(RpmProvenanceLedgerError::TooManyRecords);
    }

    let mut package_instances = BTreeSet::new();
    for record in &document.records {
        if !policy.accepts(record) {
            return Err(RpmProvenanceLedgerError::InvalidRecord);
        }
        let package = &record.package;
        let key = format!(
            "{}:{}:{}-{}.{}:{}",
            package.name,
            package
                .epoch
                .map_or_else(|| "(none)".to_owned(), |epoch| epoch.to_string()),
            package.version,
            package.release,
            package.architecture,
            package.header_digest_sha256.to_ascii_lowercase()
        );
        if !package_instances.insert(key) {
            return Err(RpmProvenanceLedgerError::DuplicatePackageInstance);
        }
    }

    Ok(RpmProvenanceLedger {
        records: document.records,
    })
}

/// Exact package-instance lookup used by the runtime RPM catalog.
///
/// The digest is part of the key: matching only NEVRA would allow a replaced
/// or rebuilt header with the same visible version tuple to inherit an older
/// installation attestation.
/// A candidate emitted by the native RPM database adapter for one installed
/// package file. The adapter resolves the package's declared file path through
/// the native RPM database, opens that installed object safely, and populates
/// this identity from the opened descriptor's stat data. RPM FILEDEVICES and
/// FILEINODES tags are abstract hard-link metadata, not host inode identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RpmInstalledFileOwner {
    pub package: RpmPackageInstance,
    pub file: RpmFileIdentity,
}

/// Result of binding one live executable to its unique installed RPM owner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RpmExecutableAttributionError {
    NoOwner,
    MultipleOwners,
    InvalidFileIdentity,
    MissingProvenance,
    ManifestMismatch,
}

impl RpmProvenanceLedger {
    /// Authenticates a process executable only when the native RPM adapter
    /// reports exactly one package owning the same device/inode object and
    /// that exact package instance has an approved completed-install record.
    ///
    /// The caller must obtain `owners` from a single consistent native RPM
    /// database snapshot, with each file identity measured from an opened
    /// installed path (never inferred from RPM FILEDEVICES/FILEINODES), and
    /// independently authenticate the manifest bytes
    /// using the descriptor-safe manifest reader. This function deliberately
    /// does not infer ownership from a pathname.
    pub fn verify_executable_owner(
        &self,
        owners: &[RpmInstalledFileOwner],
        executable_device: u64,
        executable_inode: u64,
        actual_manifest_sha256: &str,
        policy: &RpmProvenancePolicy,
    ) -> Result<VerifiedRpmPackage, RpmExecutableAttributionError> {
        if executable_inode == 0 {
            return Err(RpmExecutableAttributionError::InvalidFileIdentity);
        }

        let mut matches = owners.iter().filter(|owner| {
            owner.file.is_valid()
                && owner
                    .file
                    .matches_kernel_file(executable_device, executable_inode)
        });

        let owner = matches
            .next()
            .ok_or(RpmExecutableAttributionError::NoOwner)?;
        if matches.next().is_some() {
            return Err(RpmExecutableAttributionError::MultipleOwners);
        }

        let package = &owner.package;
        let provenance = self
            .find_package(
                &package.name,
                package.epoch,
                &package.version,
                &package.release,
                &package.architecture,
                &package.header_digest_sha256,
            )
            .ok_or(RpmExecutableAttributionError::MissingProvenance)?;

        VerifiedRpmPackage::from_verified_backend(
            provenance,
            owner.file.clone(),
            policy,
            actual_manifest_sha256,
        )
        .ok_or(RpmExecutableAttributionError::ManifestMismatch)
    }

    pub fn find_package(
        &self,
        name: &str,
        epoch: Option<u64>,
        version: &str,
        release: &str,
        architecture: &str,
        header_digest_sha256: &str,
    ) -> Option<&RpmInstallProvenance> {
        if header_digest_sha256.len() != 64
            || !header_digest_sha256
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit())
        {
            return None;
        }

        let mut matches = self.records.iter().filter(|record| {
            let package = &record.package;
            package.name == name
                && package.epoch == epoch
                && package.version == version
                && package.release == release
                && package.architecture == architecture
                && package
                    .header_digest_sha256
                    .eq_ignore_ascii_case(header_digest_sha256)
        });

        let matched = matches.next()?;
        // A ledger that somehow contains duplicate exact identities is
        // ambiguous and must not authenticate either record.
        if matches.next().is_some() {
            return None;
        }
        Some(matched)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/linux/rpm_provenance_ledger_tests.rs"]
mod tests;
