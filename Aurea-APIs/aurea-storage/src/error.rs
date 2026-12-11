// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Storage Infrastructure
// Copyright (C) 2026 Alessandro Ceccarelli

//! Stable storage error taxonomy shared by services and backend adapters.

pub type StorageResult<T> = Result<T, StorageError>;

/// Backend-neutral failures. Engine-specific errors are mapped at the adapter
/// boundary and never leak into public service contracts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StorageError {
    InvalidArchiveId,
    InvalidRecordKey,
    InvalidConfiguration,
    ArchiveNotFound,
    ArchiveAlreadyExists,
    UnsupportedSchemaVersion { found: u32, supported: u32 },
    RecordNotFound,
    RecordTooLarge { maximum_bytes: u64 },
    ArchiveLimitExceeded,
    TransactionConflict,
    TransactionClosed,
    IntegrityFailure,
    RecoveryRequired,
    MigrationRequired { from: u32, to: u32 },
    PermissionDenied,
    BackendUnavailable,
    IoFailure,
}
