// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux installed application identity resolver
// Copyright (C) 2026 Alessandro Ceccarelli

//! Binds a kernel-authenticated process to one trusted installed application
//! record. Package/manifest metadata is supplied by a privileged catalog
//! adapter; process identity and executable attribution are verified here.

use std::{
    fs,
    fs::File,
    io::{self, Read},
    path::PathBuf,
};

use aurea_desktop_api::application::{
    IdentityResolutionError, InstalledApplicationIdentity, InstalledUnixApplicationResolver,
    UnixPeerCredentials,
};

use super::LinuxProcessIdentityResolver;

const PROCFS_ROOT: &str = "/proc";
const MAX_EXECUTABLE_PATH_BYTES: usize = 4096;
const MAX_CGROUP_BYTES: usize = 16 * 1024;
const MAX_MOUNTINFO_BYTES: usize = 64 * 1024;

/// Kernel-derived, bounded evidence describing one process instance.
///
/// This is an attribution snapshot, not a standalone authentication token.
/// It must be obtained by the trusted service from procfs and must never be
/// populated from an IPC request. The process is revalidated after catalog
/// lookup; pidfd pinning remains a separate hardening requirement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinuxProcessApplicationEvidence {
    pub process_id: u32,
    pub user_id: u32,
    pub group_id: u32,
    pub process_start_time: u64,
    pub executable: PathBuf,
    /// Raw, bounded /proc/PID/cgroup contents, retained for authoritative
    /// systemd-scope/Flatpak attribution by the catalog adapter.
    pub cgroup_membership: String,
    /// Raw, bounded /proc/PID/mountinfo snapshot. Mount records are retained
    /// verbatim so a trusted catalog can correlate Flatpak deployment mounts
    /// without trusting paths supplied by the IPC client.
    pub mountinfo: String,
    /// Candidate systemd unit names parsed from cgroup path components.
    /// These are hints only: the catalog must corroborate them with the
    /// systemd manager's authoritative Unit.ControlGroup and ActiveState.
    pub systemd_unit_candidates: Vec<String>,
    /// Inode number of /proc/PID/ns/mnt; identifies the process mount namespace.
    pub mount_namespace_inode: u64,
}

/// One installed application record matched against kernel process evidence.
///
/// Implementations must consult trusted RPM/Flatpak installation metadata,
/// validate the manifest and bind its executable declaration to the actual
/// deployment. Root ownership or executable path equality alone is not proof
/// of package provenance. Ambiguous or unverifiable ownership must be denied.
pub trait TrustedInstalledApplicationCatalog: Send + Sync {
    fn resolve_process(
        &self,
        evidence: &LinuxProcessApplicationEvidence,
        session_id: &str,
    ) -> io::Result<Vec<InstalledApplicationIdentity>>;
}

/// Linux resolver that verifies a live process before consulting the
/// trusted installed-application catalog.
pub struct LinuxInstalledUnixApplicationResolver {
    catalog: Box<dyn TrustedInstalledApplicationCatalog>,
    processes: LinuxProcessIdentityResolver,
}

impl LinuxInstalledUnixApplicationResolver {
    pub fn new(catalog: Box<dyn TrustedInstalledApplicationCatalog>) -> Self {
        Self {
            catalog,
            processes: LinuxProcessIdentityResolver::new(),
        }
    }

    fn verify_peer(&self, credentials: UnixPeerCredentials) -> Result<(), IdentityResolutionError> {
        let identity = self
            .processes
            .resolve(credentials.process_id)
            .map_err(|_| IdentityResolutionError::ProcessExited)?;
        if identity.process_start_time() != credentials.process_start_time
            || identity.uid() != credentials.user_id
            || identity.gid() != credentials.group_id
        {
            return Err(IdentityResolutionError::ProcessExited);
        }
        Ok(())
    }

    fn collect_evidence(
        &self,
        credentials: UnixPeerCredentials,
    ) -> Result<LinuxProcessApplicationEvidence, IdentityResolutionError> {
        let process_dir = PathBuf::from(PROCFS_ROOT).join(credentials.process_id.to_string());
        let executable = fs::read_link(process_dir.join("exe"))
            .map_err(|_| IdentityResolutionError::ProcessExited)?;
        if !executable.is_absolute()
            || executable.as_os_str().as_encoded_bytes().is_empty()
            || executable.as_os_str().as_encoded_bytes().len() > MAX_EXECUTABLE_PATH_BYTES
            || executable.to_string_lossy().ends_with(" (deleted)")
        {
            return Err(IdentityResolutionError::ApplicationNotInstalled);
        }

        let mut cgroup_membership = String::new();
        File::open(process_dir.join("cgroup"))
            .and_then(|file| {
                file.take((MAX_CGROUP_BYTES + 1) as u64)
                    .read_to_string(&mut cgroup_membership)
            })
            .map_err(|_| IdentityResolutionError::ApplicationNotInstalled)?;
        if cgroup_membership.is_empty()
            || cgroup_membership.len() > MAX_CGROUP_BYTES
            || cgroup_membership.contains('\0')
            || cgroup_membership.chars().any(|character| character.is_control() && character != '\n')
            || !cgroup_membership.lines().all(valid_cgroup_line)
        {
            return Err(IdentityResolutionError::ApplicationNotInstalled);
        }

        let systemd_unit_candidates = parse_systemd_unit_candidates(&cgroup_membership)
            .ok_or(IdentityResolutionError::ApplicationNotInstalled)?;

        let mut mountinfo = String::new();
        File::open(process_dir.join("mountinfo"))
            .and_then(|file| {
                file.take((MAX_MOUNTINFO_BYTES + 1) as u64)
                    .read_to_string(&mut mountinfo)
            })
            .map_err(|_| IdentityResolutionError::ApplicationNotInstalled)?;
        if mountinfo.is_empty()
            || mountinfo.len() > MAX_MOUNTINFO_BYTES
            || mountinfo.contains('\\0')
            || mountinfo.chars().any(|character| character.is_control() && character != '\\n')
            || !mountinfo.lines().all(valid_mountinfo_line)
        {
            return Err(IdentityResolutionError::ApplicationNotInstalled);
        }

        let namespace_metadata = fs::metadata(process_dir.join("ns/mnt"))
            .map_err(|_| IdentityResolutionError::ApplicationNotInstalled)?;
        let mount_namespace_inode = namespace_metadata.ino();
        if mount_namespace_inode == 0 {
            return Err(IdentityResolutionError::ApplicationNotInstalled);
        }

        Ok(LinuxProcessApplicationEvidence {
            process_id: credentials.process_id,
            user_id: credentials.user_id,
            group_id: credentials.group_id,
            process_start_time: credentials.process_start_time,
            executable,
            cgroup_membership,
            mountinfo,
            systemd_unit_candidates,
            mount_namespace_inode,
        })
    }
}

const MAX_SYSTEMD_UNIT_CANDIDATES: usize = 16;
const MAX_SYSTEMD_UNIT_NAME_BYTES: usize = 255;

fn parse_systemd_unit_candidates(cgroup_membership: &str) -> Option<Vec<String>> {
    let mut candidates = Vec::new();
    for line in cgroup_membership.lines() {
        let path = line.splitn(3, ':').nth(2)?;
        for component in path.split('/').filter(|component| !component.is_empty()) {
            let is_unit = component.ends_with(".scope") || component.ends_with(".service");
            if !is_unit {
                continue;
            }
            if component.len() > MAX_SYSTEMD_UNIT_NAME_BYTES
                || component == ".scope"
                || component == ".service"
                || component.bytes().any(|byte| {
                    !(byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.' | b'\\'))
                })
            {
                return None;
            }
            if !candidates.iter().any(|candidate| candidate == component) {
                if candidates.len() >= MAX_SYSTEMD_UNIT_CANDIDATES {
                    return None;
                }
                candidates.push(component.to_owned());
            }
        }
    }
    Some(candidates)
}

fn valid_mountinfo_line(line: &str) -> bool {
    // Linux mountinfo has a mandatory " - " separator between the mount
    // fields and filesystem-specific fields. Keep parsing conservative here;
    // deployment interpretation belongs to the trusted catalog.
    !line.is_empty()
        && line.contains(" - ")
        && !line.chars().any(char::is_control)
}

fn valid_cgroup_line(line: &str) -> bool {
    let mut fields = line.splitn(3, ':');
    let hierarchy = fields.next().unwrap_or_default();
    let controllers = fields.next().unwrap_or_default();
    let path = fields.next().unwrap_or_default();
    !hierarchy.is_empty()
        && hierarchy.bytes().all(|byte| byte.is_ascii_digit())
        && !path.is_empty()
        && path.starts_with('/')
        && !path.chars().any(char::is_control)
        && (controllers.is_empty()
            || controllers
                .split(',')
                .all(|controller| !controller.is_empty()
                    && controller.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' )))
}


use std::os::unix::fs::MetadataExt;

impl InstalledUnixApplicationResolver for LinuxInstalledUnixApplicationResolver {
    fn resolve_process(
        &self,
        credentials: UnixPeerCredentials,
        session_id: &str,
    ) -> Result<InstalledApplicationIdentity, IdentityResolutionError> {
        if credentials.process_id == 0 || credentials.process_start_time == 0 {
            return Err(IdentityResolutionError::ProcessExited);
        }
        if session_id.is_empty()
            || session_id.len() > 128
            || session_id.chars().any(char::is_control)
        {
            return Err(IdentityResolutionError::SessionUnavailable);
        }

        self.verify_peer(credentials)?;
        let evidence = self.collect_evidence(credentials)?;
        let mut matches = self
            .catalog
            .resolve_process(&evidence, session_id)
            .map_err(|_| IdentityResolutionError::ApplicationNotInstalled)?;
        self.verify_peer(credentials)?;

        // Ensure the executable and namespace/cgroup evidence did not change
        // while the trusted catalog was being consulted.
        let final_evidence = self.collect_evidence(credentials)?;
        if evidence != final_evidence {
            return Err(IdentityResolutionError::ProcessExited);
        }

        match matches.len() {
            0 => Err(IdentityResolutionError::ApplicationNotInstalled),
            1 => Ok(matches.remove(0)),
            _ => Err(IdentityResolutionError::AmbiguousApplicationIdentity),
        }
    }
}
