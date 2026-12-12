// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Flatpak deployment metadata validation
// Copyright (C) 2026 Alessandro Ceccarelli

//! Strict parsing and correlation primitives for trusted Flatpak deployments.
//!
//! This module does not treat a directory name, desktop entry, cgroup name or
//! metadata file by itself as package provenance. A privileged installation
//! catalog must open the deployment metadata safely, verify installation
//! ownership/origin and provide the resulting record to this resolver.

use std::path::{Component, Path, PathBuf};

use aurea_desktop_api::application::{ApplicationId, InstalledApplicationIdentity};

use super::{LinuxMountInfoEntry, LinuxProcessApplicationEvidence, VerifiedSystemdUnit};

const MAX_METADATA_BYTES: usize = 64 * 1024;
const MAX_METADATA_LINES: usize = 1024;
const MAX_KEY_BYTES: usize = 128;
const MAX_VALUE_BYTES: usize = 4096;

/// Parsed application identity fields from a deployed Flatpak metadata file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlatpakApplicationMetadata {
    pub application_id: ApplicationId,
    pub runtime: String,
    /// Optional SDK ref; Flatpak metadata permits it to be omitted.
    pub sdk: Option<String>,
    /// Optional launch command; it is not required for identity attribution.
    pub command: Option<String>,
}

/// Parses the INI-style metadata format documented by Flatpak.
///
/// The file must be the metadata from the top-level deployment directory.
/// Duplicate groups/keys, malformed lines, oversized input and missing
/// security-relevant application keys are rejected. Unrelated groups are
/// retained only as syntax and are never interpreted as authorization.
pub fn parse_flatpak_application_metadata(contents: &str) -> Option<FlatpakApplicationMetadata> {
    if contents.is_empty()
        || contents.len() > MAX_METADATA_BYTES
        || contents.contains('\0')
        || contents
            .chars()
            .any(|character| character.is_control() && !matches!(character, '\n' | '\r' | '\t'))
    {
        return None;
    }

    let lines: Vec<&str> = contents.lines().collect();
    if lines.len() > MAX_METADATA_LINES {
        return None;
    }

    let mut current_group = String::new();
    let mut seen_groups = Vec::<String>::new();
    let mut seen_keys = Vec::<(String, String)>::new();
    let mut app_values = std::collections::BTreeMap::<String, String>::new();

    for raw_line in lines {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            let group = &line[1..line.len() - 1];
            if group.is_empty()
                || group.len() > MAX_KEY_BYTES
                || group.bytes().any(|byte| {
                    !(byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.' | b' '))
                })
                || seen_groups.iter().any(|seen| seen == group)
            {
                return None;
            }
            current_group = group.to_owned();
            seen_groups.push(current_group.clone());
            continue;
        }

        let (key, value) = line.split_once('=')?;
        let key = key.trim();
        let value = value.trim();
        if current_group.is_empty()
            || key.is_empty()
            || key.len() > MAX_KEY_BYTES
            || value.len() > MAX_VALUE_BYTES
            || key
                .bytes()
                .any(|byte| !(byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')))
            || seen_keys
                .iter()
                .any(|(group, seen)| group == &current_group && seen == key)
        {
            return None;
        }
        seen_keys.push((current_group.clone(), key.to_owned()));
        if current_group == "Application" {
            app_values.insert(key.to_owned(), value.to_owned());
        }
    }

    let application_id = ApplicationId::new(app_values.remove("name")?)?;
    let runtime = app_values.remove("runtime")?;
    let sdk = app_values.remove("sdk");
    let command = app_values.remove("command");

    if !valid_ref_triplet(&runtime)
        || sdk.as_deref().is_some_and(|value| !valid_ref_triplet(value))
        || command.as_deref().is_some_and(|value| !valid_command(value))
    {
        return None;
    }

    Some(FlatpakApplicationMetadata {
        application_id,
        runtime,
        sdk,
        command,
    })
}

fn valid_ref_triplet(value: &str) -> bool {
    let mut parts = value.split('/');
    let name = parts.next().unwrap_or_default();
    let arch = parts.next().unwrap_or_default();
    let branch = parts.next().unwrap_or_default();
    parts.next().is_none()
        && valid_flatpak_component(name, 255)
        && valid_flatpak_component(arch, 64)
        && valid_flatpak_component(branch, 255)
}

fn valid_flatpak_component(value: &str, max_len: usize) -> bool {
    !value.is_empty()
        && value.len() <= max_len
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
        && value != "."
        && value != ".."
}

fn valid_command(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 255
        && value != "."
        && value != ".."
        && !value.contains('/')
        && !value.contains('\\')
        && !value.chars().any(char::is_whitespace)
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'+' | b'-'))
}

/// Installation scope recorded by the trusted Flatpak filesystem adapter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlatpakInstallationScope {
    System,
    User { user_id: u32 },
}

/// A deployment record emitted only by a trusted, read-only installation
/// adapter after validating its directory chain and metadata file provenance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrustedFlatpakDeployment {
    pub scope: FlatpakInstallationScope,
    pub application_id: ApplicationId,
    pub architecture: String,
    pub branch: String,
    pub commit: String,
    pub deployment_root: PathBuf,
    pub files_root: PathBuf,
    pub metadata: FlatpakApplicationMetadata,
}

/// A deployment match; it is attribution evidence, not a permission grant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedFlatpakDeployment {
    pub application_id: ApplicationId,
    pub architecture: String,
    pub branch: String,
    pub commit: String,
    pub files_root: PathBuf,
    pub systemd_unit: String,
}

/// Validates a trusted deployment record against the live process snapshot.
///
/// The catalog must already have opened and checked the deployment metadata
/// without following symlinks, verified ownership/modes and established the
/// installation origin. This function performs the cross-checks that can be
/// made from process, mount and systemd evidence; it does not replace those
/// filesystem provenance checks.
pub fn verify_flatpak_deployment(
    deployment: &TrustedFlatpakDeployment,
    evidence: &LinuxProcessApplicationEvidence,
    session_user_id: u32,
    units: &[VerifiedSystemdUnit],
    mounts: &[LinuxMountInfoEntry],
) -> Option<VerifiedFlatpakDeployment> {
    if evidence.process_id == 0
        || evidence.process_start_time == 0
        || evidence.mount_namespace_inode == 0
        || deployment.application_id != deployment.metadata.application_id
        || deployment.application_id.as_str().is_empty()
        || deployment.architecture.is_empty()
        || deployment.branch.is_empty()
        || !valid_flatpak_component(&deployment.architecture, 64)
        || !valid_flatpak_component(&deployment.branch, 255)
        || deployment.commit.len() != 64
        || !deployment
            .commit
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit())
        || !deployment.deployment_root.is_absolute()
        || !deployment.files_root.is_absolute()
        || !deployment
            .files_root
            .starts_with(&deployment.deployment_root)
        || !safe_absolute_path(&deployment.deployment_root)
        || !safe_absolute_path(&deployment.files_root)
        || !evidence.executable.is_absolute()
        || !evidence.executable.starts_with(&deployment.files_root)
    {
        return None;
    }

    if let FlatpakInstallationScope::User { user_id } = deployment.scope {
        if user_id != evidence.user_id || user_id != session_user_id {
            return None;
        }
    }

    let expected_files_root = deployment.deployment_root.join("files");
    if deployment.files_root != expected_files_root {
        return None;
    }

    let unit = units.iter().find(|unit| {
        evidence
            .systemd_unit_candidates
            .iter()
            .any(|candidate| candidate == &unit.name)
            && !unit.control_group.is_empty()
            && evidence.cgroup_membership.lines().any(|line| {
                line.splitn(3, ':').nth(2).is_some_and(|path| {
                    path == unit.control_group
                        || path
                            .strip_prefix(&unit.control_group)
                            .is_some_and(|suffix| suffix.starts_with('/'))
                })
            })
    })?;

    // mountinfo's "root" is relative to the mounted filesystem, not an
    // absolute host pathname. Never compare it directly with files_root.
    // The trusted installation source must corroborate the /app mount
    // against the deployment using its verified OSTree/filesystem evidence.
    let app_mount = mounts
        .iter()
        .find(|mount| mount.mount_point == Path::new("/app"))?;


    Some(VerifiedFlatpakDeployment {
        application_id: deployment.application_id.clone(),
        architecture: deployment.architecture.clone(),
        branch: deployment.branch.clone(),
        commit: deployment.commit.clone(),
        files_root: deployment.files_root.clone(),
        systemd_unit: unit.name.clone(),
    })
}

/// Resolves exactly one Flatpak application from records supplied by a
/// privileged installation catalog. The caller must obtain these records
/// through descriptor-relative, no-symlink filesystem validation.
pub fn resolve_flatpak_application(
    deployments: &[TrustedFlatpakDeployment],
    evidence: &LinuxProcessApplicationEvidence,
    session_user_id: u32,
    units: &[VerifiedSystemdUnit],
) -> Option<VerifiedFlatpakDeployment> {
    let mounts = super::parse_linux_mountinfo(&evidence.mountinfo)?;
    let mut matches = deployments.iter().filter_map(|deployment| {
        verify_flatpak_deployment(deployment, evidence, session_user_id, units, &mounts)
    });
    let matched = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    Some(matched)
}

/// Trusted source of installed Flatpak deployment records.
///
/// A Fedora adapter must implement this using bounded descriptor-relative
/// reads, rejecting symlinks, writable/untrusted parent directories,
/// concurrent deployment changes and unapproved origins. This trait is
/// intentionally not implemented by a pathname-only filesystem scanner.
pub trait TrustedFlatpakDeploymentSource: Send + Sync {
    fn deployments_for_session(
        &self,
        user_id: u32,
        session_id: &str,
    ) -> std::io::Result<Vec<TrustedFlatpakDeployment>>;

    /// Verifies that this process's /app mount is backed by the exact
    /// deployment record. Implementations must use trusted mount/deployment
    /// provenance (for example descriptor-backed OSTree deployment identity),
    /// not compare mountinfo's filesystem-relative root to a host pathname.
    /// Returning false denies attribution.
    fn verifies_application_mount(
        &self,
        deployment: &TrustedFlatpakDeployment,
        evidence: &LinuxProcessApplicationEvidence,
        app_mount: &LinuxMountInfoEntry,
    ) -> bool;
}

/// Coordinates trusted deployment enumeration with live process evidence.
pub struct FlatpakDeploymentResolver {
    source: Box<dyn TrustedFlatpakDeploymentSource>,
}

impl FlatpakDeploymentResolver {
    pub fn new(source: Box<dyn TrustedFlatpakDeploymentSource>) -> Self {
        Self { source }
    }

    pub fn resolve(
        &self,
        evidence: &LinuxProcessApplicationEvidence,
        session_user_id: u32,
        session_id: &str,
        units: &[VerifiedSystemdUnit],
    ) -> std::io::Result<Option<VerifiedFlatpakDeployment>> {
        if session_id.is_empty()
            || session_id.len() > 128
            || session_id.chars().any(char::is_control)
        {
            return Ok(None);
        }
        let deployments = self
            .source
            .deployments_for_session(session_user_id, session_id)?;
        let mounts = super::parse_linux_mountinfo(&evidence.mountinfo)
            .ok_or_else(|| std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "invalid process mountinfo snapshot",
            ))?;
        let app_mount = mounts
            .iter()
            .find(|mount| mount.mount_point == Path::new("/app"))
            .ok_or_else(|| std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "Flatpak /app mount is unavailable",
            ))?;

        let mut matches = deployments.iter().filter_map(|deployment| {
            let verified = verify_flatpak_deployment(
                deployment,
                evidence,
                session_user_id,
                units,
                &mounts,
            )?;
            self.source
                .verifies_application_mount(deployment, evidence, app_mount)
                .then_some(verified)
        });
        let matched = matches.next();
        if matches.next().is_some() {
            return Ok(None);
        }
        Ok(matched)
    }
}

/// Flatpak implementation of the installed-application catalog contract.
///
/// It authenticates only the application identity. Since Flatpak metadata
/// does not declare AureaOS capabilities, this adapter returns no declared
/// capabilities; a separate trusted AureaOS installer manifest is required
/// before any privileged capability can be considered.
pub struct FlatpakInstalledApplicationCatalog {
    resolver: FlatpakDeploymentResolver,
}

impl FlatpakInstalledApplicationCatalog {
    pub fn new(source: Box<dyn TrustedFlatpakDeploymentSource>) -> Self {
        Self {
            resolver: FlatpakDeploymentResolver::new(source),
        }
    }
}

impl super::TrustedInstalledApplicationCatalog for FlatpakInstalledApplicationCatalog {
    fn resolve_process(
        &self,
        evidence: &LinuxProcessApplicationEvidence,
        session_id: &str,
        verified_systemd_units: &[VerifiedSystemdUnit],
    ) -> std::io::Result<Vec<InstalledApplicationIdentity>> {
        let deployment = self.resolver.resolve(
            evidence,
            evidence.user_id,
            session_id,
            verified_systemd_units,
        )?;
        Ok(deployment
            .map(|deployment| InstalledApplicationIdentity {
                application_id: deployment.application_id,
                declared_capabilities: Vec::new(),
            })
            .into_iter()
            .collect())
    }
}
