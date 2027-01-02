// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Local Storage Implementation
// Copyright (C) 2026 Alessandro Ceccarelli

//! Crash-conscious, transactional filesystem storage backend.
//!
//! The archive format is deliberately small and self-contained. Writes use a
//! checksummed snapshot, a same-directory temporary file and atomic rename.
//! The archive lock serializes processes; transactions additionally detect
//! stale snapshots before committing.

use aurea_storage::{
    ArchiveConfig, ArchiveId, Durability, Record, RecordKey, RecordValue, StorageArchive,
    StorageBackend, StorageError, StorageLimits, StorageResult, StorageWriteTransaction,
};
use nix::fcntl::{Flock, FlockArg};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

const MAGIC: &[u8; 4] = b"AUSL";
const FORMAT_VERSION: u32 = 1;
const HEADER_BYTES: u64 = 16;
const DIGEST_BYTES: usize = 32;
const MAX_KEY_BYTES: usize = 1024;
static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(1);

/// Filesystem-backed implementation of `StorageBackend`.
pub struct LocalStorageBackend {
    root: PathBuf,
}

impl LocalStorageBackend {
    /// Opens or creates a private storage root.
    ///
    /// The root must not be accessible to group or other users. This prevents
    /// untrusted users from replacing archive directories or lock files.
    pub fn new(root: impl AsRef<Path>) -> StorageResult<Self> {
        fs::create_dir_all(root.as_ref()).map_err(map_io)?;
        let metadata = fs::symlink_metadata(root.as_ref()).map_err(map_io)?;
        if !metadata.is_dir() || metadata.file_type().is_symlink() {
            return Err(StorageError::PermissionDenied);
        }
        fs::set_permissions(root.as_ref(), fs::Permissions::from_mode(0o700)).map_err(map_io)?;
        let metadata = fs::symlink_metadata(root.as_ref()).map_err(map_io)?;
        if !metadata.is_dir()
            || metadata.file_type().is_symlink()
            || metadata.permissions().mode() & 0o077 != 0
        {
            return Err(StorageError::PermissionDenied);
        }
        let root = fs::canonicalize(root).map_err(map_io)?;
        Ok(Self { root })
    }
}

impl StorageBackend for LocalStorageBackend {
    fn open_archive(
        &self,
        id: &ArchiveId,
        config: ArchiveConfig,
    ) -> StorageResult<Box<dyn StorageArchive>> {
        config.validate()?;
        if config.limits.maximum_archive_bytes < HEADER_BYTES + DIGEST_BYTES as u64 {
            return Err(StorageError::InvalidConfiguration);
        }

        let directory = self.root.join(id.as_str());
        match fs::create_dir(&directory) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(map_io(error)),
        }

        let metadata = fs::symlink_metadata(&directory).map_err(map_io)?;
        if !metadata.is_dir() || metadata.file_type().is_symlink() {
            return Err(StorageError::PermissionDenied);
        }
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o700)).map_err(map_io)?;
        let metadata = fs::symlink_metadata(&directory).map_err(map_io)?;
        if !metadata.is_dir()
            || metadata.file_type().is_symlink()
            || metadata.permissions().mode() & 0o077 != 0
        {
            return Err(StorageError::PermissionDenied);
        }

        let archive = LocalArchive {
            id: id.clone(),
            directory,
            config,
        };

        let _lock = archive.lock()?;
        match fs::symlink_metadata(archive.snapshot_path()) {
            Ok(metadata) => {
                if !metadata.is_file() || metadata.file_type().is_symlink() {
                    return Err(StorageError::PermissionDenied);
                }
                archive.load_snapshot()?;
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                archive.write_snapshot(&BTreeMap::new())?;
            }
            Err(error) => return Err(map_io(error)),
        }

        Ok(Box::new(archive))
    }
}

struct LocalArchive {
    id: ArchiveId,
    directory: PathBuf,
    config: ArchiveConfig,
}

impl LocalArchive {
    fn snapshot_path(&self) -> PathBuf {
        self.directory.join("archive.bin")
    }

    fn lock_path(&self) -> PathBuf {
        self.directory.join("archive.lock")
    }

    fn lock(&self) -> StorageResult<Flock<File>> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
            .open(self.lock_path())
            .map_err(map_io)?;

        let metadata = file.metadata().map_err(map_io)?;
        if !metadata.is_file() || metadata.nlink() != 1 {
            return Err(StorageError::PermissionDenied);
        }

        Flock::lock(file, FlockArg::LockExclusive).map_err(|(_, error)| map_errno(error))
    }

    fn load_snapshot(&self) -> StorageResult<BTreeMap<Vec<u8>, Vec<u8>>> {
        let mut file = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
            .open(self.snapshot_path())
            .map_err(map_io)?;

        let metadata = file.metadata().map_err(map_io)?;
        if !metadata.is_file() || metadata.nlink() != 1 {
            return Err(StorageError::PermissionDenied);
        }
        if metadata.len() > self.config.limits.maximum_archive_bytes {
            return Err(StorageError::ArchiveLimitExceeded);
        }

        let capacity =
            usize::try_from(metadata.len()).map_err(|_| StorageError::ArchiveLimitExceeded)?;
        let mut bytes = Vec::with_capacity(capacity);
        file.read_to_end(&mut bytes).map_err(map_io)?;
        if bytes.len() as u64 > self.config.limits.maximum_archive_bytes {
            return Err(StorageError::ArchiveLimitExceeded);
        }

        decode_snapshot(&bytes, self.config.schema_version, self.config.limits)
    }

    fn write_snapshot(&self, records: &BTreeMap<Vec<u8>, Vec<u8>>) -> StorageResult<()> {
        let bytes = encode_snapshot(records, self.config.schema_version, self.config.limits)?;

        let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let temporary =
            self.directory
                .join(format!(".archive-{}-{}.tmp", std::process::id(), sequence));

        let result = (|| {
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
                .open(&temporary)
                .map_err(map_io)?;

            file.write_all(&bytes).map_err(map_io)?;
            if self.config.durability == Durability::Durable {
                file.sync_all().map_err(map_io)?;
            }
            drop(file);

            fs::rename(&temporary, self.snapshot_path()).map_err(map_io)?;

            if self.config.durability == Durability::Durable {
                File::open(&self.directory)
                    .and_then(|directory| directory.sync_all())
                    .map_err(|_| StorageError::RecoveryRequired)?;
            }
            Ok(())
        })();

        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        result
    }
}

impl StorageArchive for LocalArchive {
    fn id(&self) -> &ArchiveId {
        &self.id
    }

    fn get(&self, key: &RecordKey) -> StorageResult<Option<RecordValue>> {
        let _lock = self.lock()?;
        let records = self.load_snapshot()?;
        records
            .get(key.as_bytes())
            .map(|value| RecordValue::new(value.clone(), self.config.limits.maximum_record_bytes))
            .transpose()
    }

    fn scan_prefix(&self, prefix: &[u8], limit: u32) -> StorageResult<Vec<Record>> {
        if limit == 0 {
            return Ok(Vec::new());
        }

        let _lock = self.lock()?;
        let records = self.load_snapshot()?;
        records
            .iter()
            .filter(|(key, _)| key.starts_with(prefix))
            .take(limit.min(self.config.limits.maximum_scan_records) as usize)
            .map(|(key, value)| {
                Ok(Record {
                    key: RecordKey::new(key.clone())?,
                    value: RecordValue::new(
                        value.clone(),
                        self.config.limits.maximum_record_bytes,
                    )?,
                })
            })
            .collect()
    }

    fn begin_write(&self) -> StorageResult<Box<dyn StorageWriteTransaction>> {
        let _lock = self.lock()?;
        let records = self.load_snapshot()?;
        Ok(Box::new(LocalTransaction {
            directory: self.directory.clone(),
            id: self.id.clone(),
            config: self.config,
            original: records.clone(),
            pending: records,
        }))
    }

    fn verify_integrity(&self) -> StorageResult<()> {
        let _lock = self.lock()?;
        self.load_snapshot().map(|_| ())
    }

    fn flush(&self) -> StorageResult<()> {
        let _lock = self.lock()?;
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
            .open(self.snapshot_path())
            .map_err(map_io)?;
        let metadata = file.metadata().map_err(map_io)?;
        if !metadata.is_file() || metadata.nlink() != 1 {
            return Err(StorageError::PermissionDenied);
        }
        file.sync_all().map_err(map_io)?;
        File::open(&self.directory)
            .and_then(|directory| directory.sync_all())
            .map_err(map_io)
    }
}

struct LocalTransaction {
    directory: PathBuf,
    id: ArchiveId,
    config: ArchiveConfig,
    original: BTreeMap<Vec<u8>, Vec<u8>>,
    pending: BTreeMap<Vec<u8>, Vec<u8>>,
}

impl StorageWriteTransaction for LocalTransaction {
    fn put(&mut self, key: RecordKey, value: RecordValue) -> StorageResult<()> {
        if key.as_bytes().is_empty() || key.as_bytes().len() > MAX_KEY_BYTES {
            return Err(StorageError::InvalidRecordKey);
        }
        if value.as_bytes().len() as u64 > self.config.limits.maximum_record_bytes {
            return Err(StorageError::RecordTooLarge {
                maximum_bytes: self.config.limits.maximum_record_bytes,
            });
        }

        let key = key.as_bytes().to_vec();
        let value = value.as_bytes().to_vec();
        let previous = self.pending.insert(key.clone(), value);
        if let Err(error) = validate_archive_size(&self.pending, self.config.limits) {
            match previous {
                Some(previous) => {
                    self.pending.insert(key, previous);
                }
                None => {
                    self.pending.remove(&key);
                }
            }
            return Err(error);
        }
        Ok(())
    }

    fn insert(&mut self, key: RecordKey, value: RecordValue) -> StorageResult<bool> {
        if self.pending.contains_key(key.as_bytes()) {
            return Ok(false);
        }
        self.put(key, value)?;
        Ok(true)
    }

    fn compare_and_put(
        &mut self,
        key: RecordKey,
        expected: &RecordValue,
        replacement: RecordValue,
    ) -> StorageResult<bool> {
        if self.pending.get(key.as_bytes()).map(Vec::as_slice) != Some(expected.as_bytes()) {
            return Ok(false);
        }
        self.put(key, replacement)?;
        Ok(true)
    }

    fn delete(&mut self, key: &RecordKey) -> StorageResult<()> {
        self.pending.remove(key.as_bytes());
        Ok(())
    }

    fn commit(self: Box<Self>) -> StorageResult<()> {
        let transaction = *self;
        let archive = LocalArchive {
            id: transaction.id,
            directory: transaction.directory,
            config: transaction.config,
        };
        let _lock = archive.lock()?;
        let current = archive.load_snapshot()?;
        if current != transaction.original {
            return Err(StorageError::TransactionConflict);
        }
        archive.write_snapshot(&transaction.pending)
    }

    fn rollback(self: Box<Self>) -> StorageResult<()> {
        Ok(())
    }
}

fn encode_snapshot(
    records: &BTreeMap<Vec<u8>, Vec<u8>>,
    schema_version: u32,
    limits: StorageLimits,
) -> StorageResult<Vec<u8>> {
    validate_archive_size(records, limits)?;
    let count = u32::try_from(records.len()).map_err(|_| StorageError::ArchiveLimitExceeded)?;

    let mut bytes = Vec::new();
    bytes.extend_from_slice(MAGIC);
    bytes.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    bytes.extend_from_slice(&schema_version.to_le_bytes());
    bytes.extend_from_slice(&count.to_le_bytes());

    for (key, value) in records {
        let key_length = u32::try_from(key.len()).map_err(|_| StorageError::InvalidRecordKey)?;
        let value_length =
            u64::try_from(value.len()).map_err(|_| StorageError::RecordTooLarge {
                maximum_bytes: limits.maximum_record_bytes,
            })?;
        bytes.extend_from_slice(&key_length.to_le_bytes());
        bytes.extend_from_slice(&value_length.to_le_bytes());
        bytes.extend_from_slice(key);
        bytes.extend_from_slice(value);
    }

    let digest = Sha256::digest(&bytes);
    bytes.extend_from_slice(&digest);
    if bytes.len() as u64 > limits.maximum_archive_bytes {
        return Err(StorageError::ArchiveLimitExceeded);
    }
    Ok(bytes)
}

fn decode_snapshot(
    bytes: &[u8],
    expected_schema: u32,
    limits: StorageLimits,
) -> StorageResult<BTreeMap<Vec<u8>, Vec<u8>>> {
    let minimum_size = HEADER_BYTES as usize + DIGEST_BYTES;
    if bytes.len() < minimum_size {
        return Err(StorageError::IntegrityFailure);
    }

    let content_length = bytes.len() - DIGEST_BYTES;
    let (content, stored_digest) = bytes.split_at(content_length);
    let actual_digest = Sha256::digest(content);
    if actual_digest.as_slice() != stored_digest {
        return Err(StorageError::IntegrityFailure);
    }
    if content.len() < HEADER_BYTES as usize || &content[..4] != MAGIC {
        return Err(StorageError::IntegrityFailure);
    }

    let format_version = read_u32(content, 4)?;
    if format_version != FORMAT_VERSION {
        return Err(StorageError::IntegrityFailure);
    }
    let schema_version = read_u32(content, 8)?;
    if schema_version != expected_schema {
        return Err(StorageError::UnsupportedSchemaVersion {
            found: schema_version,
            supported: expected_schema,
        });
    }

    let count = read_u32(content, 12)? as usize;
    let payload_length = content.len() - HEADER_BYTES as usize;
    if count > payload_length / 13 {
        return Err(StorageError::IntegrityFailure);
    }

    let mut offset = HEADER_BYTES as usize;
    let mut records = BTreeMap::new();
    for _ in 0..count {
        let key_length = read_u32(content, offset)? as usize;
        offset = offset
            .checked_add(4)
            .ok_or(StorageError::IntegrityFailure)?;
        let value_length = read_u64(content, offset)?;
        offset = offset
            .checked_add(8)
            .ok_or(StorageError::IntegrityFailure)?;

        if key_length == 0
            || key_length > MAX_KEY_BYTES
            || value_length > limits.maximum_record_bytes
        {
            return Err(StorageError::IntegrityFailure);
        }
        let value_length =
            usize::try_from(value_length).map_err(|_| StorageError::IntegrityFailure)?;
        let key_end = offset
            .checked_add(key_length)
            .ok_or(StorageError::IntegrityFailure)?;
        let value_end = key_end
            .checked_add(value_length)
            .ok_or(StorageError::IntegrityFailure)?;
        if value_end > content.len() {
            return Err(StorageError::IntegrityFailure);
        }

        let key = content[offset..key_end].to_vec();
        let value = content[key_end..value_end].to_vec();
        if records.insert(key, value).is_some() {
            return Err(StorageError::IntegrityFailure);
        }
        offset = value_end;
    }

    if offset != content.len() {
        return Err(StorageError::IntegrityFailure);
    }
    validate_archive_size(&records, limits)?;
    Ok(records)
}

fn validate_archive_size(
    records: &BTreeMap<Vec<u8>, Vec<u8>>,
    limits: StorageLimits,
) -> StorageResult<()> {
    let mut total = HEADER_BYTES + DIGEST_BYTES as u64;
    for (key, value) in records {
        if key.is_empty() || key.len() > MAX_KEY_BYTES {
            return Err(StorageError::InvalidRecordKey);
        }
        if value.len() as u64 > limits.maximum_record_bytes {
            return Err(StorageError::RecordTooLarge {
                maximum_bytes: limits.maximum_record_bytes,
            });
        }
        total = total
            .checked_add(12)
            .and_then(|size| size.checked_add(key.len() as u64))
            .and_then(|size| size.checked_add(value.len() as u64))
            .ok_or(StorageError::ArchiveLimitExceeded)?;
    }
    if total > limits.maximum_archive_bytes {
        return Err(StorageError::ArchiveLimitExceeded);
    }
    Ok(())
}

fn read_u32(bytes: &[u8], offset: usize) -> StorageResult<u32> {
    let end = offset
        .checked_add(4)
        .ok_or(StorageError::IntegrityFailure)?;
    let slice = bytes
        .get(offset..end)
        .ok_or(StorageError::IntegrityFailure)?;
    Ok(u32::from_le_bytes(
        slice
            .try_into()
            .map_err(|_| StorageError::IntegrityFailure)?,
    ))
}

fn read_u64(bytes: &[u8], offset: usize) -> StorageResult<u64> {
    let end = offset
        .checked_add(8)
        .ok_or(StorageError::IntegrityFailure)?;
    let slice = bytes
        .get(offset..end)
        .ok_or(StorageError::IntegrityFailure)?;
    Ok(u64::from_le_bytes(
        slice
            .try_into()
            .map_err(|_| StorageError::IntegrityFailure)?,
    ))
}

fn map_errno(error: nix::errno::Errno) -> StorageError {
    match error {
        nix::errno::Errno::EACCES | nix::errno::Errno::EPERM => StorageError::PermissionDenied,
        nix::errno::Errno::EWOULDBLOCK => StorageError::TransactionConflict,
        _ => StorageError::IoFailure,
    }
}

fn map_io(error: std::io::Error) -> StorageError {
    match error.kind() {
        std::io::ErrorKind::PermissionDenied => StorageError::PermissionDenied,
        std::io::ErrorKind::NotFound => StorageError::ArchiveNotFound,
        std::io::ErrorKind::WouldBlock => StorageError::TransactionConflict,
        _ => StorageError::IoFailure,
    }
}
