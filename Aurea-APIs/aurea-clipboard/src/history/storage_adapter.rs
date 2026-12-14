// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! Aurea Storage adapter for clipboard history.
//!
//! The adapter depends only on backend-neutral StorageArchive contracts. One
//! atomic transaction writes the metadata record and every MIME payload record.
//! Metadata scans never load payload bytes.

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering},
};

use aurea_desktop_api::clipboard::{
    ClipboardError, ClipboardHistoryEntry, ClipboardHistoryEntryId, ClipboardHistoryQuery,
    ClipboardMimeType,
};
use aurea_storage::{Durability, Record, RecordKey, RecordValue, StorageArchive, StorageError};

use super::store::{
    ClipboardHistoryStore, HistoryPersistenceMode, HistoryRecovery, HistoryRepresentation,
    NewHistoryEntry,
};

const META_PREFIX: &[u8] = b"ch/h/m/";
const PAYLOAD_PREFIX: &[u8] = b"ch/h/r/";
const RECORD_VERSION: u8 = 1;
const MAX_REPRESENTATIONS: usize = 3;
const MAX_METADATA_BYTES: usize = 16 * 1024;
const MAX_SCAN_RECORDS: u32 = 512;

/// Persistent history store bound to one user-private Aurea Storage archive.
///
/// The caller must open a distinct archive per user/session security domain
/// and configure its filesystem permissions in the Storage backend.
pub struct StorageClipboardHistoryStore {
    archive: Arc<dyn StorageArchive>,
    maximum_record_bytes: u64,
    next_id: AtomicU64,
    mutation: Mutex<()>,
}

impl StorageClipboardHistoryStore {
    pub fn new(
        archive: Arc<dyn StorageArchive>,
        maximum_record_bytes: u64,
        durability: Durability,
    ) -> Result<Self, ClipboardError> {
        if maximum_record_bytes == 0 {
            return Err(ClipboardError::InvalidOffer);
        }
        if durability != Durability::Durable {
            return Err(ClipboardError::ProviderUnavailable);
        }
        Ok(Self {
            archive,
            maximum_record_bytes,
            next_id: AtomicU64::new(1),
            mutation: Mutex::new(()),
        })
    }

    fn metadata_key(id: u64) -> Result<RecordKey, ClipboardError> {
        let mut bytes = META_PREFIX.to_vec();
        bytes.extend_from_slice(&id.to_be_bytes());
        RecordKey::new(bytes).map_err(map_storage_error)
    }

    fn payload_key(id: u64, index: usize) -> Result<RecordKey, ClipboardError> {
        let mut bytes = PAYLOAD_PREFIX.to_vec();
        bytes.extend_from_slice(&id.to_be_bytes());
        bytes.push(b'/');
        bytes.push(index as u8);
        RecordKey::new(bytes).map_err(map_storage_error)
    }

    fn metadata_records(&self) -> Result<Vec<Record>, ClipboardError> {
        self.archive
            .scan_prefix(META_PREFIX, MAX_SCAN_RECORDS)
            .map_err(map_storage_error)
    }

    fn delete_record_set(
        &self,
        transaction: &mut dyn aurea_storage::StorageWriteTransaction,
        id: u64,
        representation_count: usize,
    ) -> Result<(), ClipboardError> {
        transaction
            .delete(&Self::metadata_key(id)?)
            .map_err(map_storage_error)?;
        for index in 0..representation_count.min(MAX_REPRESENTATIONS) {
            transaction
                .delete(&Self::payload_key(id, index)?)
                .map_err(map_storage_error)?;
        }
        Ok(())
    }

    fn decode_metadata(&self, id: u64, bytes: &[u8]) -> Result<DecodedMetadata, ClipboardError> {
        decode_metadata(id, bytes)
    }
}

struct DecodedMetadata {
    entry: ClipboardHistoryEntry,
    representation_count: usize,
}

impl ClipboardHistoryStore for StorageClipboardHistoryStore {
    fn persistence_mode(&self) -> HistoryPersistenceMode {
        HistoryPersistenceMode::Durable
    }

    fn recover(&self) -> Result<HistoryRecovery, ClipboardError> {
        self.archive.verify_integrity().map_err(map_storage_error)?;
        let records = self.metadata_records()?;
        let mut recovered = 0_u64;
        let mut discarded = 0_u64;
        let mut maximum_id = 0_u64;
        let mut invalid_ids = Vec::new();

        for record in records {
            let Some(id) = metadata_id(record.key.as_bytes()) else {
                discarded = discarded.saturating_add(1);
                continue;
            };
            maximum_id = maximum_id.max(id);
            match self.decode_metadata(id, record.value.as_bytes()) {
                Ok(metadata) => {
                    let mut payload_total = 0_u64;
                    let mut complete = true;
                    for index in 0..metadata.representation_count {
                        let payload = Self::payload_key(id, index)
                            .and_then(|key| self.archive.get(&key).map_err(map_storage_error))?;
                        match payload {
                            Some(value) => {
                                let length = value.as_bytes().len() as u64;
                                payload_total = payload_total.saturating_add(length);
                                if length > self.maximum_record_bytes
                                    || payload_total > self.maximum_record_bytes
                                {
                                    complete = false;
                                    break;
                                }
                            }
                            None => {
                                complete = false;
                                break;
                            }
                        }
                    }
                    complete &= payload_total == metadata.entry.content_bytes;
                    if complete {
                        recovered = recovered.saturating_add(1);
                    } else {
                        invalid_ids.push((id, metadata.representation_count));
                        discarded = discarded.saturating_add(1);
                    }
                }
                Err(_) => {
                    invalid_ids.push((id, MAX_REPRESENTATIONS));
                    discarded = discarded.saturating_add(1);
                }
            }
        }

        if !invalid_ids.is_empty() {
            let mut transaction = self.archive.begin_write().map_err(map_storage_error)?;
            for (id, count) in invalid_ids {
                self.delete_record_set(transaction.as_mut(), id, count)?;
            }
            transaction.commit().map_err(map_storage_error)?;
        }
        self.next_id
            .store(maximum_id.saturating_add(1).max(1), Ordering::Release);
        Ok(HistoryRecovery {
            recovered_entries: recovered,
            discarded_entries: discarded,
        })
    }

    fn insert(&self, entry: NewHistoryEntry) -> Result<ClipboardHistoryEntryId, ClipboardError> {
        let _guard = self
            .mutation
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if entry.representations.is_empty() || entry.representations.len() > MAX_REPRESENTATIONS {
            return Err(ClipboardError::InvalidOffer);
        }

        let id = self
            .next_id
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |current| {
                current.checked_add(1)
            })
            .map_err(|_| ClipboardError::TransportFailure)?;
        let total_bytes =
            entry
                .representations
                .iter()
                .try_fold(0_u64, |total, representation| {
                    total
                        .checked_add(representation.payload.len() as u64)
                        .filter(|value| *value <= self.maximum_record_bytes)
                        .ok_or(ClipboardError::TransferTooLarge)
                })?;

        let metadata = encode_metadata(
            entry.created_at_unix_millis,
            total_bytes,
            &entry.representations,
            entry.text_preview.as_deref(),
        )?;
        let metadata_value =
            RecordValue::new(metadata, MAX_METADATA_BYTES as u64).map_err(map_storage_error)?;

        let mut transaction = self.archive.begin_write().map_err(map_storage_error)?;
        transaction
            .put(Self::metadata_key(id)?, metadata_value)
            .map_err(map_storage_error)?;
        for (index, representation) in entry.representations.into_iter().enumerate() {
            let value = RecordValue::new(representation.payload, self.maximum_record_bytes)
                .map_err(map_storage_error)?;
            transaction
                .put(Self::payload_key(id, index)?, value)
                .map_err(map_storage_error)?;
        }
        transaction.commit().map_err(map_storage_error)?;
        Ok(ClipboardHistoryEntryId::from_service(id))
    }

    fn list(
        &self,
        query: ClipboardHistoryQuery,
    ) -> Result<Vec<ClipboardHistoryEntry>, ClipboardError> {
        let mut entries = self
            .metadata_records()?
            .into_iter()
            .filter_map(|record| {
                let id = metadata_id(record.key.as_bytes())?;
                self.decode_metadata(id, record.value.as_bytes())
                    .ok()
                    .map(|decoded| decoded.entry)
            })
            .filter(|entry| {
                query
                    .before
                    .is_none_or(|before| entry.id.value() < before.value())
            })
            .collect::<Vec<_>>();
        // IDs are monotonic within the archive and therefore provide a
        // stable pagination order even if the wall clock moves backwards.
        entries.sort_by_key(|entry| std::cmp::Reverse(entry.id.value()));
        entries.truncate(usize::from(query.limit.clamp(1, 100)));
        Ok(entries)
    }

    fn read(
        &self,
        entry: ClipboardHistoryEntryId,
        mime_type: &ClipboardMimeType,
        maximum_bytes: u64,
    ) -> Result<Vec<u8>, ClipboardError> {
        let metadata_key = Self::metadata_key(entry.value())?;
        let metadata = self
            .archive
            .get(&metadata_key)
            .map_err(map_storage_error)?
            .ok_or(ClipboardError::ProviderUnavailable)?;
        let decoded = self.decode_metadata(entry.value(), metadata.as_bytes())?;
        let index = decoded
            .entry
            .mime_types
            .iter()
            .position(|mime| mime == mime_type)
            .ok_or(ClipboardError::UnsupportedMimeType)?;
        let key = Self::payload_key(entry.value(), index)?;
        let value = self
            .archive
            .get(&key)
            .map_err(map_storage_error)?
            .ok_or(ClipboardError::ProviderUnavailable)?;
        if value.as_bytes().len() as u64 > maximum_bytes {
            return Err(ClipboardError::TransferTooLarge);
        }
        Ok(value.into_bytes())
    }

    fn delete_expired(&self, cutoff_unix_millis: u64) -> Result<u64, ClipboardError> {
        self.delete_matching(|entry| entry.created_at_unix_millis < cutoff_unix_millis)
    }

    fn enforce_entry_limit(&self, maximum_entries: u16) -> Result<u64, ClipboardError> {
        let mut entries = self.decoded_records()?;
        entries.sort_by_key(|(id, _)| std::cmp::Reverse(*id));
        let remove = entries
            .into_iter()
            .skip(usize::from(maximum_entries))
            .map(|(id, decoded)| (id, decoded.representation_count))
            .collect::<Vec<_>>();
        self.delete_ids(remove)
    }

    fn clear(&self) -> Result<(), ClipboardError> {
        let entries = self
            .decoded_records()?
            .into_iter()
            .map(|(id, decoded)| (id, decoded.representation_count))
            .collect::<Vec<_>>();
        self.delete_ids(entries).map(|_| ())
    }
}

impl StorageClipboardHistoryStore {
    fn decoded_records(&self) -> Result<Vec<(u64, DecodedMetadata)>, ClipboardError> {
        self.metadata_records()?
            .into_iter()
            .map(|record| {
                let id =
                    metadata_id(record.key.as_bytes()).ok_or(ClipboardError::TransportFailure)?;
                Ok((id, self.decode_metadata(id, record.value.as_bytes())?))
            })
            .collect()
    }

    fn delete_matching(
        &self,
        predicate: impl Fn(&ClipboardHistoryEntry) -> bool,
    ) -> Result<u64, ClipboardError> {
        let remove = self
            .decoded_records()?
            .into_iter()
            .filter(|(_, decoded)| predicate(&decoded.entry))
            .map(|(id, decoded)| (id, decoded.representation_count))
            .collect::<Vec<_>>();
        self.delete_ids(remove)
    }

    fn delete_ids(&self, ids: Vec<(u64, usize)>) -> Result<u64, ClipboardError> {
        if ids.is_empty() {
            return Ok(0);
        }
        let _guard = self
            .mutation
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut transaction = self.archive.begin_write().map_err(map_storage_error)?;
        for (id, count) in &ids {
            self.delete_record_set(transaction.as_mut(), *id, *count)?;
        }
        transaction.commit().map_err(map_storage_error)?;
        Ok(ids.len() as u64)
    }
}

fn metadata_id(key: &[u8]) -> Option<u64> {
    let suffix = key.strip_prefix(META_PREFIX)?;
    if suffix.len() != 8 {
        return None;
    }
    let bytes: [u8; 8] = suffix.try_into().ok()?;
    Some(u64::from_be_bytes(bytes))
}

fn encode_metadata(
    created_at: u64,
    total_bytes: u64,
    representations: &[HistoryRepresentation],
    preview: Option<&str>,
) -> Result<Vec<u8>, ClipboardError> {
    if representations.is_empty() || representations.len() > MAX_REPRESENTATIONS {
        return Err(ClipboardError::InvalidOffer);
    }
    let preview = preview.unwrap_or("").as_bytes();
    if preview.len() > 2048 {
        return Err(ClipboardError::InvalidOffer);
    }
    let mut output = Vec::with_capacity(32 + preview.len() + representations.len() * 64);
    output.push(RECORD_VERSION);
    output.extend_from_slice(&created_at.to_be_bytes());
    output.extend_from_slice(&total_bytes.to_be_bytes());
    output.push(representations.len() as u8);
    output.extend_from_slice(&(preview.len() as u16).to_be_bytes());
    output.extend_from_slice(preview);
    for representation in representations {
        let mime = representation.mime_type.as_str().as_bytes();
        if mime.is_empty() || mime.len() > u16::MAX as usize {
            return Err(ClipboardError::InvalidMimeType);
        }
        output.extend_from_slice(&(mime.len() as u16).to_be_bytes());
        output.extend_from_slice(mime);
    }
    if output.len() > MAX_METADATA_BYTES {
        return Err(ClipboardError::TransferTooLarge);
    }
    Ok(output)
}

fn decode_metadata(id: u64, bytes: &[u8]) -> Result<DecodedMetadata, ClipboardError> {
    let mut cursor = 0_usize;
    let version = take(bytes, &mut cursor, 1)?[0];
    if version != RECORD_VERSION {
        return Err(ClipboardError::TransportFailure);
    }
    let created_at_unix_millis = u64::from_be_bytes(
        take(bytes, &mut cursor, 8)?
            .try_into()
            .map_err(|_| ClipboardError::TransportFailure)?,
    );
    let content_bytes = u64::from_be_bytes(
        take(bytes, &mut cursor, 8)?
            .try_into()
            .map_err(|_| ClipboardError::TransportFailure)?,
    );
    let count = usize::from(take(bytes, &mut cursor, 1)?[0]);
    if count == 0 || count > MAX_REPRESENTATIONS {
        return Err(ClipboardError::TransportFailure);
    }
    let preview_len = usize::from(u16::from_be_bytes(
        take(bytes, &mut cursor, 2)?
            .try_into()
            .map_err(|_| ClipboardError::TransportFailure)?,
    ));
    let preview_bytes = take(bytes, &mut cursor, preview_len)?;
    let text_preview = if preview_bytes.is_empty() {
        None
    } else {
        Some(
            std::str::from_utf8(preview_bytes)
                .map_err(|_| ClipboardError::TransportFailure)?
                .to_owned(),
        )
    };
    let mut mime_types = Vec::with_capacity(count);
    for _ in 0..count {
        let length = usize::from(u16::from_be_bytes(
            take(bytes, &mut cursor, 2)?
                .try_into()
                .map_err(|_| ClipboardError::TransportFailure)?,
        ));
        let mime = std::str::from_utf8(take(bytes, &mut cursor, length)?)
            .map_err(|_| ClipboardError::InvalidMimeType)?;
        let mime = ClipboardMimeType::new(mime.to_owned())?;
        if mime_types.contains(&mime) {
            return Err(ClipboardError::DuplicateMimeType);
        }
        mime_types.push(mime);
    }
    if cursor != bytes.len() {
        return Err(ClipboardError::TransportFailure);
    }
    Ok(DecodedMetadata {
        entry: ClipboardHistoryEntry {
            id: ClipboardHistoryEntryId::from_service(id),
            created_at_unix_millis,
            mime_types,
            content_bytes,
            text_preview,
        },
        representation_count: count,
    })
}

fn take<'a>(
    bytes: &'a [u8],
    cursor: &mut usize,
    length: usize,
) -> Result<&'a [u8], ClipboardError> {
    let end = cursor
        .checked_add(length)
        .ok_or(ClipboardError::TransportFailure)?;
    let value = bytes
        .get(*cursor..end)
        .ok_or(ClipboardError::TransportFailure)?;
    *cursor = end;
    Ok(value)
}

fn map_storage_error(error: StorageError) -> ClipboardError {
    match error {
        StorageError::PermissionDenied => ClipboardError::PermissionDenied,
        StorageError::BackendUnavailable | StorageError::ArchiveNotFound => {
            ClipboardError::ProviderUnavailable
        }
        _ => ClipboardError::TransportFailure,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata_round_trips_without_payload_bytes() {
        let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();
        let representations = vec![HistoryRepresentation {
            mime_type: mime.clone(),
            payload: b"private clipboard payload".to_vec(),
        }];
        let encoded = encode_metadata(1234, 25, &representations, Some("preview")).unwrap();
        let decoded = decode_metadata(42, &encoded).unwrap();

        assert_eq!(decoded.entry.id.value(), 42);
        assert_eq!(decoded.entry.created_at_unix_millis, 1234);
        assert_eq!(decoded.entry.content_bytes, 25);
        assert_eq!(decoded.entry.mime_types, vec![mime]);
        assert_eq!(decoded.entry.text_preview.as_deref(), Some("preview"));
        assert_eq!(decoded.representation_count, 1);
        assert!(
            !encoded
                .windows(b"private clipboard payload".len())
                .any(|window| window == b"private clipboard payload")
        );
    }

    #[test]
    fn metadata_decoder_rejects_truncation_and_invalid_mime_types() {
        assert!(matches!(
            decode_metadata(1, &[RECORD_VERSION]),
            Err(ClipboardError::TransportFailure)
        ));
        let mut encoded = vec![RECORD_VERSION];
        encoded.extend_from_slice(&1_u64.to_be_bytes());
        encoded.extend_from_slice(&1_u64.to_be_bytes());
        encoded.push(1);
        encoded.extend_from_slice(&0_u16.to_be_bytes());
        encoded.extend_from_slice(&1_u16.to_be_bytes());
        encoded.extend_from_slice(b" ");
        assert!(matches!(
            decode_metadata(1, &encoded),
            Err(ClipboardError::InvalidMimeType)
        ));
    }
}
