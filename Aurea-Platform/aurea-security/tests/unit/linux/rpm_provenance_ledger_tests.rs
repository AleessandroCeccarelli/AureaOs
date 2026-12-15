// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-security/src/linux/rpm_provenance_ledger.rs.
use super::*;
    use crate::linux::rpm_provenance::{RpmPackageInstance, RpmSignerIdentity};

    fn fixture() -> (RpmProvenancePolicy, RpmInstallProvenance) {
        let signer = "A".repeat(40);
        let policy =
            RpmProvenancePolicy::new([signer.clone()], ["aureaos-stable".to_owned()]).unwrap();
        let record = RpmInstallProvenance {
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
        (policy, record)
    }

    fn encode(record: &RpmInstallProvenance) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({
            "schema_version": 1,
            "records": [record]
        }))
        .unwrap()
    }

    #[test]
    fn parses_a_single_approved_record() {
        let (policy, record) = fixture();
        let ledger = parse_rpm_provenance_ledger(&encode(&record), &policy).unwrap();
        assert_eq!(ledger.records, vec![record]);
    }

    #[test]
    fn rejects_unapproved_or_incomplete_records() {
        let (policy, mut record) = fixture();
        record.transaction_complete = false;
        assert_eq!(
            parse_rpm_provenance_ledger(&encode(&record), &policy),
            Err(RpmProvenanceLedgerError::InvalidRecord)
        );
    }

    #[test]
    fn rejects_duplicate_package_instances() {
        let (policy, record) = fixture();
        let bytes = serde_json::to_vec(&serde_json::json!({
            "schema_version": 1,
            "records": [&record, &record]
        }))
        .unwrap();
        assert_eq!(
            parse_rpm_provenance_ledger(&bytes, &policy),
            Err(RpmProvenanceLedgerError::DuplicatePackageInstance)
        );
    }

    #[test]
    fn rejects_unknown_fields_and_duplicate_json_keys() {
        let (policy, record) = fixture();
        let mut value: serde_json::Value = serde_json::from_slice(&encode(&record)).unwrap();
        value["unexpected"] = serde_json::json!(true);
        assert_eq!(
            parse_rpm_provenance_ledger(&serde_json::to_vec(&value).unwrap(), &policy),
            Err(RpmProvenanceLedgerError::InvalidJson)
        );

        let duplicate = br#"{"schema_version":1,"schema_version":1,"records":[]}"#;
        assert_eq!(
            parse_rpm_provenance_ledger(duplicate, &policy),
            Err(RpmProvenanceLedgerError::InvalidJson)
        );
    }

    #[test]
    fn rejects_unsupported_version_and_empty_records() {
        let (policy, _) = fixture();
        assert_eq!(
            parse_rpm_provenance_ledger(br#"{"schema_version":2,"records":[]}"#, &policy),
            Err(RpmProvenanceLedgerError::UnsupportedVersion)
        );
        assert_eq!(
            parse_rpm_provenance_ledger(br#"{"schema_version":1,"records":[]}"#, &policy),
            Err(RpmProvenanceLedgerError::MissingRecords)
        );
    }
