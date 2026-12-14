// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — RPM package provenance contracts
// Copyright (C) 2026 Alessandro Ceccarelli

//! Fail-closed data contracts for the native RPM catalog adapter.
//!
//! This module does not query librpm or verify signatures itself. Only the
//! future trusted librpm adapter may create VerifiedRpmPackage values.

use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RpmFileIdentity {
    pub device_major: u32,
    pub device_minor: u32,
    pub inode: u64,
}

impl RpmFileIdentity {
    pub fn is_valid(&self) -> bool {
        self.inode != 0
    }

    /// Compares RPM's major/minor/inode tuple with a kernel device and inode.
    /// Linux encodes device numbers in dev_t using the generic kernel layout.
    pub fn matches_kernel_file(&self, device: u64, inode: u64) -> bool {
        if !self.is_valid() || inode == 0 {
            return false;
        }
        let major = ((device >> 8) & 0x0fff) | ((device >> 32) & 0xffff_f000);
        let minor = (device & 0x00ff) | ((device >> 12) & 0xffff_ff00);
        self.inode == inode
            && self.device_major as u64 == major
            && self.device_minor as u64 == minor
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RpmPackageInstance {
    pub name: String,
    pub epoch: Option<u64>,
    pub version: String,
    pub release: String,
    pub architecture: String,
    /// SHA-256 digest of the immutable RPM header identity, lowercase hex.
    pub header_digest_sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RpmSignerIdentity {
    /// Full OpenPGP fingerprint, normalized to uppercase hexadecimal.
    pub fingerprint: String,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RpmInstallProvenance {
    pub package: RpmPackageInstance,
    pub signer: RpmSignerIdentity,
    /// Repository ID or explicit local-install origin recorded by the trusted installer.
    pub origin: String,
    /// Opaque transaction identifier from the completed DNF/RPM transaction.
    pub transaction_id: String,
    pub transaction_complete: bool,
    pub manifest_sha256: String,
    pub application_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RpmProvenancePolicy {
    approved_signers: BTreeSet<String>,
    approved_origins: BTreeSet<String>,
}

impl RpmProvenancePolicy {
    pub fn new(
        signers: impl IntoIterator<Item = String>,
        origins: impl IntoIterator<Item = String>,
    ) -> Option<Self> {
        let approved_signers: BTreeSet<String> = signers
            .into_iter()
            .map(|value| value.to_ascii_uppercase())
            .collect();
        let approved_origins: BTreeSet<String> = origins.into_iter().collect();

        if approved_signers.is_empty()
            || approved_origins.is_empty()
            || approved_signers.iter().any(|value| {
                !matches!(value.len(), 40 | 64)
                    || !value.bytes().all(|byte| byte.is_ascii_hexdigit())
            })
            || approved_origins.iter().any(|value| {
                value.is_empty() || value.len() > 256 || value.chars().any(char::is_control)
            })
        {
            return None;
        }

        Some(Self {
            approved_signers,
            approved_origins,
        })
    }

    pub fn accepts(&self, provenance: &RpmInstallProvenance) -> bool {
        provenance.transaction_complete
            && self
                .approved_signers
                .contains(&provenance.signer.fingerprint.to_ascii_uppercase())
            && self.approved_origins.contains(&provenance.origin)
            && valid_sha256(&provenance.package.header_digest_sha256)
            && valid_sha256(&provenance.manifest_sha256)
            && valid_rpm_atom(&provenance.package.name)
            && valid_rpm_atom(&provenance.package.version)
            && valid_rpm_atom(&provenance.package.release)
            && valid_rpm_atom(&provenance.package.architecture)
            && valid_bounded_text(&provenance.transaction_id, 256)
            && valid_bounded_text(&provenance.application_id, 255)
    }
}

fn valid_rpm_atom(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 256
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'+' | b'-'))
}

fn valid_bounded_text(value: &str, max_bytes: usize) -> bool {
    !value.is_empty() && value.len() <= max_bytes && !value.chars().any(char::is_control)
}

fn valid_sha256(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// Evidence emitted only after the native RPM backend has:
/// - found exactly one installed package owning the executable file identity;
/// - verified the package signer against the RPM keyring and AureaOS policy;
/// - matched a completed installer provenance record;
/// - matched the manifest digest and application binding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedRpmPackage {
    package: RpmPackageInstance,
    signer: RpmSignerIdentity,
    file: RpmFileIdentity,
    manifest_sha256: String,
    application_id: String,
}

impl VerifiedRpmPackage {
    pub(super) fn from_verified_backend(
        provenance: &RpmInstallProvenance,
        file: RpmFileIdentity,
        policy: &RpmProvenancePolicy,
        actual_manifest_sha256: &str,
    ) -> Option<Self> {
        if !file.is_valid()
            || !policy.accepts(provenance)
            || !valid_sha256(actual_manifest_sha256)
            || !provenance
                .manifest_sha256
                .eq_ignore_ascii_case(actual_manifest_sha256)
        {
            return None;
        }

        Some(Self {
            package: provenance.package.clone(),
            signer: provenance.signer.clone(),
            file,
            manifest_sha256: actual_manifest_sha256.to_ascii_lowercase(),
            application_id: provenance.application_id.clone(),
        })
    }

    pub fn package(&self) -> &RpmPackageInstance {
        &self.package
    }
    pub fn signer(&self) -> &RpmSignerIdentity {
        &self.signer
    }
    pub fn file(&self) -> &RpmFileIdentity {
        &self.file
    }
    pub fn manifest_sha256(&self) -> &str {
        &self.manifest_sha256
    }
    pub fn application_id(&self) -> &str {
        &self.application_id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (RpmProvenancePolicy, RpmInstallProvenance) {
        let signer = "A".repeat(40);
        let policy =
            RpmProvenancePolicy::new([signer.clone()], ["aureaos-stable".to_owned()]).unwrap();
        let provenance = RpmInstallProvenance {
            package: RpmPackageInstance {
                name: "aurea-example".into(),
                epoch: None,
                version: "1.0".into(),
                release: "1.fc45".into(),
                architecture: "x86_64".into(),
                header_digest_sha256: "b".repeat(64),
            },
            signer: RpmSignerIdentity {
                fingerprint: signer,
            },
            origin: "aureaos-stable".into(),
            transaction_id: "txn-123".into(),
            transaction_complete: true,
            manifest_sha256: "c".repeat(64),
            application_id: "org.aureaos.example".into(),
        };
        (policy, provenance)
    }

    #[test]
    fn accepts_only_complete_approved_provenance() {
        let (policy, provenance) = fixture();
        assert!(policy.accepts(&provenance));
        let mut incomplete = provenance.clone();
        incomplete.transaction_complete = false;
        assert!(!policy.accepts(&incomplete));
    }

    #[test]
    fn rejects_unapproved_signer_and_origin() {
        let (policy, mut provenance) = fixture();
        provenance.signer.fingerprint = "D".repeat(40);
        assert!(!policy.accepts(&provenance));
        let (_, mut provenance) = fixture();
        provenance.origin = "unknown-remote".into();
        assert!(!policy.accepts(&provenance));
    }

    #[test]
    fn rejects_invalid_digests_and_empty_policy() {
        assert!(RpmProvenancePolicy::new(Vec::new(), ["repo".into()]).is_none());
        let (policy, mut provenance) = fixture();
        provenance.manifest_sha256 = "not-a-digest".into();
        assert!(!policy.accepts(&provenance));
    }

    #[test]
    fn rpm_file_identity_matches_linux_device_and_inode() {
        let identity = RpmFileIdentity {
            device_major: 8,
            device_minor: 1,
            inode: 42,
        };
        // Linux dev_t encoding for major 8, minor 1.
        assert!(identity.matches_kernel_file((8u64 << 8) | 1, 42));
        assert!(!identity.matches_kernel_file((8u64 << 8) | 1, 43));
        assert!(!identity.matches_kernel_file((8u64 << 8) | 2, 42));
        assert!(!identity.matches_kernel_file((8u64 << 8) | 1, 0));
    }

    #[test]
    fn verified_evidence_binds_file_and_manifest() {
        let (policy, provenance) = fixture();
        let file = RpmFileIdentity {
            device_major: 8,
            device_minor: 1,
            inode: 42,
        };
        assert!(
            VerifiedRpmPackage::from_verified_backend(
                &provenance,
                file.clone(),
                &policy,
                &"c".repeat(64)
            )
            .is_some()
        );
        assert!(
            VerifiedRpmPackage::from_verified_backend(&provenance, file, &policy, &"d".repeat(64))
                .is_none()
        );
    }
}
