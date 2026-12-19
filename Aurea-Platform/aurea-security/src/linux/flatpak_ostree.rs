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
    fs,
    io::{self, Read},
    os::{
        fd::{AsFd, AsRawFd, OwnedFd},
        unix::fs::MetadataExt,
    },
    path::Path,
};

use nix::{
    fcntl::{OFlag, openat, readlinkat},
    sys::stat::{Mode, SFlag, fstat, major, minor},
};

use ostree::Repo;

use super::{
    flatpak_deployment::{FlatpakSignatureMechanism, VerifiedFlatpakCommitSignature},
    flatpak_filesystem::{SystemFlatpakDeployment, pin_system_flatpak_deployment},
};

const FLATPAK_OSTREE_REPOSITORY: &str = "repo";

/// Deployment whose active checkout name and OSTree signature both identify
/// the same exact commit. Private fields prevent callers from separating the
/// pinned checkout from the verification evidence.
pub struct VerifiedSystemFlatpakDeployment {
    deployment: SystemFlatpakDeployment,
    signature: VerifiedFlatpakCommitSignature,
}

impl VerifiedSystemFlatpakDeployment {
    pub fn deployment(&self) -> &SystemFlatpakDeployment {
        &self.deployment
    }

    pub fn signature(&self) -> &VerifiedFlatpakCommitSignature {
        &self.signature
    }

    /// Verifies that the process's /app directory resolves to the exact
    /// pinned deployment files directory, using descriptors rather than
    /// comparing untrusted path strings. The process identity and mount
    /// namespace are checked both before and after opening the directory.
    ///
    /// This is a point-in-time correlation. Call immediately before each
    /// security-sensitive attribution; it is not a permanent authorization.
    pub fn matches_process_application_mount(
        &self,
        evidence: &super::LinuxProcessApplicationEvidence,
        app_mount: &super::LinuxMountInfoEntry,
    ) -> io::Result<bool> {
        if evidence.process_id == 0
            || evidence.process_start_time == 0
            || evidence.mount_namespace_inode == 0
            || app_mount.mount_point != Path::new("/app")
            || app_mount.mount_id == 0
        {
            return Ok(false);
        }

        let processes = super::LinuxProcessIdentityResolver::new();
        let verify_process = || -> io::Result<()> {
            let identity = processes
                .resolve(evidence.process_id)
                .map_err(io::Error::other)?;
            let namespace = fs::metadata(format!("/proc/{}/ns/mnt", evidence.process_id))?;
            if identity.process_start_time() != evidence.process_start_time
                || identity.uid() != evidence.user_id
                || identity.gid() != evidence.group_id
                || namespace.ino() != evidence.mount_namespace_inode
            {
                return Err(denied(
                    "Flatpak process identity or mount namespace changed",
                ));
            }
            Ok(())
        };

        verify_process()?;

        // /proc/PID/root is intentionally followed: it is the kernel-provided
        // magic link to this process's root. The child "app" is opened without
        // following a final symlink and remains pinned for the inode check.
        let process_root = fs::File::open(format!("/proc/{}/root", evidence.process_id))?;
        let process_app = openat(
            &process_root,
            "app",
            OFlag::O_PATH | OFlag::O_CLOEXEC | OFlag::O_DIRECTORY | OFlag::O_NOFOLLOW,
            Mode::empty(),
        )
        .map_err(io::Error::other)?;

        // Re-read mountinfo after opening /app. A mount namespace inode
        // does not change when mounts are added or replaced inside it.
        const MAX_PROCESS_MOUNTINFO_BYTES: u64 = 64 * 1024;
        let mut current_mountinfo = String::new();
        fs::File::open(format!("/proc/{}/mountinfo", evidence.process_id))?
            .take(MAX_PROCESS_MOUNTINFO_BYTES + 1)
            .read_to_string(&mut current_mountinfo)?;
        if current_mountinfo.is_empty()
            || current_mountinfo.len() as u64 > MAX_PROCESS_MOUNTINFO_BYTES
        {
            return Ok(false);
        }
        let current_mounts = super::parse_linux_mountinfo(&current_mountinfo)
            .ok_or_else(|| denied("Flatpak process mountinfo is malformed"))?;
        let mut current_app_mounts = current_mounts
            .iter()
            .filter(|mount| mount.mount_point == Path::new("/app"));
        let Some(current_app_mount) = current_app_mounts.next() else {
            return Ok(false);
        };
        if current_app_mounts.next().is_some() || current_app_mount != app_mount {
            return Ok(false);
        }

        let app_stat = fstat(&process_app).map_err(io::Error::other)?;
        let deployment_stat = fstat(self.deployment.files_directory()).map_err(io::Error::other)?;
        let app_is_directory = SFlag::from_bits_truncate(app_stat.st_mode).contains(SFlag::S_IFDIR);
        let same_directory = app_is_directory
            && app_stat.st_dev == deployment_stat.st_dev
            && app_stat.st_ino == deployment_stat.st_ino;
        let mount_device_matches = major(app_stat.st_dev as _) == u64::from(app_mount.major)
            && minor(app_stat.st_dev as _) == u64::from(app_mount.minor);

        // Bracket the inode comparison with a second mount-table snapshot so
        // a concurrent mount replacement during fstat cannot be accepted.
        let mut final_mountinfo = String::new();
        fs::File::open(format!("/proc/{}/mountinfo", evidence.process_id))?
            .take(MAX_PROCESS_MOUNTINFO_BYTES + 1)
            .read_to_string(&mut final_mountinfo)?;
        if final_mountinfo != current_mountinfo {
            return Ok(false);
        }

        verify_process()?;
        Ok(same_directory && mount_device_matches)
    }

    /// Checks only the kernel-reported device identity. Prefer
    /// `matches_process_application_mount`, which also pins and compares
    /// the actual process-visible /app directory inode.
    pub fn matches_application_mount_device(
        &self,
        app_mount: &super::LinuxMountInfoEntry,
    ) -> io::Result<bool> {
        if app_mount.mount_point != std::path::Path::new("/app") || app_mount.mount_id == 0 {
            return Ok(false);
        }
        let stat = fstat(self.deployment.files_directory()).map_err(io::Error::other)?;
        Ok(major(stat.st_dev as _) == u64::from(app_mount.major)
            && minor(stat.st_dev as _) == u64::from(app_mount.minor))
    }
}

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
    let filesystem_root = fs::File::open("/")?;
    let var_directory = openat(
        &filesystem_root,
        "var",
        OFlag::O_RDONLY | OFlag::O_CLOEXEC | OFlag::O_NOFOLLOW | OFlag::O_DIRECTORY,
        Mode::empty(),
    )
    .map_err(io::Error::other)?;
    verify_root_directory(&var_directory)?;
    let lib_directory = openat(
        &var_directory,
        "lib",
        OFlag::O_RDONLY | OFlag::O_CLOEXEC | OFlag::O_NOFOLLOW | OFlag::O_DIRECTORY,
        Mode::empty(),
    )
    .map_err(io::Error::other)?;
    verify_root_directory(&lib_directory)?;
    let root = openat(
        &lib_directory,
        "flatpak",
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

/// Reads and validates the exact active deployment checksum from a pinned
/// system Flatpak branch directory. The symlink target must be one 64-digit
/// hexadecimal basename; serial suffixes and nested paths are rejected.
pub fn active_system_flatpak_commit(branch_directory: &OwnedFd) -> io::Result<String> {
    verify_root_directory(branch_directory)?;
    let active_target = readlinkat(branch_directory, "active").map_err(|error| {
        if error == nix::errno::Errno::ENOENT {
            io::Error::new(
                io::ErrorKind::NotFound,
                "Flatpak branch has no active deployment",
            )
        } else {
            io::Error::other(error)
        }
    })?;
    let target = active_target
        .to_str()
        .ok_or_else(|| denied("Flatpak active target is not UTF-8"))?;
    if target.len() != 64 || !target.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(denied(
            "Flatpak active target is not an exact commit checksum",
        ));
    }
    Ok(target.to_ascii_lowercase())
}

/// Resolve the system installation's `active` symlink relative to an already
/// opened application/architecture/branch directory, then bind the opened
/// checkout to the exact OSTree commit verified against the trusted remote.
///
/// Flatpak's documented layout places `active` below the app/arch/branch
/// directory and points it at a sibling OSTree checkout. To avoid depending on
/// mutable pathname traversal, this accepts only a single relative basename
/// equal to the full 64-character commit checksum. Any serial suffix, nested
/// path, absolute target or other layout is rejected until explicitly
/// supported and verified against Fedora's Flatpak implementation.
///
/// The caller must obtain `branch_directory` by descriptor-relative traversal
/// from the root-owned system installation; this function never accepts a
/// path string or IPC-provided application identity.
pub fn resolve_active_system_flatpak_deployment(
    branch_directory: &OwnedFd,
    remote_name: &str,
    commit: &str,
    approved_fingerprint: &str,
) -> io::Result<VerifiedSystemFlatpakDeployment> {
    verify_root_directory(branch_directory)?;
    if commit.len() != 64 || !commit.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(denied("Flatpak deployment commit is invalid"));
    }
    let expected_commit = commit.to_ascii_lowercase();
    let active_target = readlinkat(branch_directory, "active").map_err(io::Error::other)?;
    let target = active_target
        .to_str()
        .ok_or_else(|| denied("Flatpak active target is not UTF-8"))?;
    if target != expected_commit {
        return Err(denied(
            "Flatpak active target does not identify the expected commit",
        ));
    }

    let deployment_directory = openat(
        branch_directory,
        target,
        OFlag::O_RDONLY
            | OFlag::O_CLOEXEC
            | OFlag::O_NOFOLLOW
            | OFlag::O_DIRECTORY
            | OFlag::O_NONBLOCK,
        Mode::empty(),
    )
    .map_err(io::Error::other)?;
    verify_root_directory(&deployment_directory)?;

    let deployment = pin_system_flatpak_deployment(deployment_directory)?;
    let signature =
        verify_system_flatpak_commit(remote_name, &expected_commit, approved_fingerprint)?;

    Ok(VerifiedSystemFlatpakDeployment {
        deployment,
        signature,
    })
}
