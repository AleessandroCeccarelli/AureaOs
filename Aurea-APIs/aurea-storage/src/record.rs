// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Storage Infrastructure
// Copyright (C) 2026 Alessandro Ceccarelli

//! Opaque record primitives; domain serialization remains service-owned.

use crate::{StorageError, StorageResult};

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RecordKey(Vec<u8>);

impl RecordKey {
    pub fn new(bytes: impl Into<Vec<u8>>) -> StorageResult<Self> {
        let bytes = bytes.into();
        if bytes.is_empty() || bytes.len() > 1024 {
            return Err(StorageError::InvalidRecordKey);
        }
        Ok(Self(bytes))
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordValue(Vec<u8>);

impl RecordValue {
    pub fn new(bytes: impl Into<Vec<u8>>, maximum_bytes: u64) -> StorageResult<Self> {
        let bytes = bytes.into();
        if bytes.len() as u64 > maximum_bytes {
            return Err(StorageError::RecordTooLarge { maximum_bytes });
        }
        Ok(Self(bytes))
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub key: RecordKey,
    pub value: RecordValue,
}
