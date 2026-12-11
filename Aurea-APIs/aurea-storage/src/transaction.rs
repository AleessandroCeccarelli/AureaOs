// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Storage Infrastructure
// Copyright (C) 2026 Alessandro Ceccarelli

//! Atomic write transaction contract.

use crate::{RecordKey, RecordValue, StorageResult};

/// Pending mutations are applied atomically on commit; dropping an uncommitted
/// transaction must discard them.
pub trait StorageWriteTransaction: Send {
    fn put(&mut self, key: RecordKey, value: RecordValue) -> StorageResult<()>;
    fn delete(&mut self, key: &RecordKey) -> StorageResult<()>;
    fn commit(self: Box<Self>) -> StorageResult<()>;
    fn rollback(self: Box<Self>) -> StorageResult<()>;
}
