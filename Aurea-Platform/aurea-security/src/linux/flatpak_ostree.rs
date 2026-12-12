// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Flatpak OSTree commit verification
// Copyright (C) 2026 Alessandro Ceccarelli

//! Descriptor-anchored verification of system Flatpak OSTree commits.
//!
//! This adapter verifies GPG signatures against the keyring configured for a
//! trusted OSTree remote. It deliberately does not infer a signer from remote
//! metadata or from a key filename. Ed25519/sign-api verification is not
//! implemented here and therefore fails closed.

use std::{
    io,
    os::fd::{AsFd, AsRawFd},
};

use nix::{
    fcntl::{OFlag, openat},
    sys::stat::{Mode, SFlag, fstat},
};

use ostree::Repo;

use super::flatpak_deployment::{FlatpakSignatureMechanism, VerifiedFlatpakCommitSignature};

const FLATPAK_SYSTEM_ROOT: &str = "/var/lib/flatpak";
const FLATPAK_OSTREE_REPOSITORY: &str = "repo";

fn denied(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, message)
}

fn verify_root_directory<Fd: AsFd>(fd: Fd) -> io::Result<()> {
    let stat = fstat(fd).map_err(io::Error::other)?;
    if !SFlag::from_bits_truncate(stat.st_mode).contains(SFlag::S_IFDIR)
        || stat.st_uid != 0
        || stat.st_mode & 0o022 != 0
    {
        return Err(denied("Flatpak OSTree directory is not root-trusted"));
    }
    Ok(())
}

fn open_system_repository() -> io::Result<Repo> {
    let root = openat(
        nix::libc::AT_FDCWD,
        FLATPAK_SYSTEM_ROOT,
        OFlag::O_RDONLY | OFlag::O_CLOEXEC | OFlag::O_NOFOLLOW | OFlag::O_DIRECTORY,
        Mode::empty(),
    )
    .map_err(io::Error::other)?;
    verify_root_directory(&root)?;

    let repository = openat(
        &root,
        FLATPAK_OSTREE_REPOSITORY,
        OFlag::O_RDONLY | OFlag::O_CLOEXEC | OFlag::O_NOFOLLOW | OFlag::O_DIRECTORY,
        Mode::empty(),
    )
    .map_err(io::Error::other)?;
    verify_root_directory(&repository)?;

    // libostree opens "." relative to the already pinned repository descriptor.
    // No attacker-controlled path or mutable Flatpak "active" link is involved.
    let repo = Repo::open_at(
        repository.as_raw_fd(),
        ".",
        None::<&ostree::gio::Cancellable>,
    )
    .map_err(io::Error::other)?;
    Ok(repo)
}

/// Verify one exact system Flatpak commit against one configured remote and
/// one explicitly approved full GPG fingerprint.
///
/// The remote name and fingerprint must come from root-owned AureaOS policy,
/// never from the IPC peer, Flatpak origin text, or the deployment pathname.
/// A valid signature from a different signer is insufficient. Expired,
/// revoked, missing-key and invalid signatures are rejected.
pub fn verify_system_flatpak_commit(
    remote_name: &str,
    commit: &str,
    approved_fingerprint: &str,
) -> io::Result<VerifiedFlatpakCommitSignature> {
    if remote_name.is_empty()
        || remote_name.len() > 128
        || !remote_name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
        || commit.len() != 64
        || !commit.bytes().all(|byte| byte.is_ascii_hexdigit())
        || !matches!(approved_fingerprint.len(), 40 | 64)
        || !approved_fingerprint
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit())
    {
        return Err(denied("Flatpak OSTree verification input is invalid"));
    }

    let repo = open_system_repository()?;
    let result = repo
        .verify_commit_for_remote(
            &commit.to_ascii_lowercase(),
            remote_name,
            None::<&ostree::gio::Cancellable>,
        )
        .map_err(io::Error::other)?;

    let signature_index = result
        .lookup(&approved_fingerprint.to_ascii_uppercase())
        .ok_or_else(|| denied("Approved Flatpak signing key did not sign the commit"))?;
    let attributes = result.all(signature_index);

    // OSTree's stable GPG signature attribute order:
    // valid, signature-expired, key-expired, key-revoked, key-missing,
    // fingerprint. Missing or mistyped attributes fail closed.
    let valid = attributes
        .try_child_get::<bool>(0)
        .ok()
        .flatten()
        .unwrap_or(false);
    let signature_expired = attributes
        .try_child_get::<bool>(1)
        .ok()
        .flatten()
        .unwrap_or(true);
    let key_expired = attributes
        .try_child_get::<bool>(2)
        .ok()
        .flatten()
        .unwrap_or(true);
    let key_revoked = attributes
        .try_child_get::<bool>(3)
        .ok()
        .flatten()
        .unwrap_or(true);
    let key_missing = attributes
        .try_child_get::<bool>(4)
        .ok()
        .flatten()
        .unwrap_or(true);
    let fingerprint = attributes
        .try_child_get::<String>(5)
        .ok()
        .flatten()
        .unwrap_or_default();

    if !valid
        || signature_expired
        || key_expired
        || key_revoked
        || key_missing
        || !fingerprint.eq_ignore_ascii_case(approved_fingerprint)
        || result.count_valid() == 0
    {
        return Err(denied("Flatpak OSTree signature is not valid under policy"));
    }

    VerifiedFlatpakCommitSignature::from_verified_backend(
        commit.to_ascii_lowercase(),
        remote_name.to_owned(),
        fingerprint,
        FlatpakSignatureMechanism::Gpg,
    )
    .ok_or_else(|| denied("Flatpak OSTree signature evidence is malformed"))
}
