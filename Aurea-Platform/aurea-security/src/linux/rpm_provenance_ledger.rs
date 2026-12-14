// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — strict RPM provenance ledger reader
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded parser and policy validator for the installer's RPM provenance ledger.
//!
//! This module validates ledger contents only. It does not establish file
//! ownership, authenticate the ledger's filesystem location or write records.

use std::collections::BTreeSet;

use super::{
    application_manifest::validate_json_structure,
    rpm_provenance::{RpmInstallProvenance, RpmProvenancePolicy},
};

const MAX_LEDGER_BYTES: usize = 1024 * 1024;
const MAX_LEDGER_RECORDS: usize = 4096;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RpmProvenanceLedger {
    pub records: Vec<RpmInstallProvenance>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RpmProvenanceLedgerError {
    Empty,
    TooLarge,
    InvalidUtf8,
    InvalidJson,
    UnsupportedVersion,
    MissingRecords,
    TooManyRecords,
    InvalidRecord,
    DuplicatePackageInstance,
}

/// Versioned ledger envelope. Unknown fields are rejected to prevent
/// accidental interpretation differences between installer and catalog.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct LedgerDocument {
    schema_version: u32,
    records: Vec<RpmInstallProvenance>,
}

/// Parses a ledger snapshot and validates every record against the active
/// signer/origin policy. The caller must separately authenticate the file
/// descriptor, ownership, permissions and trusted parent directory.
pub fn parse_rpm_provenance_ledger(
    bytes: &[u8],
    policy: &RpmProvenancePolicy,
) -> Result<RpmProvenanceLedger, RpmProvenanceLedgerError> {
    if bytes.is_empty() {
        return Err(RpmProvenanceLedgerError::Empty);
    }
    if bytes.len() > MAX_LEDGER_BYTES {
        return Err(RpmProvenanceLedgerError::TooLarge);
    }
    std::str::from_utf8(bytes).map_err(|_| RpmProvenanceLedgerError::InvalidUtf8)?;
    validate_json_structure(bytes).map_err(|_| RpmProvenanceLedgerError::InvalidJson)?;

    let document: LedgerDocument =
        serde_json::from_slice(bytes).map_err(|_| RpmProvenanceLedgerError::InvalidJson)?;
    if document.schema_version != 1 {
        return Err(RpmProvenanceLedgerError::UnsupportedVersion);
    }
    if document.records.is_empty() {
        return Err(RpmProvenanceLedgerError::MissingRecords);
    }
    if document.records.len() > MAX_LEDGER_RECORDS {
        return Err(RpmProvenanceLedgerError::TooManyRecords);
    }

    let mut package_instances = BTreeSet::new();
    for record in &document.records {
        if !policy.accepts(record) {
            return Err(RpmProvenanceLedgerError::InvalidRecord);
        }
        let package = &record.package;
        let key = format!(
            "{}:{}:{}-{}.{}:{}",
            package.name,
            package
                .epoch
                .map_or_else(|| "(none)".to_owned(), |epoch| epoch.to_string()),
            package.version,
            package.release,
            package.architecture,
            package.header_digest_sha256.to_ascii_lowercase()
        );
        if !package_instances.insert(key) {
            return Err(RpmProvenanceLedgerError::DuplicatePackageInstance);
        }
    }

    Ok(RpmProvenanceLedger {
        records: document.records,
    })
}

#[cfg(test)]
mod tests {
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
}
