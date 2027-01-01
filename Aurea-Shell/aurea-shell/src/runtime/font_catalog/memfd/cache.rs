// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Byte- and entry-bounded cache for prepared immutable font descriptors.

use std::collections::HashMap;

use super::manager::SealedFontMemfd;

const MAX_PREPARED_FONT_BYTES: u64 = 64 * 1024 * 1024;
const MAX_PREPARED_FONT_ENTRIES: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct PreparedFontKey {
    pub(crate) generation: u64,
    pub(crate) face_id: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PreparedFontDescriptor {
    pub(crate) byte_length: u64,
    pub(crate) face_index: u32,
}

struct CacheEntry {
    descriptor: SealedFontMemfd,
    face_index: u32,
    last_used: u64,
}

/// Holds only prepared sealed descriptors. Both retained bytes and entry count
/// are bounded; old catalog generations are explicitly invalidated.
pub(crate) struct PreparedFontCache {
    entries: HashMap<PreparedFontKey, CacheEntry>,
    retained_bytes: u64,
    clock: u64,
}

impl PreparedFontCache {
    pub(crate) fn new() -> Self {
        Self {
            entries: HashMap::new(),
            retained_bytes: 0,
            clock: 0,
        }
    }

    /// Returns a fresh owned descriptor handle without exposing the cached FD.
    pub(crate) fn get(
        &mut self,
        key: PreparedFontKey,
    ) -> std::io::Result<Option<(std::os::fd::OwnedFd, PreparedFontDescriptor)>> {
        let Some(entry) = self.entries.get_mut(&key) else {
            return Ok(None);
        };
        self.clock = self.clock.saturating_add(1);
        entry.last_used = self.clock;
        let descriptor = entry.descriptor.try_clone_descriptor()?;
        Ok(Some((
            descriptor,
            PreparedFontDescriptor {
                byte_length: entry.descriptor.byte_length(),
                face_index: entry.face_index,
            },
        )))
    }

    /// Inserts a descriptor prepared outside the cache lock.
    ///
    /// An individual face larger than the total cache budget is rejected;
    /// insertion evicts least-recently-used entries until both limits hold.
    pub(crate) fn insert(
        &mut self,
        key: PreparedFontKey,
        descriptor: SealedFontMemfd,
        face_index: u32,
    ) -> std::io::Result<()> {
        let bytes = descriptor.byte_length();
        if bytes == 0 || bytes > MAX_PREPARED_FONT_BYTES {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "prepared font exceeds cache byte budget",
            ));
        }

        self.remove(&key);
        while self.retained_bytes.saturating_add(bytes) > MAX_PREPARED_FONT_BYTES
            || self.entries.len() >= MAX_PREPARED_FONT_ENTRIES
        {
            let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.last_used)
                .map(|(key, _)| *key)
            else {
                break;
            };
            self.remove(&oldest);
        }

        self.clock = self.clock.saturating_add(1);
        self.retained_bytes = self.retained_bytes.saturating_add(bytes);
        self.entries.insert(
            key,
            CacheEntry {
                descriptor,
                face_index,
                last_used: self.clock,
            },
        );
        Ok(())
    }

    /// Drops every prepared descriptor not belonging to the newly published
    /// catalog generation. Existing duplicated client FDs remain valid.
    pub(crate) fn retain_generation(&mut self, generation: u64) {
        let stale = self
            .entries
            .keys()
            .filter(|key| key.generation != generation)
            .copied()
            .collect::<Vec<_>>();
        for key in stale {
            self.remove(&key);
        }
    }

    pub(crate) fn retained_bytes(&self) -> u64 {
        self.retained_bytes
    }

    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    fn remove(&mut self, key: &PreparedFontKey) {
        if let Some(entry) = self.entries.remove(key) {
            self.retained_bytes = self
                .retained_bytes
                .saturating_sub(entry.descriptor.byte_length());
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/font_catalog/prepared_font_cache_tests.rs"]
mod tests;
