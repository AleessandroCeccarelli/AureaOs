// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Fontconfig Backend
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File, OpenOptions},
    io::Read,
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use aurea_font_services::{
    AUREA_FONT_MANIFEST, FontCatalogSource, FontEmojiSupport, FontFaceIdRegistry, FontFaceInfo,
    FontFaceSourceKey, FontServiceError, FontServiceResult, FontSourceFace,
};

use crate::{
    FontconfigDiscovery, FontconfigDiscoveryError, identity_store::FontIdentityStore,
    user_fonts::UserFontManager,
};

const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 192 * 1024 * 1024;
const MAX_FACES: usize = 512;

/// Fontconfig-backed source with a durable source-key-to-face-ID registry.
pub struct FontconfigCatalogSource {
    curated_root: PathBuf,
    identity_store: FontIdentityStore,
    identities: Mutex<FontFaceIdRegistry>,
    user_fonts: UserFontManager,
}

impl FontconfigCatalogSource {
    /// Captures a bounded, deterministic view of the external Fontconfig
    /// inventory. Call this from a worker, not a render or event-loop path.
    ///
    /// The snapshot includes canonical path, collection index, file size,
    /// modification time, device, inode and change time. It detects ordinary
    /// additions, removals, atomic replacements and in-place updates, but is
    /// not a cryptographic content identity.
    pub fn inventory_snapshot(
        &self,
    ) -> Result<FontconfigInventorySnapshot, FontconfigDiscoveryError> {
        self.user_fonts.refresh_roots()?;
        let roots = self.user_fonts.roots()?;
        if roots.is_empty() {
            return Ok(FontconfigInventorySnapshot {
                entries: Vec::new(),
            });
        }
        crate::fontconfig_refresh::bring_inventory_upto_date()?;
        let curated = self.curated_paths();
        let descriptors = FontconfigDiscovery::new().discover_from_roots(&roots)?;
        let mut entries = Vec::with_capacity(descriptors.len());

        for descriptor in descriptors {
            if curated.contains(&descriptor.canonical_path)
                || !self.user_fonts.is_eligible(&descriptor.canonical_path)?
            {
                continue;
            }
            let metadata = fs::metadata(&descriptor.canonical_path).map_err(|source| {
                FontconfigDiscoveryError::Io {
                    path: descriptor.canonical_path.clone(),
                    source,
                }
            })?;
            if !metadata.is_file() {
                return Err(FontconfigDiscoveryError::NonRegularFile(
                    descriptor.canonical_path,
                ));
            }
            let modified = metadata
                .modified()
                .map_err(|source| FontconfigDiscoveryError::Io {
                    path: descriptor.canonical_path.clone(),
                    source,
                })?;
            let duration = modified
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|_| FontconfigDiscoveryError::InvalidMetadata("modification time"))?;
            entries.push(FontconfigInventoryEntry {
                canonical_path: descriptor.canonical_path,
                face_index: descriptor.face_index,
                file_size: metadata.len(),
                modified_seconds: duration.as_secs(),
                modified_nanoseconds: duration.subsec_nanos(),
                device_id: metadata.dev(),
                inode: metadata.ino(),
                changed_seconds: metadata.ctime() as u64,
                changed_nanoseconds: metadata.ctime_nsec() as u32,
            });
        }

        entries.sort_by(|left, right| {
            left.canonical_path
                .cmp(&right.canonical_path)
                .then_with(|| left.face_index.cmp(&right.face_index))
        });
        Ok(FontconfigInventorySnapshot { entries })
    }

    /// Compares the current platform inventory with a previous snapshot.
    /// Discovery/stat errors are returned, never interpreted as "unchanged".
    pub fn inventory_changed_since(
        &self,
        previous: &FontconfigInventorySnapshot,
    ) -> Result<bool, FontconfigDiscoveryError> {
        Ok(self.inventory_snapshot()? != *previous)
    }

    /// Opens the source and restores its persisted face identity mapping.
    /// The registry file is created on the first successful enumeration.
    pub fn new(
        curated_root: impl Into<PathBuf>,
        identity_store_path: impl Into<PathBuf>,
    ) -> Result<Self, FontconfigDiscoveryError> {
        let identity_store = FontIdentityStore::new(identity_store_path);
        let identities = identity_store
            .load()
            .map_err(|error| FontconfigDiscoveryError::Fontconfig(error.to_string()))?;
        Ok(Self {
            curated_root: curated_root.into(),
            identity_store,
            identities: Mutex::new(identities),
            user_fonts: UserFontManager::new()?,
        })
    }

    fn curated_paths(&self) -> BTreeSet<PathBuf> {
        AUREA_FONT_MANIFEST
            .iter()
            .filter_map(|entry| fs::canonicalize(self.curated_root.join(entry.relative_path)).ok())
            .collect()
    }

    fn read_bytes(path: &Path) -> Result<Arc<[u8]>, FontconfigDiscoveryError> {
        let canonical = fs::canonicalize(path)
            .map_err(|_| FontconfigDiscoveryError::InvalidPath(path.to_path_buf()))?;
        let metadata = fs::metadata(&canonical).map_err(|source| FontconfigDiscoveryError::Io {
            path: canonical.clone(),
            source,
        })?;
        if !metadata.is_file() {
            return Err(FontconfigDiscoveryError::NonRegularFile(canonical));
        }
        let size = metadata.len();
        if size == 0 {
            return Err(FontconfigDiscoveryError::EmptyFontFile(canonical));
        }
        if size > MAX_FILE_BYTES {
            return Err(FontconfigDiscoveryError::FileTooLarge(canonical));
        }

        let mut options = OpenOptions::new();
        options
            .read(true)
            .custom_flags(libc::O_CLOEXEC | libc::O_NOFOLLOW);
        let mut file = options
            .open(&canonical)
            .map_err(|source| FontconfigDiscoveryError::Io {
                path: canonical.clone(),
                source,
            })?;
        let opened = file.metadata().map_err(|source| FontconfigDiscoveryError::Io {
            path: canonical.clone(),
            source,
        })?;
        if !opened.is_file()
            || opened.dev() != metadata.dev()
            || opened.ino() != metadata.ino()
            || opened.len() != size
            || opened.ctime() != metadata.ctime()
            || opened.ctime_nsec() != metadata.ctime_nsec()
            || opened.mtime() != metadata.mtime()
            || opened.mtime_nsec() != metadata.mtime_nsec()
        {
            return Err(Self::changed_during_read(canonical));
        }

        let mut bounded = (&mut file).take(MAX_FILE_BYTES + 1);
        let mut bytes = Vec::with_capacity(size as usize);
        bounded
            .read_to_end(&mut bytes)
            .map_err(|source| FontconfigDiscoveryError::Io {
                path: canonical.clone(),
                source,
            })?;
        let after = file.metadata().map_err(|source| FontconfigDiscoveryError::Io {
            path: canonical.clone(),
            source,
        })?;
        if bytes.len() as u64 != size
            || bytes.len() as u64 > MAX_FILE_BYTES
            || after.dev() != opened.dev()
            || after.ino() != opened.ino()
            || after.len() != opened.len()
            || after.ctime() != opened.ctime()
            || after.ctime_nsec() != opened.ctime_nsec()
            || after.mtime() != opened.mtime()
            || after.mtime_nsec() != opened.mtime_nsec()
        {
            return Err(Self::changed_during_read(canonical));
        }
        Ok(Arc::<[u8]>::from(bytes))
    }

    fn changed_during_read(path: PathBuf) -> FontconfigDiscoveryError {
        FontconfigDiscoveryError::Io {
            path,
            source: std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "font file changed while being read",
            ),
        }
    }

    fn source_id(path: &Path) -> Result<String, FontconfigDiscoveryError> {
        let canonical = fs::canonicalize(path)
            .map_err(|_| FontconfigDiscoveryError::InvalidPath(path.to_path_buf()))?;
        let text = canonical
            .to_str()
            .ok_or_else(|| FontconfigDiscoveryError::InvalidPath(canonical.clone()))?;
        Ok(format!("file:{text}"))
    }
}

/// Stable metadata snapshot used to detect additions, removals and
/// ordinary on-disk font updates between bounded inventory refreshes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontconfigInventorySnapshot {
    entries: Vec<FontconfigInventoryEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FontconfigInventoryEntry {
    canonical_path: PathBuf,
    face_index: u32,
    file_size: u64,
    modified_seconds: u64,
    modified_nanoseconds: u32,
    device_id: u64,
    inode: u64,
    changed_seconds: u64,
    changed_nanoseconds: u32,
}

impl FontconfigInventorySnapshot {
    pub fn face_count(&self) -> usize {
        self.entries.len()
    }
}

impl FontCatalogSource for FontconfigCatalogSource {
    fn enumerate_faces(
        &self,
        visit: &mut dyn FnMut(FontSourceFace) -> FontServiceResult<()>,
    ) -> FontServiceResult<usize> {
        self.user_fonts
            .refresh_roots()
            .map_err(|_| FontServiceError::FontSourceUnavailable)?;
        let roots = self
            .user_fonts
            .roots()
            .map_err(|_| FontServiceError::FontSourceUnavailable)?;
        if roots.is_empty() {
            return Ok(0);
        }
        crate::fontconfig_refresh::bring_inventory_upto_date()
            .map_err(|_| FontServiceError::FontSourceUnavailable)?;
        let descriptors = FontconfigDiscovery::new()
            .discover_from_roots(&roots)
            .map_err(|_| FontServiceError::FontSourceUnavailable)?;
        let curated = self.curated_paths();
        let mut registry = self
            .identities
            .lock()
            .map_err(|_| FontServiceError::CacheUnavailable)?;
        let mut staged_registry = registry.clone();
        let mut byte_cache = BTreeMap::<PathBuf, Arc<[u8]>>::new();
        let mut retained_bytes = 0_u64;
        let mut added = 0_usize;

        for descriptor in descriptors {
            if curated.contains(&descriptor.canonical_path)
                || !self
                    .user_fonts
                    .is_eligible(&descriptor.canonical_path)
                    .map_err(|_| FontServiceError::FontSourceUnavailable)?
            {
                continue;
            }
            if added >= MAX_FACES {
                return Err(FontServiceError::ResourceLimit);
            }
            let source_id = Self::source_id(&descriptor.canonical_path)
                .map_err(|_| FontServiceError::FontSourceUnavailable)?;
            let key = FontFaceSourceKey::new(source_id.clone(), descriptor.face_index)
                .ok_or(FontServiceError::InvalidFaceMetadata)?;
            let id = staged_registry
                .resolve(key)
                .map_err(|_| FontServiceError::ResourceLimit)?;
            let bytes = match byte_cache.get(&descriptor.canonical_path) {
                Some(bytes) => Arc::clone(bytes),
                None => {
                    let bytes = Self::read_bytes(&descriptor.canonical_path)
                        .map_err(|_| FontServiceError::FontSourceUnavailable)?;
                    byte_cache.insert(descriptor.canonical_path.clone(), Arc::clone(&bytes));
                    bytes
                }
            };

            retained_bytes = retained_bytes
                .checked_add(bytes.len() as u64)
                .ok_or(FontServiceError::CatalogBudgetExceeded)?;
            if retained_bytes > MAX_TOTAL_BYTES {
                return Err(FontServiceError::CatalogBudgetExceeded);
            }

            let info = FontFaceInfo {
                id,
                family: descriptor.family,
                style_name: descriptor.style_name,
                style: descriptor.style,
                weight: descriptor.weight,
                emoji_support: FontEmojiSupport::Unspecified,
                source_id,
                upstream_url: None,
                license_id: None,
                license_path: None,
                variation_axes: Vec::new(),
                face_index: descriptor.face_index,
            };
            visit(FontSourceFace {
                info,
                bytes,
                primary: false,
            })?;
            added += 1;
        }

        // Persist only after the entire enumeration and visitor transaction
        // succeeded. The in-memory registry is replaced only after durable save.
        self.identity_store
            .save(&staged_registry)
            .map_err(|_| FontServiceError::FontSourceUnavailable)?;
        *registry = staged_registry;

        Ok(added)
    }
}

#[cfg(test)]
#[path = "../tests/unit/inventory_snapshot_tests.rs"]
mod inventory_snapshot_tests;
