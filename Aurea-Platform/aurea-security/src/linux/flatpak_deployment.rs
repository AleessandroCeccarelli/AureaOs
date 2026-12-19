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
        || sdk
            .as_deref()
            .is_some_and(|value| !valid_ref_triplet(value))
        || command
            .as_deref()
            .is_some_and(|value| !valid_command(value))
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

/// Signature mechanism accepted from the OSTree verification backend.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlatpakSignatureMechanism {
    Gpg,
    Ed25519,
}

/// Evidence returned only after libostree has cryptographically verified the
/// exact deployed commit against the configured keyring for its remote.
/// Fields are private so callers cannot manufacture verified evidence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedFlatpakCommitSignature {
    commit: String,
    remote_name: String,
    signer_fingerprint: String,
    mechanism: FlatpakSignatureMechanism,
}

impl VerifiedFlatpakCommitSignature {
    /// Exact OSTree commit authenticated by the backend.
    pub fn commit(&self) -> &str {
        &self.commit
    }

    /// Configured OSTree remote used for signature verification.
    pub fn remote_name(&self) -> &str {
        &self.remote_name
    }

    /// Full signing-key fingerprint returned by libostree.
    pub fn signer_fingerprint(&self) -> &str {
        &self.signer_fingerprint
    }

    /// Cryptographic mechanism used by the verifier.
    pub fn mechanism(&self) -> FlatpakSignatureMechanism {
        self.mechanism
    }

    /// Internal constructor for the libostree adapter, after successful
    /// ostree_repo_verify_commit[_for_remote] or signature-engine verification.
    pub(super) fn from_verified_backend(
        commit: String,
        remote_name: String,
        signer_fingerprint: String,
        mechanism: FlatpakSignatureMechanism,
    ) -> Option<Self> {
        if commit.len() != 64
            || !commit.bytes().all(|byte| byte.is_ascii_hexdigit())
            || remote_name.is_empty()
            || remote_name.len() > 128
            || !remote_name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
            || !matches!(signer_fingerprint.len(), 40 | 64)
            || !signer_fingerprint
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit())
        {
            return None;
        }
        Some(Self {
            commit: commit.to_ascii_lowercase(),
            remote_name,
            signer_fingerprint: signer_fingerprint.to_ascii_uppercase(),
            mechanism,
        })
    }
}

/// Explicit allow-list for Flatpak remotes and signing-key fingerprints.
/// An empty list denies every deployment. There is deliberately no wildcard.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FlatpakOriginPolicy {
    approved_remotes: std::collections::BTreeSet<String>,
    approved_signer_fingerprints: std::collections::BTreeSet<String>,
}

impl FlatpakOriginPolicy {
    pub fn new(
        approved_remotes: impl IntoIterator<Item = String>,
        approved_signer_fingerprints: impl IntoIterator<Item = String>,
    ) -> Option<Self> {
        let remotes: std::collections::BTreeSet<String> = approved_remotes.into_iter().collect();
        let fingerprints: std::collections::BTreeSet<String> = approved_signer_fingerprints
            .into_iter()
            .map(|fingerprint| fingerprint.to_ascii_uppercase())
            .collect();
        if remotes.is_empty()
            || fingerprints.is_empty()
            || remotes.iter().any(|remote| {
                remote.is_empty()
                    || remote.len() > 128
                    || !remote.bytes().all(|byte| {
                        byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-')
                    })
            })
            || fingerprints.iter().any(|fingerprint| {
                !matches!(fingerprint.len(), 40 | 64)
                    || !fingerprint.bytes().all(|byte| byte.is_ascii_hexdigit())
            })
        {
            return None;
        }
        Some(Self {
            approved_remotes: remotes,
            approved_signer_fingerprints: fingerprints,
        })
    }

    /// Returns the single configured remote. The strict policy-file parser
    /// currently accepts exactly one remote/signer pair.
    pub fn approved_remote(&self) -> Option<&str> {
        (self.approved_remotes.len() == 1)
            .then(|| self.approved_remotes.first().map(String::as_str))
            .flatten()
    }

    /// Returns the single configured full signing-key fingerprint.
    pub fn approved_signer_fingerprint(&self) -> Option<&str> {
        (self.approved_signer_fingerprints.len() == 1)
            .then(|| {
                self.approved_signer_fingerprints
                    .first()
                    .map(String::as_str)
            })
            .flatten()
    }

    fn accepts(&self, signature: &VerifiedFlatpakCommitSignature, expected_commit: &str) -> bool {
        signature.commit == expected_commit.to_ascii_lowercase()
            && self.approved_remotes.contains(&signature.remote_name)
            && self
                .approved_signer_fingerprints
                .contains(&signature.signer_fingerprint)
    }
}

/// Parses the contents of a root-managed Flatpak origin policy.
///
/// Format: exactly one `remote=<name>` and one `signer=<full fingerprint>`.
/// The current policy model cannot safely express remote-to-signer pairs when
/// multiple values are present, so this parser rejects that ambiguity. The
/// parser is deliberately independent from
/// file loading: callers must obtain these bytes from a root-owned,
/// non-writable, descriptor-anchored policy file before constructing trust.
///
/// Blank lines and comments beginning with `#` are accepted. Duplicate
/// remotes, duplicate signers and unknown records are rejected.
pub fn parse_flatpak_origin_policy(contents: &str) -> Option<FlatpakOriginPolicy> {
    const MAX_POLICY_BYTES: usize = 32 * 1024;
    const MAX_POLICY_LINES: usize = 512;

    if contents.is_empty()
        || contents.len() > MAX_POLICY_BYTES
        || contents.contains('\0')
        || contents
            .chars()
            .any(|character| character.is_control() && !matches!(character, '\n' | '\r' | '\t'))
    {
        return None;
    }

    let lines: Vec<&str> = contents.lines().collect();
    if lines.len() > MAX_POLICY_LINES {
        return None;
    }

    let mut remotes = std::collections::BTreeSet::new();
    let mut signers = std::collections::BTreeSet::new();
    for raw_line in lines {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = line.split_once('=')?;
        let key = key.trim();
        let value = value.trim();
        if value.is_empty()
            || value.len() > 128
            || value.bytes().any(|byte| byte.is_ascii_whitespace())
        {
            return None;
        }
        match key {
            "remote" => {
                if !remotes.insert(value.to_owned()) {
                    return None;
                }
            }
            "signer" => {
                if !signers.insert(value.to_ascii_uppercase()) {
                    return None;
                }
            }
            _ => return None,
        }
    }

    if remotes.len() != 1 || signers.len() != 1 {
        return None;
    }
    FlatpakOriginPolicy::new(remotes, signers)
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
    pub signature_mechanism: Option<FlatpakSignatureMechanism>,
}

fn safe_absolute_path(path: &Path) -> bool {
    path.is_absolute()
        && path
            .components()
            .all(|component| matches!(component, Component::RootDir | Component::Normal(_)))
}

/// Validates a trusted deployment record against the live process snapshot.
///
/// The catalog must already have opened and checked the deployment metadata
/// without following symlinks, verified ownership/modes and established the
/// installation origin. This function performs the cross-checks that can be
/// made from process, mount and systemd evidence; it does not replace those
/// filesystem provenance checks.
pub(crate) fn verify_flatpak_deployment(
    deployment: &TrustedFlatpakDeployment,
    evidence: &LinuxProcessApplicationEvidence,
    session_user_id: u32,
    units: &[VerifiedSystemdUnit],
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
        || !evidence.executable.starts_with("/app")
        || !safe_absolute_path(&evidence.executable)
    {
        return None;
    }

    if let FlatpakInstallationScope::User { user_id } = deployment.scope
        && (user_id != evidence.user_id || user_id != session_user_id)
    {
        return None;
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

    Some(VerifiedFlatpakDeployment {
        application_id: deployment.application_id.clone(),
        architecture: deployment.architecture.clone(),
        branch: deployment.branch.clone(),
        commit: deployment.commit.clone(),
        files_root: deployment.files_root.clone(),
        systemd_unit: unit.name.clone(),
        // Filled only after the resolver verifies the commit signature.
        signature_mechanism: None,
    })
}

/// Trusted source of installed Flatpak deployment records.
///
/// The Linux system-installation implementation lives in
/// `flatpak_source.rs`. It uses bounded descriptor-relative enumeration,
/// rejects symlinks and writable/untrusted parent directories, revalidates
/// active deployment changes and requires an approved OSTree signature.
/// A pathname-only filesystem scanner is never a valid implementation.
pub trait TrustedFlatpakDeploymentSource: Send + Sync {
    fn deployments_for_session(
        &self,
        user_id: u32,
        session_id: &str,
    ) -> std::io::Result<Vec<TrustedFlatpakDeployment>>;

    /// Verifies that this process's unique /app mount is backed by the exact
    /// deployment record. Implementations should first compare the mount's
    /// major/minor device identity with the pinned deployment files descriptor
    /// using `VerifiedSystemFlatpakDeployment::matches_application_mount_device`.
    /// They must additionally establish the mount-root/deployment relationship
    /// using trusted mount-namespace evidence; device equality alone is not
    /// sufficient. Never compare mountinfo's filesystem-relative root directly
    /// with a host pathname. Returning false denies attribution.
    fn verifies_application_mount(
        &self,
        deployment: &TrustedFlatpakDeployment,
        evidence: &LinuxProcessApplicationEvidence,
        app_mount: &LinuxMountInfoEntry,
    ) -> bool;

    /// Must invoke libostree's cryptographic verifier for the exact commit
    /// and configured remote keyring. Reading an origin string or checking
    /// that a key file exists is not signature verification.
    fn verify_commit_signature(
        &self,
        deployment: &TrustedFlatpakDeployment,
    ) -> std::io::Result<Option<VerifiedFlatpakCommitSignature>>;
}

/// Coordinates trusted deployment enumeration with live process evidence.
pub struct FlatpakDeploymentResolver {
    source: Box<dyn TrustedFlatpakDeploymentSource>,
    origin_policy: FlatpakOriginPolicy,
}

impl FlatpakDeploymentResolver {
    pub fn new(
        source: Box<dyn TrustedFlatpakDeploymentSource>,
        origin_policy: FlatpakOriginPolicy,
    ) -> Self {
        Self {
            source,
            origin_policy,
        }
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
        let mounts = super::parse_linux_mountinfo(&evidence.mountinfo).ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "invalid process mountinfo snapshot",
            )
        })?;
        let mut app_mounts = mounts
            .iter()
            .filter(|mount| mount.mount_point == Path::new("/app"));
        let app_mount = app_mounts.next().ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "Flatpak /app mount is unavailable",
            )
        })?;
        if app_mounts.next().is_some() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "ambiguous stacked Flatpak /app mounts",
            ));
        }
        if app_mount.mount_id == 0
            || app_mount.parent_id == 0
            || app_mount.filesystem_type.is_empty()
            || app_mount.mount_source.is_empty()
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "Flatpak /app mount identity is incomplete",
            ));
        }

        let mut verified_matches = Vec::new();
        for deployment in &deployments {
            let Some(verified) =
                verify_flatpak_deployment(deployment, evidence, session_user_id, units)
            else {
                continue;
            };
            if !self
                .source
                .verifies_application_mount(deployment, evidence, app_mount)
            {
                continue;
            }
            let signature = self.source.verify_commit_signature(deployment)?;
            let Some(signature) = signature else {
                continue;
            };
            if !self.origin_policy.accepts(&signature, &deployment.commit) {
                continue;
            }
            let mut verified = verified;
            verified.signature_mechanism = Some(signature.mechanism);
            verified_matches.push(verified);
            if verified_matches.len() > 1 {
                return Ok(None);
            }
        }
        Ok(verified_matches.pop())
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
    pub fn new(
        source: Box<dyn TrustedFlatpakDeploymentSource>,
        origin_policy: FlatpakOriginPolicy,
    ) -> Self {
        Self {
            resolver: FlatpakDeploymentResolver::new(source, origin_policy),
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
