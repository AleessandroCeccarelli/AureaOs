// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Storage Infrastructure
// Copyright (C) 2026 Alessandro Ceccarelli

//! Backend and archive access contracts; no engine-specific types escape.

use crate::{
    ArchiveConfig, ArchiveId, Record, RecordKey, RecordValue, StorageResult,
    StorageWriteTransaction,
};

pub trait StorageBackend: Send + Sync {
    fn open_archive(
        &self,
        id: &ArchiveId,
        config: ArchiveConfig,
    ) -> StorageResult<Box<dyn StorageArchive>>;
}

pub trait StorageArchive: Send + Sync {
    fn id(&self) -> &ArchiveId;
    fn get(&self, key: &RecordKey) -> StorageResult<Option<RecordValue>>;
    fn scan_prefix(&self, prefix: &[u8], limit: u32) -> StorageResult<Vec<Record>>;
    fn begin_write(&self) -> StorageResult<Box<dyn StorageWriteTransaction>>;
    fn verify_integrity(&self) -> StorageResult<()>;
    fn flush(&self) -> StorageResult<()>;
}
