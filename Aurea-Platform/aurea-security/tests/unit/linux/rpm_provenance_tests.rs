// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-security/src/linux/rpm_provenance.rs.
use super::*;

fn fixture() -> (RpmProvenancePolicy, RpmInstallProvenance) {
    let signer = "A".repeat(40);
    let policy = RpmProvenancePolicy::new([signer.clone()], ["aureaos-stable".to_owned()]).unwrap();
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
fn rpm_file_identity_matches_extended_linux_device_numbers() {
    // Exercise the upper major/minor bits used by Linux's 64-bit dev_t
    // encoding, not only the legacy 8:8 device-number range.
    let major = 0x1234_u64;
    let minor = 0x5678_u64;
    let encoded = ((major & 0x0fff) << 8)
        | (minor & 0x00ff)
        | ((minor & 0xffff_ff00) << 12)
        | ((major & 0xffff_f000) << 32);
    let identity = RpmFileIdentity {
        device_major: major as u32,
        device_minor: minor as u32,
        inode: 9,
    };

    assert!(identity.matches_kernel_file(encoded, 9));
    assert!(!identity.matches_kernel_file(encoded, 10));
    assert!(!identity.matches_kernel_file(encoded ^ (1 << 20), 9));
}

#[test]
fn rpm_file_identity_rejects_zero_inode() {
    let identity = RpmFileIdentity {
        device_major: 8,
        device_minor: 1,
        inode: 0,
    };

    assert!(!identity.is_valid());
    assert!(!identity.matches_kernel_file((8_u64 << 8) | 1, 0));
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
