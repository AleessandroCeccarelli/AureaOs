// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Storage Infrastructure
// Copyright (C) 2026 Alessandro Ceccarelli

//! Backend-neutral persistence contracts for AureaOS system services.
//!
//! This crate deliberately contains no database engine, filesystem adapter,
//! FFI binding or application-specific data model. Concrete engines remain
//! private implementation details behind StorageBackend.

mod archive;
mod backend;
mod error;
mod policy;
mod record;
mod transaction;

pub use archive::{ArchiveConfig, ArchiveId, Durability};
pub use backend::{StorageArchive, StorageBackend};
pub use error::{StorageError, StorageResult};
pub use policy::StorageLimits;
pub use record::{Record, RecordKey, RecordValue};
pub use transaction::StorageWriteTransaction;
