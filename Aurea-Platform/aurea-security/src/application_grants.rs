// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — durable application permission grants
// Copyright (C) 2026 Alessandro Ceccarelli

//! Durable permission-grant storage adapter backed by Aurea Storage.

use std::{
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

use aurea_desktop_api::application::{
    ApplicationCapability, ApplicationId, GrantIdGenerator, GrantRepository, GrantRepositoryError,
    PermissionClock, PermissionGrantId, PermissionGrantRecord, PermissionScope,
};
use aurea_storage::{
    ArchiveConfig, ArchiveId, Durability, RecordKey, RecordValue, StorageArchive, StorageBackend,
    StorageError, StorageLimits,
};

const ARCHIVE_ID: &str = "aurea-application-permissions";
const ARCHIVE_SCHEMA: u32 = 1;
const RECORD_PREFIX: &[u8] = b"grant-v1/";
const ENDED_SESSION_PREFIX: &[u8] = b"session-ended-v1/";
const MAX_RECORD_BYTES: u64 = 4096;
const MAX_ARCHIVE_BYTES: u64 = 4 * 1024 * 1024;
const MAX_GRANTS: u32 = 4096;
const GRANT_SCAN_LIMIT: u32 = MAX_GRANTS + 1;
// Every encoded archive record needs at least 13 bytes (key/value lengths
// plus a one-byte key). This bounds a complete scan by the 4 MiB archive cap.
const ARCHIVE_SCAN_LIMIT: u32 = (MAX_ARCHIVE_BYTES / 13 + 1) as u32;

/// Transactional persistent implementation of the application grant repository.
///
/// The archive must be opened from the user's protected Aurea Storage root.
/// Records are scoped by application ID in their key as well as their payload;
/// malformed records fail closed instead of being silently discarded.
pub struct StorageGrantRepository {
    archive: Box<dyn StorageArchive>,
    transaction_lock: Mutex<()>,
    boot_id: String,
}

impl StorageGrantRepository {
    pub fn open(backend: &dyn StorageBackend) -> Result<Self, GrantRepositoryError> {
        let archive_id = ArchiveId::new(ARCHIVE_ID).map_err(map_storage_error)?;
        let archive = backend
            .open_archive(
                &archive_id,
                ArchiveConfig {
                    schema_version: ARCHIVE_SCHEMA,
                    durability: Durability::Durable,
                    limits: StorageLimits {
                        maximum_record_bytes: MAX_RECORD_BYTES,
                        maximum_archive_bytes: MAX_ARCHIVE_BYTES,
                        maximum_scan_records: ARCHIVE_SCAN_LIMIT,
                    },
                },
            )
            .map_err(map_storage_error)?;
        archive.verify_integrity().map_err(map_storage_error)?;
        let boot_id = read_boot_id()?;
        let repository = Self {
            archive,
            transaction_lock: Mutex::new(()),
            boot_id,
        };
        repository.prune_previous_boot_tombstones()?;
        Ok(repository)
    }

    /// Reclaims tombstones from earlier kernel boots. Such markers can no
    /// longer protect a live logind session: boot IDs are unique per boot,
    /// and processes from an earlier boot cannot still be issuing grants.
    ///
    /// The scan is complete because its limit is derived from the archive's
    /// maximum encoded size. Deletion is committed as one snapshot-checked
    /// transaction; on conflict or durability failure repository startup
    /// fails closed rather than continuing with ambiguous maintenance state.
    fn prune_previous_boot_tombstones(&self) -> Result<(), GrantRepositoryError> {
        let _guard = self
            .transaction_lock
            .lock()
            .map_err(|_| GrantRepositoryError::Unavailable)?;
        let current_prefix = format!(
            "{}{}/",
            std::str::from_utf8(ENDED_SESSION_PREFIX)
                .map_err(|_| GrantRepositoryError::CorruptRecord)?,
            self.boot_id
        );
        // Capture the snapshot before scanning. The commit then validates
        // that the complete tombstone scan and the deletion set describe the
        // same archive state, even when another broker process is active.
        let mut transaction = self.archive.begin_write().map_err(map_storage_error)?;
        let records = self
            .archive
            .scan_prefix(ENDED_SESSION_PREFIX, ARCHIVE_SCAN_LIMIT)
            .map_err(map_storage_error)?;
        let stale_keys: Vec<_> = records
            .into_iter()
            .filter(|record| !record.key.as_bytes().starts_with(current_prefix.as_bytes()))
            .map(|record| record.key)
            .collect();
        if stale_keys.is_empty() {
            transaction.rollback().map_err(map_storage_error)?;
            return Ok(());
        }
        for key in stale_keys {
            transaction.delete(&key).map_err(map_storage_error)?;
        }
        transaction.commit().map_err(map_storage_error)
    }

    fn prefix(application_id: &ApplicationId) -> Vec<u8> {
        let mut prefix = RECORD_PREFIX.to_vec();
        prefix.extend_from_slice(application_id.as_str().as_bytes());
        prefix.push(b'/');
        prefix
    }

    fn key(
        application_id: &ApplicationId,
        grant_id: PermissionGrantId,
    ) -> Result<RecordKey, GrantRepositoryError> {
        let mut key = Self::prefix(application_id);
        key.extend_from_slice(format!("{:032x}", grant_id.as_u128()).as_bytes());
        RecordKey::new(key).map_err(map_storage_error)
    }

    fn ended_session_key(&self, session_id: &str) -> Result<RecordKey, GrantRepositoryError> {
        let mut key = ENDED_SESSION_PREFIX.to_vec();
        key.extend_from_slice(self.boot_id.as_bytes());
        key.push(b'/');
        key.extend_from_slice(session_id.as_bytes());
        RecordKey::new(key).map_err(map_storage_error)
    }

    fn decode_record(
        bytes: &[u8],
        application_id: &ApplicationId,
    ) -> Result<PermissionGrantRecord, GrantRepositoryError> {
        let record: PermissionGrantRecord =
            serde_json::from_slice(bytes).map_err(|_| GrantRepositoryError::CorruptRecord)?;
        if &record.application_id != application_id || !record.has_valid_metadata() {
            return Err(GrantRepositoryError::CorruptRecord);
        }
        Ok(record)
    }

    fn encode_record(record: &PermissionGrantRecord) -> Result<RecordValue, GrantRepositoryError> {
        if !record.has_valid_metadata() {
            return Err(GrantRepositoryError::CorruptRecord);
        }
        let bytes = serde_json::to_vec(record).map_err(|_| GrantRepositoryError::CorruptRecord)?;
        RecordValue::new(bytes, MAX_RECORD_BYTES).map_err(map_storage_error)
    }

    fn scan_application(
        &self,
        application_id: &ApplicationId,
    ) -> Result<Vec<aurea_storage::Record>, GrantRepositoryError> {
        let records = self
            .archive
            .scan_prefix(&Self::prefix(application_id), GRANT_SCAN_LIMIT)
            .map_err(map_storage_error)?;
        if records.len() > MAX_GRANTS as usize {
            return Err(GrantRepositoryError::Unavailable);
        }
        Ok(records)
    }

}

impl GrantRepository for StorageGrantRepository {
    fn list_for_application(
        &self,
        application_id: &ApplicationId,
    ) -> Result<Vec<PermissionGrantRecord>, GrantRepositoryError> {
        let _guard = self
            .transaction_lock
            .lock()
            .map_err(|_| GrantRepositoryError::Unavailable)?;
        let records = self.scan_application(application_id)?;
        let mut grants = Vec::with_capacity(records.len());
        for stored in records {
            let record = Self::decode_record(stored.value.as_bytes(), application_id)?;
            if Self::key(application_id, record.id)?.as_bytes() != stored.key.as_bytes() {
                return Err(GrantRepositoryError::CorruptRecord);
            }
            grants.push(record);
        }
        grants.sort_by_key(|record| (record.created_unix_seconds, record.id.as_u128()));
        Ok(grants)
    }

    fn list_all(&self) -> Result<Vec<PermissionGrantRecord>, GrantRepositoryError> {
        let _guard = self
            .transaction_lock
            .lock()
            .map_err(|_| GrantRepositoryError::Unavailable)?;
        let records = self
            .archive
            .scan_prefix(RECORD_PREFIX, GRANT_SCAN_LIMIT)
            .map_err(map_storage_error)?;
        if records.len() > MAX_GRANTS as usize {
            return Err(GrantRepositoryError::Unavailable);
        }
        let mut grants = Vec::with_capacity(records.len());
        for stored in records {
            let raw: PermissionGrantRecord = serde_json::from_slice(stored.value.as_bytes())
                .map_err(|_| GrantRepositoryError::CorruptRecord)?;
            let decoded = Self::decode_record(stored.value.as_bytes(), &raw.application_id)?;
            if Self::key(&decoded.application_id, decoded.id)?.as_bytes() != stored.key.as_bytes() {
                return Err(GrantRepositoryError::CorruptRecord);
            }
            grants.push(decoded);
        }
        grants.sort_by(|left, right| {
            left.application_id
                .as_str()
                .cmp(right.application_id.as_str())
                .then_with(|| left.created_unix_seconds.cmp(&right.created_unix_seconds))
                .then_with(|| left.id.as_u128().cmp(&right.id.as_u128()))
        });
        Ok(grants)
    }

    fn find_for_application(
        &self,
        application_id: &ApplicationId,
        grant_id: PermissionGrantId,
    ) -> Result<Option<PermissionGrantRecord>, GrantRepositoryError> {
        let _guard = self
            .transaction_lock
            .lock()
            .map_err(|_| GrantRepositoryError::Unavailable)?;
        let key = Self::key(application_id, grant_id)?;
        self.archive
            .get(&key)
            .map_err(map_storage_error)?
            .map(|value| {
                let record = Self::decode_record(value.as_bytes(), application_id)?;
                if record.id != grant_id {
                    return Err(GrantRepositoryError::CorruptRecord);
                }
                Ok(record)
            })
            .transpose()
    }

    fn store(
        &self,
        record: PermissionGrantRecord,
        issuing_session_id: &str,
    ) -> Result<(), GrantRepositoryError> {
        let _guard = self
            .transaction_lock
            .lock()
            .map_err(|_| GrantRepositoryError::Unavailable)?;
        if record.revoked_unix_seconds.is_some()
            || issuing_session_id.is_empty()
            || issuing_session_id.len() > 128
            || issuing_session_id.chars().any(char::is_control)
        {
            return Err(GrantRepositoryError::CorruptRecord);
        }
        let key = Self::key(&record.application_id, record.id)?;
        let value = Self::encode_record(&record)?;
        let mut transaction = self.archive.begin_write().map_err(map_storage_error)?;
        // Bind every grant issuance, including persistent grants, to the
        // authenticated session that initiated the request. The transaction
        // snapshot makes this check atomic with session-end tombstone commit.
        let ended_key = self.ended_session_key(issuing_session_id)?;
        if self.archive.get(&ended_key).map_err(map_storage_error)?.is_some() {
            transaction.rollback().map_err(map_storage_error)?;
            return Err(GrantRepositoryError::TransactionFailed);
        }
        if !transaction
            .insert(key, value)
            .map_err(map_storage_error)?
        {
            transaction.rollback().map_err(map_storage_error)?;
            return Err(GrantRepositoryError::TransactionFailed);
        }
        transaction.commit().map_err(map_storage_error)
    }

    fn revoke(
        &self,
        application_id: &ApplicationId,
        grant_id: PermissionGrantId,
        revoked_unix_seconds: u64,
    ) -> Result<bool, GrantRepositoryError> {
        let _guard = self
            .transaction_lock
            .lock()
            .map_err(|_| GrantRepositoryError::Unavailable)?;
        let key = Self::key(application_id, grant_id)?;
        let Some(value) = self.archive.get(&key).map_err(map_storage_error)? else {
            return Ok(false);
        };
        let mut record = Self::decode_record(value.as_bytes(), application_id)?;
        if record.id != grant_id {
            return Err(GrantRepositoryError::CorruptRecord);
        }
        if record.revoked_unix_seconds.is_some() {
            return Ok(false);
        }
        if revoked_unix_seconds < record.created_unix_seconds {
            return Err(GrantRepositoryError::CorruptRecord);
        }
        record.revoked_unix_seconds = Some(revoked_unix_seconds);
        let replacement = Self::encode_record(&record)?;
        let mut transaction = self.archive.begin_write().map_err(map_storage_error)?;
        if !transaction
            .compare_and_put(key, &value, replacement)
            .map_err(map_storage_error)?
        {
            transaction.rollback().map_err(map_storage_error)?;
            return Ok(false);
        }
        transaction.commit().map_err(map_storage_error)?;
        Ok(true)
    }

    fn remove_session_grants(
        &self,
        application_id: &ApplicationId,
        session_id: &str,
    ) -> Result<u64, GrantRepositoryError> {
        if session_id.is_empty()
            || session_id.len() > 128
            || session_id.chars().any(char::is_control)
        {
            return Err(GrantRepositoryError::CorruptRecord);
        }
        let _guard = self
            .transaction_lock
            .lock()
            .map_err(|_| GrantRepositoryError::Unavailable)?;
        // Capture the transaction snapshot before scanning. If another
        // process inserts a matching grant after this snapshot, commit will
        // detect the stale archive snapshot instead of silently missing it.
        let mut transaction = self.archive.begin_write().map_err(map_storage_error)?;
        let records = self
            .archive
            .scan_prefix(&Self::prefix(application_id), GRANT_SCAN_LIMIT)
            .map_err(map_storage_error)?;
        if records.len() > MAX_GRANTS as usize {
            return Err(GrantRepositoryError::Unavailable);
        }
        let mut removed = 0_u64;
        for stored in records {
            let record = Self::decode_record(stored.value.as_bytes(), application_id)?;
            if Self::key(application_id, record.id)?.as_bytes() != stored.key.as_bytes() {
                return Err(GrantRepositoryError::CorruptRecord);
            }
            if record.scope == PermissionScope::Session
                && record.session_id.as_deref() == Some(session_id)
            {
                transaction.delete(&stored.key).map_err(map_storage_error)?;
                removed = removed
                    .checked_add(1)
                    .ok_or(GrantRepositoryError::TransactionFailed)?;
            }
        }
        // Commit even when no records matched: the backend must validate
        // that the scan and transaction used the same archive snapshot.
        // Otherwise a concurrent insertion after an empty scan could escape
        // cleanup while this method incorrectly returned success.
        transaction.commit().map_err(map_storage_error)?;
        Ok(removed)
    }

    fn remove_all_session_grants(
        &self,
        session_id: &str,
    ) -> Result<u64, GrantRepositoryError> {
        if session_id.is_empty()
            || session_id.len() > 128
            || session_id.chars().any(char::is_control)
        {
            return Err(GrantRepositoryError::CorruptRecord);
        }
        let _guard = self
            .transaction_lock
            .lock()
            .map_err(|_| GrantRepositoryError::Unavailable)?;
        // Begin from a known archive snapshot before scanning. Any grant
        // inserted between the snapshot and the scan makes commit conflict,
        // so the caller can retry rather than leaving a session grant behind.
        let mut transaction = self.archive.begin_write().map_err(map_storage_error)?;
        let ended_key = self.ended_session_key(session_id)?;
        // A durable tombstone and grant deletion share one atomic commit.
        // Every grant store checks the issuing session against this marker.
        let _already_ended = !transaction
            .insert(
                ended_key,
                RecordValue::new(b"ended".to_vec(), MAX_RECORD_BYTES)
                    .map_err(map_storage_error)?,
            )
            .map_err(map_storage_error)?;
        let records = self
            .archive
            .scan_prefix(RECORD_PREFIX, GRANT_SCAN_LIMIT)
            .map_err(map_storage_error)?;
        if records.len() > MAX_GRANTS as usize {
            return Err(GrantRepositoryError::Unavailable);
        }
        let mut removed = 0_u64;
        for stored in records {
            let raw: PermissionGrantRecord = serde_json::from_slice(stored.value.as_bytes())
                .map_err(|_| GrantRepositoryError::CorruptRecord)?;
            let record = Self::decode_record(stored.value.as_bytes(), &raw.application_id)?;
            if Self::key(&record.application_id, record.id)?.as_bytes() != stored.key.as_bytes() {
                return Err(GrantRepositoryError::CorruptRecord);
            }
            if record.scope == PermissionScope::Session
                && record.session_id.as_deref() == Some(session_id)
            {
                transaction.delete(&stored.key).map_err(map_storage_error)?;
                removed = removed
                    .checked_add(1)
                    .ok_or(GrantRepositoryError::TransactionFailed)?;
            }
        }
        // Validate the snapshot even when no records matched. A concurrent
        // session-grant insertion must cause a conflict, not a false success.
        transaction.commit().map_err(map_storage_error)?;
        Ok(removed)
    }

    fn is_session_active(&self, session_id: &str) -> Result<bool, GrantRepositoryError> {
        if session_id.is_empty()
            || session_id.len() > 128
            || session_id.chars().any(char::is_control)
        {
            return Err(GrantRepositoryError::CorruptRecord);
        }
        let _guard = self
            .transaction_lock
            .lock()
            .map_err(|_| GrantRepositoryError::Unavailable)?;
        let key = self.ended_session_key(session_id)?;
        Ok(self.archive.get(&key).map_err(map_storage_error)?.is_none())
    }

    fn has_active_grant(
        &self,
        application_id: &ApplicationId,
        capability: ApplicationCapability,
        session_id: Option<&str>,
        now_unix_seconds: u64,
    ) -> Result<bool, GrantRepositoryError> {
        let _guard = self
            .transaction_lock
            .lock()
            .map_err(|_| GrantRepositoryError::Unavailable)?;
        let records = self
            .archive
            .scan_prefix(&Self::prefix(application_id), GRANT_SCAN_LIMIT)
            .map_err(map_storage_error)?;
        if records.len() > MAX_GRANTS as usize {
            return Err(GrantRepositoryError::Unavailable);
        }
        for stored in records {
            let record = Self::decode_record(stored.value.as_bytes(), application_id)?;
            if Self::key(application_id, record.id)?.as_bytes() != stored.key.as_bytes() {
                return Err(GrantRepositoryError::CorruptRecord);
            }
            if record.capability == capability
                && record.is_within_time_window(now_unix_seconds)
                && match record.scope {
                    PermissionScope::Persistent => true,
                    PermissionScope::Session => record.session_id.as_deref() == session_id,
                }
            {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

fn read_boot_id() -> Result<String, GrantRepositoryError> {
    let value = std::fs::read_to_string("/proc/sys/kernel/random/boot_id")
        .map_err(|_| GrantRepositoryError::Unavailable)?;
    let value = value.trim();
    let valid = value.len() == 36
        && value.bytes().enumerate().all(|(index, byte)| {
            if [8, 13, 18, 23].contains(&index) {
                byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        });
    if !valid {
        return Err(GrantRepositoryError::Unavailable);
    }
    Ok(value.to_ascii_lowercase())
}

fn map_storage_error(error: StorageError) -> GrantRepositoryError {
    match error {
        StorageError::PermissionDenied => GrantRepositoryError::PermissionDenied,
        StorageError::IntegrityFailure
        | StorageError::InvalidRecordKey
        | StorageError::RecordTooLarge { .. }
        | StorageError::ArchiveLimitExceeded
        | StorageError::UnsupportedSchemaVersion { .. }
        | StorageError::MigrationRequired { .. } => GrantRepositoryError::CorruptRecord,
        _ => GrantRepositoryError::Unavailable,
    }
}

/// System wall clock for broker-issued grant metadata.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemPermissionClock;

impl PermissionClock for SystemPermissionClock {
    fn now_unix_seconds(
        &self,
    ) -> Result<u64, aurea_desktop_api::application::PermissionBrokerError> {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .map_err(|_| aurea_desktop_api::application::PermissionBrokerError::PolicyUnavailable)
    }
}

/// Cryptographically random 128-bit grant identifier source.
#[derive(Debug, Default, Clone, Copy)]
pub struct RandomPermissionGrantIdGenerator;

impl GrantIdGenerator for RandomPermissionGrantIdGenerator {
    fn next_id(&self) -> Result<u128, aurea_desktop_api::application::PermissionBrokerError> {
        loop {
            let mut bytes = [0_u8; 16];
            getrandom::fill(&mut bytes).map_err(|_| {
                aurea_desktop_api::application::PermissionBrokerError::StorageUnavailable
            })?;
            let value = u128::from_be_bytes(bytes);
            if value != 0 {
                return Ok(value);
            }
        }
    }
}
