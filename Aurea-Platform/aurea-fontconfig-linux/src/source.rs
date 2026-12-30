// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Fontconfig Backend
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File, OpenOptions},
    io::Read,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use aurea_font_services::{
    AUREA_FONT_MANIFEST, FontCatalogSource, FontFaceIdRegistry, FontFaceInfo,
    FontFaceSourceKey, FontServiceError, FontServiceResult, FontSourceFace,
};

use crate::{
    identity_store::{FontIdentityStore, FontIdentityStoreError},
    FontconfigDiscovery, FontconfigDiscoveryError,
};

const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 192 * 1024 * 1024;
const MAX_FACES: usize = 512;

/// Fontconfig-backed source with a durable source-key-to-face-ID registry.
pub struct FontconfigCatalogSource {
    curated_root: PathBuf,
    identity_store: FontIdentityStore,
    identities: Mutex<FontFaceIdRegistry>,
}

impl FontconfigCatalogSource {
    /// Opens the source and restores its persisted face identity mapping.
    /// The registry file is created on the first successful enumeration.
    pub fn new(
        curated_root: impl Into<PathBuf>,
        identity_store_path: impl Into<PathBuf>,
    ) -> Result<Self, FontIdentityStoreError> {
        let identity_store = FontIdentityStore::new(identity_store_path);
        let identities = identity_store.load()?;
        Ok(Self {
            curated_root: curated_root.into(),
            identity_store,
            identities: Mutex::new(identities),
        })
    }

    fn curated_paths(&self) -> BTreeSet<PathBuf> {
        AUREA_FONT_MANIFEST.iter()
            .filter_map(|entry| fs::canonicalize(self.curated_root.join(entry.relative_path)).ok())
            .collect()
    }

    fn read_bytes(path: &Path) -> Result<Arc<[u8]>, FontconfigDiscoveryError> {
        let canonical = fs::canonicalize(path)
            .map_err(|_| FontconfigDiscoveryError::InvalidPath(path.to_path_buf()))?;
        let metadata = fs::metadata(&canonical).map_err(|source| FontconfigDiscoveryError::Io {
            path: canonical.clone(), source,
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
        options.read(true).custom_flags(libc::O_CLOEXEC | libc::O_NOFOLLOW);
        let file = options.open(&canonical).map_err(|source| FontconfigDiscoveryError::Io {
            path: canonical.clone(), source,
        })?;
        let mut bounded = file.take(MAX_FILE_BYTES + 1);
        let mut bytes = Vec::with_capacity(size as usize);
        bounded.read_to_end(&mut bytes).map_err(|source| FontconfigDiscoveryError::Io {
            path: canonical.clone(), source,
        })?;
        if bytes.len() as u64 != size || bytes.len() as u64 > MAX_FILE_BYTES {
            return Err(FontconfigDiscoveryError::Io {
                path: canonical,
                source: std::io::Error::new(std::io::ErrorKind::InvalidData, "font file changed while being read"),
            });
        }
        Ok(Arc::<[u8]>::from(bytes))
    }

    fn source_id(path: &Path) -> Result<String, FontconfigDiscoveryError> {
        let canonical = fs::canonicalize(path)
            .map_err(|_| FontconfigDiscoveryError::InvalidPath(path.to_path_buf()))?;
        let text = canonical.to_str()
            .ok_or_else(|| FontconfigDiscoveryError::InvalidPath(canonical.clone()))?;
        Ok(format!("file:{text}"))
    }
}

impl FontCatalogSource for FontconfigCatalogSource {
    fn enumerate_faces(
        &self,
        visit: &mut dyn FnMut(FontSourceFace) -> FontServiceResult<()>,
    ) -> FontServiceResult<usize> {
        let descriptors = FontconfigDiscovery::new().discover()
            .map_err(|_| FontServiceError::FontSourceUnavailable)?;
        let curated = self.curated_paths();
        let mut registry = self.identities.lock()
            .map_err(|_| FontServiceError::CacheUnavailable)?;
        let mut staged_registry = registry.clone();
        let mut byte_cache = BTreeMap::<PathBuf, Arc<[u8]>>::new();
        let mut retained_bytes = 0_u64;
        let mut added = 0_usize;

        for descriptor in descriptors {
            if curated.contains(&descriptor.canonical_path) {
                continue;
            }
            if added >= MAX_FACES {
                return Err(FontServiceError::ResourceLimit);
            }
            let source_id = Self::source_id(&descriptor.canonical_path)
                .map_err(|_| FontServiceError::FontSourceUnavailable)?;
            let key = FontFaceSourceKey::new(source_id.clone(), descriptor.face_index)
                .ok_or(FontServiceError::InvalidFaceMetadata)?;
            let id = staged_registry.resolve(key)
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

            retained_bytes = retained_bytes.checked_add(bytes.len() as u64)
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
                source_id,
                upstream_url: None,
                license_id: None,
                license_path: None,
                variation_axes: Vec::new(),
                face_index: descriptor.face_index,
            };
            visit(FontSourceFace { info, bytes, primary: false })?;
            added += 1;
        }

        // Persist only after the entire enumeration and visitor transaction
        // succeeded. The in-memory registry is replaced only after durable save.
        self.identity_store.save(&staged_registry)
            .map_err(|_| FontServiceError::FontSourceUnavailable)?;
        *registry = staged_registry;

        Ok(added)
    }
}
