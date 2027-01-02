// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Storage Infrastructure
// Copyright (C) 2026 Alessandro Ceccarelli

//! Atomic write transaction contract.

use crate::{RecordKey, RecordValue, StorageResult};

/// Pending mutations are applied atomically on commit; dropping an uncommitted
/// transaction must discard them. When the owning archive is configured with
/// `Durability::Durable`, a successful commit also means the committed state
/// has crossed the backend's durability barrier before this method returns.
/// A backend must return an error if it cannot establish that guarantee; it
/// must not report a successful durable commit while writes remain only buffered.
/// Implementations must evaluate `insert` and `compare_and_put` against the
/// transaction snapshot, and commit them atomically with all other mutations.
pub trait StorageWriteTransaction: Send {
    fn put(&mut self, key: RecordKey, value: RecordValue) -> StorageResult<()>;

    /// Inserts a record only when its key is absent in the transaction's
    /// snapshot. Returns false when the key already exists. The check and
    /// insertion must participate in the same atomic commit as other writes.
    fn insert(&mut self, key: RecordKey, value: RecordValue) -> StorageResult<bool>;

    /// Replaces a record only when its current transaction-snapshot value
    /// exactly matches the expected value. Returns false on mismatch or absence.
    /// The comparison and replacement are committed atomically.
    fn compare_and_put(
        &mut self,
        key: RecordKey,
        expected: &RecordValue,
        replacement: RecordValue,
    ) -> StorageResult<bool>;

    fn delete(&mut self, key: &RecordKey) -> StorageResult<()>;
    fn commit(self: Box<Self>) -> StorageResult<()>;
    fn rollback(self: Box<Self>) -> StorageResult<()>;
}
