// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — application registry persistence
// Copyright (C) 2026 Alessandro Ceccarelli

//! Durable, backend-neutral application registry records.
//!
//! This module persists identities only after a trusted installer adapter has
//! produced verified registration evidence. It does not query RPM/Flatpak,
//! verify package signatures or infer trust from a manifest pathname.

use std::sync::Mutex;

use aurea_desktop_api::application::ApplicationId;
use aurea_storage::{
    ArchiveConfig, ArchiveId, Durability, RecordKey, RecordValue, StorageArchive, StorageBackend,
    StorageError, StorageLimits,
};
use sha2::{Digest, Sha256};

use super::application_manifest::parse_application_install_manifest;

const ARCHIVE_ID: &str = "aurea-application-registry";
const ARCHIVE_SCHEMA: u32 = 1;
const KEY_PREFIX: &[u8] = b"application-v1/";
const MAX_RECORD_BYTES: u64 = 256 * 1024;
const MAX_ARCHIVE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_APPLICATIONS: u32 = 4096;
const SCAN_LIMIT: u32 = MAX_APPLICATIONS + 1;

/// Stable package backend discriminator. This is provenance metadata, never
/// part of the public ApplicationId or permission policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RegistryPackageBackend {
    Rpm,
    Flatpak,
}

/// A durable registry projection of one verified installation.
///
/// Raw manifest bytes are retained so schema validation and digest checking
/// can be repeated on every read. Package-specific identifiers are opaque
/// strings; callers must not use them as application identity.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApplicationRegistryRecord {
    pub schema_version: u32,
    pub application_id: ApplicationId,
    pub manifest_sha256: String,
    pub manifest_bytes: Vec<u8>,
    pub backend: RegistryPackageBackend,
    pub package_instance: String,
    pub transaction_id: String,
    pub installed_unix_seconds: u64,
    pub executables: Vec<RegistryExecutable>,
}

/// One executable binding declared by the trusted installation manifest.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegistryExecutable {
    pub id: String,
    pub package_relative_path: String,
}

/// Errors returned by the persistent registry.
#[derive(Debug)]
pub enum ApplicationRegistryError {
    Storage(StorageError),
    InvalidRecord,
    NotFound,
    AlreadyRegistered,
    CapacityExceeded,
}

impl std::fmt::Display for ApplicationRegistryError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Storage(error) => {
                write!(formatter, "application registry storage failed: {error:?}")
            }
            Self::InvalidRecord => formatter.write_str("application registry record is invalid"),
            Self::NotFound => formatter.write_str("application is not registered"),
            Self::AlreadyRegistered => formatter.write_str("application is already registered"),
            Self::CapacityExceeded => formatter.write_str("application registry capacity exceeded"),
        }
    }
}

impl std::error::Error for ApplicationRegistryError {}

impl From<StorageError> for ApplicationRegistryError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Read/query API for the durable AureaOS application registry.
///
/// The write path is intentionally crate-private. Only trusted installer
/// adapters inside Aurea Security may publish records after authenticating
/// package provenance, manifest ownership and executable bindings.
pub struct ApplicationRegistryStore {
    archive: Box<dyn StorageArchive>,
    lock: Mutex<()>,
}

impl ApplicationRegistryStore {
    pub fn open(backend: &dyn StorageBackend) -> Result<Self, ApplicationRegistryError> {
        let archive_id = ArchiveId::new(ARCHIVE_ID)?;
        let archive = backend.open_archive(
            &archive_id,
            ArchiveConfig {
                schema_version: ARCHIVE_SCHEMA,
                durability: Durability::Durable,
                limits: StorageLimits {
                    maximum_record_bytes: MAX_RECORD_BYTES,
                    maximum_archive_bytes: MAX_ARCHIVE_BYTES,
                    maximum_scan_records: SCAN_LIMIT,
                },
            },
        )?;
        archive.verify_integrity()?;
        Ok(Self {
            archive,
            lock: Mutex::new(()),
        })
    }

    pub fn get(
        &self,
        application_id: &ApplicationId,
    ) -> Result<Option<ApplicationRegistryRecord>, ApplicationRegistryError> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| ApplicationRegistryError::InvalidRecord)?;
        let key = registry_key(application_id)?;
        self.archive
            .get(&key)?
            .map(|value| decode_record(value.as_bytes(), application_id))
            .transpose()
    }

    pub fn list(&self) -> Result<Vec<ApplicationRegistryRecord>, ApplicationRegistryError> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| ApplicationRegistryError::InvalidRecord)?;
        let records = self.archive.scan_prefix(KEY_PREFIX, SCAN_LIMIT)?;
        if records.len() > MAX_APPLICATIONS as usize {
            return Err(ApplicationRegistryError::CapacityExceeded);
        }
        let mut applications = records
            .iter()
            .map(|stored| {
                let decoded: ApplicationRegistryRecord =
                    serde_json::from_slice(stored.value.as_bytes())
                        .map_err(|_| ApplicationRegistryError::InvalidRecord)?;
                validate_record(&decoded)?;
                if registry_key(&decoded.application_id)?.as_bytes() != stored.key.as_bytes() {
                    return Err(ApplicationRegistryError::InvalidRecord);
                }
                Ok(decoded)
            })
            .collect::<Result<Vec<_>, ApplicationRegistryError>>()?;
        applications.sort_by(|left, right| {
            left.application_id
                .as_str()
                .cmp(right.application_id.as_str())
        });
        Ok(applications)
    }

    /// Atomically inserts a record after an internal trusted installer has
    /// completed package verification. This method is not exposed outside
    /// this crate; never widen its visibility to an application-facing API.
    pub(crate) fn register_verified(
        &self,
        record: ApplicationRegistryRecord,
    ) -> Result<(), ApplicationRegistryError> {
        validate_record(&record)?;
        let _guard = self
            .lock
            .lock()
            .map_err(|_| ApplicationRegistryError::InvalidRecord)?;
        let key = registry_key(&record.application_id)?;
        if self.archive.get(&key)?.is_some() {
            return Err(ApplicationRegistryError::AlreadyRegistered);
        }
        let count = self.archive.scan_prefix(KEY_PREFIX, SCAN_LIMIT)?.len();
        if count >= MAX_APPLICATIONS as usize {
            return Err(ApplicationRegistryError::CapacityExceeded);
        }
        let bytes =
            serde_json::to_vec(&record).map_err(|_| ApplicationRegistryError::InvalidRecord)?;
        let value = RecordValue::new(bytes, MAX_RECORD_BYTES)?;
        let mut transaction = self.archive.begin_write()?;
        transaction.put(key, value)?;
        transaction.commit()?;
        self.archive.flush()?;
        Ok(())
    }

    /// Replaces an existing record as part of a verified package upgrade.
    /// The caller must serialize this operation with the package transaction.
    pub(crate) fn replace_verified(
        &self,
        record: ApplicationRegistryRecord,
    ) -> Result<(), ApplicationRegistryError> {
        validate_record(&record)?;
        let _guard = self
            .lock
            .lock()
            .map_err(|_| ApplicationRegistryError::InvalidRecord)?;
        let key = registry_key(&record.application_id)?;
        if self.archive.get(&key)?.is_none() {
            return Err(ApplicationRegistryError::NotFound);
        }
        let bytes =
            serde_json::to_vec(&record).map_err(|_| ApplicationRegistryError::InvalidRecord)?;
        let value = RecordValue::new(bytes, MAX_RECORD_BYTES)?;
        let mut transaction = self.archive.begin_write()?;
        transaction.put(key, value)?;
        transaction.commit()?;
        self.archive.flush()?;
        Ok(())
    }

    /// Removes an application only after the trusted installer confirms that
    /// its uninstall transaction has completed successfully.
    pub(crate) fn remove_verified(
        &self,
        application_id: &ApplicationId,
    ) -> Result<bool, ApplicationRegistryError> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| ApplicationRegistryError::InvalidRecord)?;
        let key = registry_key(application_id)?;
        if self.archive.get(&key)?.is_none() {
            return Ok(false);
        }
        let mut transaction = self.archive.begin_write()?;
        transaction.delete(&key)?;
        transaction.commit()?;
        self.archive.flush()?;
        Ok(true)
    }
}

fn registry_key(application_id: &ApplicationId) -> Result<RecordKey, ApplicationRegistryError> {
    let mut key = KEY_PREFIX.to_vec();
    key.extend_from_slice(application_id.as_str().as_bytes());
    RecordKey::new(key).map_err(Into::into)
}

fn decode_record(
    bytes: &[u8],
    expected_id: &ApplicationId,
) -> Result<ApplicationRegistryRecord, ApplicationRegistryError> {
    let record: ApplicationRegistryRecord =
        serde_json::from_slice(bytes).map_err(|_| ApplicationRegistryError::InvalidRecord)?;
    validate_record(&record)?;
    if &record.application_id != expected_id {
        return Err(ApplicationRegistryError::InvalidRecord);
    }
    Ok(record)
}

fn validate_record(record: &ApplicationRegistryRecord) -> Result<(), ApplicationRegistryError> {
    if record.schema_version != 1
        || record.manifest_bytes.is_empty()
        || record.manifest_bytes.len() > 64 * 1024
        || !valid_sha256(&record.manifest_sha256)
        || record.package_instance.is_empty()
        || record.package_instance.len() > 512
        || record.package_instance.chars().any(char::is_control)
        || record.transaction_id.is_empty()
        || record.transaction_id.len() > 256
        || record.transaction_id.chars().any(char::is_control)
        || record.installed_unix_seconds == 0
        || record.executables.is_empty()
        || record.executables.len() > 64
    {
        return Err(ApplicationRegistryError::InvalidRecord);
    }

    let parsed = parse_application_install_manifest(&record.manifest_bytes)
        .map_err(|_| ApplicationRegistryError::InvalidRecord)?;
    let actual_digest = Sha256::digest(&record.manifest_bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    if parsed.application.id != record.application_id
        || !actual_digest.eq_ignore_ascii_case(&record.manifest_sha256)
        || parsed.executables.len() != record.executables.len()
    {
        return Err(ApplicationRegistryError::InvalidRecord);
    }

    for (declared, stored) in parsed.executables.iter().zip(&record.executables) {
        if declared.id != stored.id || declared.path != stored.package_relative_path {
            return Err(ApplicationRegistryError::InvalidRecord);
        }
    }
    Ok(())
}

fn valid_sha256(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_manifest_digest_shape() {
        assert!(!valid_sha256("not-a-digest"));
        assert!(valid_sha256(&"a".repeat(64)));
    }

    #[test]
    fn registry_key_is_scoped_to_aurea_application_id() {
        let id = ApplicationId::new("org.aureaos.example").unwrap();
        let key = registry_key(&id).unwrap();
        assert_eq!(key.as_bytes(), b"application-v1/org.aureaos.example");
    }

    #[test]
    fn validates_manifest_digest_identity_and_executable_bindings() {
        let manifest = br#"{
          "schema_version": 1,
          "application": {
            "id": "org.aureaos.example",
            "name": "Example",
            "version": "1.0.0",
            "api_version": { "major": 1, "minor": 2 },
            "capabilities": []
          },
          "executables": [{ "id": "main", "path": "usr/bin/example" }]
        }"#
        .to_vec();
        let digest = Sha256::digest(&manifest)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        let mut record = ApplicationRegistryRecord {
            schema_version: 1,
            application_id: ApplicationId::new("org.aureaos.example").unwrap(),
            manifest_sha256: digest,
            manifest_bytes: manifest,
            backend: RegistryPackageBackend::Rpm,
            package_instance: "aurea-example-1.0-1.x86_64".into(),
            transaction_id: "txn-1".into(),
            installed_unix_seconds: 1,
            executables: vec![RegistryExecutable {
                id: "main".into(),
                package_relative_path: "usr/bin/example".into(),
            }],
        };
        assert!(validate_record(&record).is_ok());

        record.manifest_sha256 = "a".repeat(64);
        assert!(matches!(
            validate_record(&record),
            Err(ApplicationRegistryError::InvalidRecord)
        ));
        record.manifest_sha256 = Sha256::digest(&record.manifest_bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        record.executables[0].package_relative_path = "usr/bin/impostor".into();
        assert!(matches!(
            validate_record(&record),
            Err(ApplicationRegistryError::InvalidRecord)
        ));
    }

    #[test]
    fn rejects_untrusted_or_incomplete_registry_records() {
        let record = ApplicationRegistryRecord {
            schema_version: 1,
            application_id: ApplicationId::new("org.aureaos.example").unwrap(),
            manifest_sha256: "x".repeat(64),
            manifest_bytes: Vec::new(),
            backend: RegistryPackageBackend::Rpm,
            package_instance: "aurea-example-1.0-1.x86_64".into(),
            transaction_id: "txn-1".into(),
            installed_unix_seconds: 1,
            executables: vec![RegistryExecutable {
                id: "main".into(),
                package_relative_path: "usr/bin/example".into(),
            }],
        };
        assert!(matches!(
            validate_record(&record),
            Err(ApplicationRegistryError::InvalidRecord)
        ));
    }
}
