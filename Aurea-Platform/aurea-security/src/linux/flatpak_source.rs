// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — trusted system Flatpak deployment source
// Copyright (C) 2026 Alessandro Ceccarelli

//! Concrete read-only Flatpak source for the trusted installed-application
//! resolver. It enumerates only active system application deployments and
//! revalidates the active commit, pinned files tree and OSTree signature at
//! every attribution boundary.

use std::{io, path::PathBuf};

use super::{
    LinuxMountInfoEntry, LinuxProcessApplicationEvidence,
    flatpak_deployment::{
        FlatpakInstallationScope, FlatpakOriginPolicy, TrustedFlatpakDeployment,
        TrustedFlatpakDeploymentSource, VerifiedFlatpakCommitSignature,
    },
    flatpak_installation::{SystemFlatpakInstallation, open_system_flatpak_installation},
    flatpak_ostree::{
        VerifiedSystemFlatpakDeployment, active_system_flatpak_commit,
        resolve_active_system_flatpak_deployment,
    },
    flatpak_policy::load_system_flatpak_origin_policy,
};

const SYSTEM_APPLICATION_ROOT: &str = "/var/lib/flatpak/app";

/// Concrete trusted source for root-managed system Flatpak applications.
///
/// The policy and installation descriptors are captured at construction.
/// Mutable `active` links and deployment metadata are reopened and verified
/// for every process attribution; no cached path or prior decision is trusted.
pub struct SystemFlatpakDeploymentSource {
    installation: SystemFlatpakInstallation,
    remote_name: String,
    signer_fingerprint: String,
}

impl SystemFlatpakDeploymentSource {
    /// Opens the protected system installation and loads the root-managed
    /// remote/key policy. Missing or invalid policy prevents construction.
    pub fn open_system() -> io::Result<Self> {
        Self::from_policy(load_system_flatpak_origin_policy()?)
    }

    /// Builds the installed-application catalog and its source from the same
    /// root-managed policy snapshot, avoiding independently supplied trust data.
    pub fn open_system_catalog()
    -> io::Result<super::flatpak_deployment::FlatpakInstalledApplicationCatalog> {
        let policy = load_system_flatpak_origin_policy()?;
        let source = Self::from_policy(policy.clone())?;
        Ok(
            super::flatpak_deployment::FlatpakInstalledApplicationCatalog::new(
                Box::new(source),
                policy,
            ),
        )
    }

    fn from_policy(policy: super::flatpak_deployment::FlatpakOriginPolicy) -> io::Result<Self> {
        let remote_name = policy
            .approved_remote()
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "Flatpak policy must contain exactly one remote",
                )
            })?
            .to_owned();
        let signer_fingerprint = policy
            .approved_signer_fingerprint()
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "Flatpak policy must contain exactly one signer",
                )
            })?
            .to_owned();
        let installation = open_system_flatpak_installation()?;
        Ok(Self {
            installation,
            remote_name,
            signer_fingerprint,
        })
    }

    fn resolve_record(
        &self,
        deployment: &TrustedFlatpakDeployment,
    ) -> io::Result<VerifiedSystemFlatpakDeployment> {
        if deployment.scope != FlatpakInstallationScope::System
            || deployment.application_id != deployment.metadata.application_id
            || deployment.commit.len() != 64
            || !deployment
                .commit
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit())
        {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Flatpak deployment record is invalid",
            ));
        }
        let branch = self.installation.open_branch(
            deployment.application_id.as_str(),
            &deployment.architecture,
            &deployment.branch,
        )?;
        let active = active_system_flatpak_commit(branch.as_fd())?;
        if active != deployment.commit.to_ascii_lowercase() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Flatpak active deployment changed",
            ));
        }
        let verified = resolve_active_system_flatpak_deployment(
            branch.as_fd(),
            &self.remote_name,
            &active,
            &self.signer_fingerprint,
        )?;
        if verified.deployment().metadata() != &deployment.metadata
            || verified.signature().commit() != active
            || verified.signature().remote_name() != self.remote_name
            || !verified
                .signature()
                .signer_fingerprint()
                .eq_ignore_ascii_case(&self.signer_fingerprint)
        {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Flatpak deployment identity changed",
            ));
        }
        Ok(verified)
    }

    fn deployment_path(
        application_id: &str,
        architecture: &str,
        branch: &str,
        commit: &str,
    ) -> PathBuf {
        PathBuf::from(SYSTEM_APPLICATION_ROOT)
            .join(application_id)
            .join(architecture)
            .join(branch)
            .join(commit)
    }
}

impl TrustedFlatpakDeploymentSource for SystemFlatpakDeploymentSource {
    fn deployments_for_session(
        &self,
        _user_id: u32,
        _session_id: &str,
    ) -> io::Result<Vec<TrustedFlatpakDeployment>> {
        let mut deployments = Vec::new();
        for application_id in self.installation.application_ids()? {
            for architecture in self.installation.architectures(&application_id)? {
                for branch_name in self.installation.branches(&application_id, &architecture)? {
                    let branch = self.installation.open_branch(
                        &application_id,
                        &architecture,
                        &branch_name,
                    )?;
                    let commit = match active_system_flatpak_commit(branch.as_fd()) {
                        Ok(commit) => commit,
                        // Old/unpublished branches have no active deployment and
                        // cannot identify a running application process.
                        Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                        Err(error) => return Err(error),
                    };
                    let verified = match resolve_active_system_flatpak_deployment(
                        branch.as_fd(),
                        &self.remote_name,
                        &commit,
                        &self.signer_fingerprint,
                    ) {
                        Ok(verified) => verified,
                        // A deployment signed by another key, with a revoked/
                        // expired signature, or with invalid metadata is simply
                        // not a trusted application candidate. Never promote it.
                        Err(error) if error.kind() == io::ErrorKind::PermissionDenied => continue,
                        Err(error) => return Err(error),
                    };
                    let metadata = verified.deployment().metadata().clone();
                    if metadata.application_id.as_str() != application_id {
                        return Err(io::Error::new(
                            io::ErrorKind::PermissionDenied,
                            "Flatpak deployment metadata does not match its installation reference",
                        ));
                    }
                    let deployment_root = Self::deployment_path(
                        &application_id,
                        &architecture,
                        &branch_name,
                        &commit,
                    );
                    deployments.push(TrustedFlatpakDeployment {
                        scope: FlatpakInstallationScope::System,
                        application_id: metadata.application_id.clone(),
                        architecture: architecture.clone(),
                        branch: branch_name,
                        commit,
                        files_root: deployment_root.join("files"),
                        deployment_root,
                        metadata,
                    });
                    if deployments.len() > 4096 {
                        return Err(io::Error::new(
                            io::ErrorKind::PermissionDenied,
                            "Flatpak active deployment count exceeds the configured bound",
                        ));
                    }
                }
            }
        }
        Ok(deployments)
    }

    fn verifies_application_mount(
        &self,
        deployment: &TrustedFlatpakDeployment,
        evidence: &LinuxProcessApplicationEvidence,
        app_mount: &LinuxMountInfoEntry,
    ) -> bool {
        self.resolve_record(deployment)
            .and_then(|verified| verified.matches_process_application_mount(evidence, app_mount))
            .unwrap_or(false)
    }

    fn verify_commit_signature(
        &self,
        deployment: &TrustedFlatpakDeployment,
    ) -> io::Result<Option<VerifiedFlatpakCommitSignature>> {
        let verified = self.resolve_record(deployment)?;
        Ok(Some(verified.signature().clone()))
    }
}
