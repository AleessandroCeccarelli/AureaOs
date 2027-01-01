// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Durable owner for per-monitor preferences, backed by Aurea Storage.

use std::collections::BTreeMap;

use aurea_storage::{
    ArchiveConfig, ArchiveId, Durability, RecordKey, RecordValue, StorageArchive, StorageBackend,
    StorageLimits,
};

use super::{
    DisplayMonitorPreference, DisplayPersistentLayout, DisplayPhysicalUnitKey,
    DisplayPreferencesError, DisplayPreferencesSnapshot,
    codec::{self, KEY_PREFIX, MAX_RECORD_BYTES},
    layout_codec,
};

const ARCHIVE_ID: &str = "aurea-display-preferences";
const SCHEMA_VERSION: u32 = 1;
const MAX_ARCHIVE_BYTES: u64 = 4 * 1024 * 1024;
const MAX_SCAN_RECORDS: u32 = 256;

/// Owns durable per-monitor preferences. It never stores runtime Display/DRM IDs.
pub struct DisplayPreferencesManager {
    archive: Box<dyn StorageArchive>,
    monitors: BTreeMap<DisplayPhysicalUnitKey, DisplayMonitorPreference>,
    layout: DisplayPersistentLayout,
}

impl DisplayPreferencesManager {
    /// Opens the Display archive and rejects malformed records rather than
    /// silently discarding user preferences.
    pub fn open(backend: &dyn StorageBackend) -> Result<Self, DisplayPreferencesError> {
        let archive_id = ArchiveId::new(ARCHIVE_ID)?;
        let config = ArchiveConfig {
            schema_version: SCHEMA_VERSION,
            durability: Durability::Durable,
            limits: StorageLimits {
                maximum_record_bytes: layout_codec::MAX_BYTES,
                maximum_archive_bytes: MAX_ARCHIVE_BYTES,
                maximum_scan_records: MAX_SCAN_RECORDS,
            },
        };
        let archive = backend.open_archive(&archive_id, config)?;
        let records = archive.scan_prefix(KEY_PREFIX, MAX_SCAN_RECORDS)?;
        // scan_prefix has no continuation token. A full page cannot prove that
        // the inventory is complete, so fail closed instead of restoring from
        // a potentially truncated preference set.
        if records.len() >= MAX_SCAN_RECORDS as usize {
            return Err(DisplayPreferencesError::RecordLimitExceeded);
        }
        let mut monitors = BTreeMap::new();

        for record in records {
            let key_bytes = record.key.as_bytes();
            let identity_bytes = key_bytes
                .strip_prefix(KEY_PREFIX)
                .ok_or(DisplayPreferencesError::InvalidRecord)?;
            let identity = std::str::from_utf8(identity_bytes)
                .map_err(|_| DisplayPreferencesError::InvalidRecord)?
                .to_owned();
            let identity = DisplayPhysicalUnitKey::from_storage(identity)
                .ok_or(DisplayPreferencesError::InvalidIdentity)?;
            let preference = codec::decode(record.value.as_bytes())
                .ok_or(DisplayPreferencesError::InvalidRecord)?;
            if monitors.insert(identity, preference).is_some() {
                return Err(DisplayPreferencesError::InvalidRecord);
            }
        }

        let layout_key = RecordKey::new(layout_codec::KEY.to_vec())?;
        let layout = match archive.get(&layout_key)? {
            Some(value) => layout_codec::decode(value.as_bytes())
                .ok_or(DisplayPreferencesError::InvalidRecord)?,
            None => DisplayPersistentLayout::default(),
        };

        if layout
            .primary
            .as_ref()
            .is_some_and(|identity| !monitors.contains_key(identity))
            || layout
                .clone_groups
                .iter()
                .flat_map(|group| group.members())
                .any(|identity| !monitors.contains_key(identity))
        {
            return Err(DisplayPreferencesError::InvalidRecord);
        }

        Ok(Self {
            archive,
            monitors,
            layout,
        })
    }

    pub fn snapshot(&self) -> DisplayPreferencesSnapshot {
        DisplayPreferencesSnapshot {
            monitors: self
                .monitors
                .iter()
                .map(|(key, value)| (key.clone(), *value))
                .collect(),
            primary: self.layout.primary.clone(),
            layout: self.layout.clone(),
        }
    }

    pub fn get(&self, identity: &DisplayPhysicalUnitKey) -> Option<DisplayMonitorPreference> {
        self.monitors.get(identity).copied()
    }

    pub fn persistent_layout(&self) -> &DisplayPersistentLayout {
        &self.layout
    }

    /// Replaces primary selection and clone membership in one durable record.
    /// Monitor positions and modes remain in their individual monitor records.
    pub fn set_persistent_layout(
        &mut self,
        layout: DisplayPersistentLayout,
    ) -> Result<(), DisplayPreferencesError> {
        if layout
            .primary
            .as_ref()
            .is_some_and(|identity| !self.monitors.contains_key(identity))
            || layout
                .clone_groups
                .iter()
                .flat_map(|group| group.members())
                .any(|identity| !self.monitors.contains_key(identity))
        {
            return Err(DisplayPreferencesError::InvalidIdentity);
        }
        if layout
            .primary
            .iter()
            .chain(layout.clone_groups.iter().flat_map(|group| group.members()))
            .any(|identity| {
                self.monitors
                    .get(identity)
                    .is_some_and(|preference| !preference.enabled)
            })
        {
            return Err(DisplayPreferencesError::LayoutConflict);
        }
        let bytes = layout_codec::encode(&layout).ok_or(DisplayPreferencesError::InvalidRecord)?;
        let key = RecordKey::new(layout_codec::KEY.to_vec())?;
        let value = RecordValue::new(bytes, layout_codec::MAX_BYTES)?;
        let mut transaction = self.archive.begin_write()?;
        transaction.put(key, value)?;
        transaction.commit()?;
        self.archive.flush()?;
        self.layout = layout;
        Ok(())
    }

    /// Commits the record durably before updating the in-memory snapshot.
    pub fn set(
        &mut self,
        identity: DisplayPhysicalUnitKey,
        preference: DisplayMonitorPreference,
    ) -> Result<(), DisplayPreferencesError> {
        if !preference.enabled
            && (self.layout.primary.as_ref() == Some(&identity)
                || self
                    .layout
                    .clone_groups
                    .iter()
                    .any(|group| group.members().contains(&identity)))
        {
            return Err(DisplayPreferencesError::LayoutConflict);
        }
        let bytes = codec::encode(preference).ok_or(DisplayPreferencesError::InvalidRecord)?;
        let mut key = KEY_PREFIX.to_vec();
        key.extend_from_slice(identity.as_str().as_bytes());
        let key = RecordKey::new(key)?;
        let value = RecordValue::new(bytes, MAX_RECORD_BYTES)?;
        let mut transaction = self.archive.begin_write()?;
        transaction.put(key, value)?;
        transaction.commit()?;
        self.archive.flush()?;
        self.monitors.insert(identity, preference);
        Ok(())
    }

    /// Deletes a preference durably before removing it from memory.
    pub fn remove(
        &mut self,
        identity: &DisplayPhysicalUnitKey,
    ) -> Result<bool, DisplayPreferencesError> {
        if !self.monitors.contains_key(identity) {
            return Ok(false);
        }
        let mut key = KEY_PREFIX.to_vec();
        key.extend_from_slice(identity.as_str().as_bytes());
        let key = RecordKey::new(key)?;
        let mut next_layout = self.layout.clone();
        if next_layout.primary.as_ref() == Some(identity) {
            next_layout.primary = None;
        }
        next_layout
            .clone_groups
            .retain(|group| !group.members().contains(identity));

        let layout_key = RecordKey::new(layout_codec::KEY.to_vec())?;
        let layout_bytes =
            layout_codec::encode(&next_layout).ok_or(DisplayPreferencesError::InvalidRecord)?;
        let layout_value = RecordValue::new(layout_bytes, layout_codec::MAX_BYTES)?;

        let mut transaction = self.archive.begin_write()?;
        transaction.delete(&key)?;
        transaction.put(layout_key, layout_value)?;
        transaction.commit()?;
        self.archive.flush()?;
        self.monitors.remove(identity);
        self.layout = next_layout;
        Ok(true)
    }
}
