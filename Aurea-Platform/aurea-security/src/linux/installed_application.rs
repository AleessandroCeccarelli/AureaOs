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

use super::process_identity::ensure_pidfd_alive;
use super::{LinuxProcessIdentityResolver, SystemdCgroupUnitResolver, VerifiedSystemdUnit};

const PROCFS_ROOT: &str = "/proc";
const MAX_EXECUTABLE_PATH_BYTES: usize = 4096;
const MAX_CGROUP_BYTES: usize = 16 * 1024;
const MAX_MOUNTINFO_BYTES: usize = 64 * 1024;

/// Kernel-derived, bounded evidence describing one process instance.
///
/// This is an attribution snapshot, not a standalone authentication token.
/// It must be obtained by the trusted service from procfs and must never be
/// populated from an IPC request. A pidfd pins the process lifetime across
/// catalog lookup, and executable file identity is compared before and after.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinuxProcessApplicationEvidence {
    pub process_id: u32,
    pub user_id: u32,
    pub group_id: u32,
    pub process_start_time: u64,
    pub executable: PathBuf,
    /// Device and inode of the executable opened through /proc/PID/exe.
    /// These identify the actual executable object, not just its pathname.
    pub executable_device: u64,
    pub executable_inode: u64,
    pub executable_mode: u32,
    pub executable_size: u64,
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
        verified_systemd_units: &[VerifiedSystemdUnit],
    ) -> io::Result<Vec<InstalledApplicationIdentity>>;
}

/// Linux resolver that verifies a live process before consulting the
/// trusted installed-application catalog.
pub struct LinuxInstalledUnixApplicationResolver {
    catalog: Box<dyn TrustedInstalledApplicationCatalog>,
    processes: LinuxProcessIdentityResolver,
    systemd: Option<SystemdCgroupUnitResolver>,
}

impl LinuxInstalledUnixApplicationResolver {
    pub fn new(catalog: Box<dyn TrustedInstalledApplicationCatalog>) -> Self {
        Self {
            catalog,
            processes: LinuxProcessIdentityResolver::new(),
            systemd: None,
        }
    }

    /// Enables authoritative systemd cgroup corroboration for catalog
    /// adapters that need to attribute Flatpak application scopes.
    pub fn new_with_systemd_resolver(
        catalog: Box<dyn TrustedInstalledApplicationCatalog>,
        systemd: SystemdCgroupUnitResolver,
    ) -> Self {
        Self {
            catalog,
            processes: LinuxProcessIdentityResolver::new(),
            systemd: Some(systemd),
        }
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
        // Open the kernel-provided exe magic link and capture identity from the
        // resulting descriptor. The catalog must match this device/inode to
        // the exact package-owned executable declaration; path text is not proof.
        let executable_file = File::open(process_dir.join("exe"))
            .map_err(|_| IdentityResolutionError::ApplicationNotInstalled)?;
        let executable_metadata = executable_file
            .metadata()
            .map_err(|_| IdentityResolutionError::ApplicationNotInstalled)?;
        if !executable_metadata.is_file() || executable_metadata.mode() & 0o111 == 0 {
            return Err(IdentityResolutionError::ApplicationNotInstalled);
        }
        let executable_device = executable_metadata.dev();
        let executable_inode = executable_metadata.ino();
        let executable_mode = executable_metadata.mode();
        let executable_size = executable_metadata.len();
        if executable_inode == 0 {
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
            || cgroup_membership
                .chars()
                .any(|character| character.is_control() && character != '\n')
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
            || mountinfo.contains('\0')
            || mountinfo
                .chars()
                .any(|character| character.is_control() && character != '\n')
            || parse_linux_mountinfo(&mountinfo).is_none()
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
            executable_device,
            executable_inode,
            executable_mode,
            executable_size,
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

/// One structurally validated record from Linux /proc/PID/mountinfo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinuxMountInfoEntry {
    pub mount_id: u32,
    pub parent_id: u32,
    pub major: u32,
    pub minor: u32,
    pub root: PathBuf,
    pub mount_point: PathBuf,
    pub filesystem_type: String,
    pub mount_source: String,
    pub super_options: String,
}

/// Parses the kernel mountinfo grammar with strict field and escape validation.
/// This describes mounts only; it does not establish Flatpak provenance.
pub fn parse_linux_mountinfo(contents: &str) -> Option<Vec<LinuxMountInfoEntry>> {
    if contents.is_empty() || contents.len() > MAX_MOUNTINFO_BYTES {
        return None;
    }
    let mut entries = Vec::new();
    let mut seen_mount_ids = std::collections::BTreeSet::new();
    for line in contents.lines() {
        let fields: Vec<&str> = line.split_ascii_whitespace().collect();
        let separator = fields.iter().position(|field| *field == "-")?;
        if separator < 6 || fields.len() < separator + 4 {
            return None;
        }
        let mount_id: u32 = fields[0].parse().ok()?;
        let parent_id: u32 = fields[1].parse().ok()?;
        if mount_id == 0 || parent_id == 0 || !seen_mount_ids.insert(mount_id) {
            return None;
        }
        let (major, minor) = fields[2].split_once(':')?;
        let major = major.parse().ok()?;
        let minor = minor.parse().ok()?;
        let root = decode_mountinfo_path(fields[3])?;
        let mount_point = decode_mountinfo_path(fields[4])?;
        if !root.is_absolute() || !mount_point.is_absolute() {
            return None;
        }
        let filesystem_type = fields[separator + 1];
        let mount_source = fields[separator + 2];
        let super_options = fields[separator + 3];
        if filesystem_type.is_empty()
            || mount_source.is_empty()
            || super_options.is_empty()
            || fields[5].is_empty()
        {
            return None;
        }
        entries.push(LinuxMountInfoEntry {
            mount_id,
            parent_id,
            major,
            minor,
            root,
            mount_point,
            filesystem_type: filesystem_type.to_owned(),
            mount_source: mount_source.to_owned(),
            super_options: super_options.to_owned(),
        });
    }
    (!entries.is_empty()).then_some(entries)
}

fn decode_mountinfo_path(encoded: &str) -> Option<PathBuf> {
    let bytes = encoded.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] != b'\\' {
            decoded.push(bytes[index]);
            index += 1;
            continue;
        }
        if index + 3 >= bytes.len()
            || !bytes[index + 1..index + 4].iter().all(u8::is_ascii_digit)
            || bytes[index + 1..index + 4]
                .iter()
                .any(|digit| *digit > b'7')
        {
            return None;
        }
        let value = (bytes[index + 1] - b'0') * 64
            + (bytes[index + 2] - b'0') * 8
            + (bytes[index + 3] - b'0');
        if value == 0 || value.is_ascii_control() {
            return None;
        }
        decoded.push(value);
        index += 4;
    }
    let value = String::from_utf8(decoded).ok()?;
    (!value.chars().any(char::is_control)).then(|| PathBuf::from(value))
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
            || controllers.split(',').all(|controller| {
                !controller.is_empty()
                    && controller
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
            }))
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

        let (pinned_identity, process_handle) = self
            .processes
            .resolve_pinned(credentials.process_id)
            .map_err(|_| IdentityResolutionError::ProcessExited)?;
        if pinned_identity.process_start_time() != credentials.process_start_time
            || pinned_identity.uid() != credentials.user_id
            || pinned_identity.gid() != credentials.group_id
        {
            return Err(IdentityResolutionError::ProcessExited);
        }
        ensure_pidfd_alive(&process_handle).map_err(|_| IdentityResolutionError::ProcessExited)?;
        let evidence = self.collect_evidence(credentials)?;
        let verified_systemd_units = match &self.systemd {
            Some(resolver) => resolver
                .resolve_active_units(&evidence)
                .map_err(|_| IdentityResolutionError::ApplicationNotInstalled)?,
            None => Vec::new(),
        };
        let mut matches = self
            .catalog
            .resolve_process(&evidence, session_id, &verified_systemd_units)
            .map_err(|_| IdentityResolutionError::ApplicationNotInstalled)?;
        ensure_pidfd_alive(&process_handle).map_err(|_| IdentityResolutionError::ProcessExited)?;

        // Ensure the executable and namespace/cgroup evidence did not change
        // while the trusted catalog was being consulted.
        let final_evidence = self.collect_evidence(credentials)?;
        if evidence != final_evidence {
            return Err(IdentityResolutionError::ProcessExited);
        }
        ensure_pidfd_alive(&process_handle).map_err(|_| IdentityResolutionError::ProcessExited)?;

        match matches.len() {
            0 => Err(IdentityResolutionError::ApplicationNotInstalled),
            1 => Ok(matches.remove(0)),
            _ => Err(IdentityResolutionError::AmbiguousApplicationIdentity),
        }
    }
}


/// Combines independent trusted package catalogs for one desktop session.
///
/// Every backend receives the same kernel-derived process snapshot. A backend
/// error aborts resolution; it is never treated as an empty result. More than
/// one matching installation is intentionally left ambiguous for the outer
/// resolver to reject, including matches reported by different package
/// backends.
pub struct CompositeTrustedInstalledApplicationCatalog {
    catalogs: Vec<Box<dyn TrustedInstalledApplicationCatalog>>,
}

impl CompositeTrustedInstalledApplicationCatalog {
    /// Creates a composite from the package backends enabled by this system.
    ///
    /// An empty catalog list is valid but resolves no application; callers
    /// should normally treat that as an unavailable installation identity.
    pub fn new(catalogs: Vec<Box<dyn TrustedInstalledApplicationCatalog>>) -> Self {
        Self { catalogs }
    }

    /// Returns the number of configured package backends.
    pub fn backend_count(&self) -> usize {
        self.catalogs.len()
    }
}

impl TrustedInstalledApplicationCatalog for CompositeTrustedInstalledApplicationCatalog {
    fn resolve_process(
        &self,
        evidence: &LinuxProcessApplicationEvidence,
        session_id: &str,
        verified_systemd_units: &[VerifiedSystemdUnit],
    ) -> io::Result<Vec<InstalledApplicationIdentity>> {
        let mut matches = Vec::new();

        for catalog in &self.catalogs {
            let mut backend_matches =
                catalog.resolve_process(evidence, session_id, verified_systemd_units)?;

            // Two records are enough to establish ambiguity. Do not keep
            // enumerating package databases once a second owner is found.
            for candidate in backend_matches.drain(..) {
                matches.push(candidate);
                if matches.len() > 1 {
                    return Ok(matches);
                }
            }
        }

        Ok(matches)
    }
}
