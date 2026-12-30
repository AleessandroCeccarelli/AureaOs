// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Fontconfig Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Versioned, atomic persistence for platform font-face identities.

use std::{
    error::Error,
    fmt,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(1);

use aurea_font_services::{
    FontFaceId, FontFaceIdRegistry, FontFaceIdentityError, FontFaceSourceKey,
};

const HEADER: &str = "AUREA-FONT-FACE-REGISTRY\t1";
const MAX_REGISTRY_ENTRIES: usize = 4096;
const MAX_REGISTRY_BYTES: u64 = 4 * 1024 * 1024;

/// Failure to load or atomically persist the font identity registry.
#[derive(Debug)]
pub enum FontIdentityStoreError {
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    InvalidFormat,
    ResourceLimit,
    InvalidIdentity(FontFaceIdentityError),
}

impl fmt::Display for FontIdentityStoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => write!(
                f,
                "Font identity store I/O error at {}: {source}",
                path.display()
            ),
            Self::InvalidFormat => {
                f.write_str("Font identity store has an unsupported or malformed format")
            }
            Self::ResourceLimit => f.write_str("Font identity store exceeds its resource limit"),
            Self::InvalidIdentity(error) => write!(
                f,
                "Font identity store contains invalid identities: {error:?}"
            ),
        }
    }
}

impl Error for FontIdentityStoreError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// Loads and saves the registry using a strict versioned text representation.
///
/// The file is capped, opened without following a final symlink, created with
/// owner-only permissions and replaced through a same-directory atomic rename.
pub struct FontIdentityStore {
    path: PathBuf,
}

impl FontIdentityStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn load(&self) -> Result<FontFaceIdRegistry, FontIdentityStoreError> {
        let metadata = match fs::symlink_metadata(&self.path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(FontFaceIdRegistry::new());
            }
            Err(source) => return Err(self.io_error(source)),
        };
        if !metadata.file_type().is_file() || metadata.permissions().mode() & 0o077 != 0 {
            return Err(FontIdentityStoreError::InvalidFormat);
        }
        if metadata.len() > MAX_REGISTRY_BYTES {
            return Err(FontIdentityStoreError::ResourceLimit);
        }

        let mut options = OpenOptions::new();
        options
            .read(true)
            .custom_flags(libc::O_CLOEXEC | libc::O_NOFOLLOW);
        let file = options
            .open(&self.path)
            .map_err(|source| self.io_error(source))?;
        Self::parse(file, &self.path)
    }

    pub fn save(&self, registry: &FontFaceIdRegistry) -> Result<(), FontIdentityStoreError> {
        if registry.len() > MAX_REGISTRY_ENTRIES {
            return Err(FontIdentityStoreError::ResourceLimit);
        }

        let mut serialized = String::from(HEADER);
        serialized.push('\n');
        for (key, id) in registry.entries() {
            serialized.push_str(&id.0.to_string());
            serialized.push('\t');
            serialized.push_str(&key.face_index.to_string());
            serialized.push('\t');
            for byte in key.source_id.as_bytes() {
                use std::fmt::Write as _;
                write!(&mut serialized, "{byte:02x}").expect("writing to String cannot fail");
            }
            serialized.push('\n');
        }
        if serialized.len() as u64 > MAX_REGISTRY_BYTES {
            return Err(FontIdentityStoreError::ResourceLimit);
        }

        let parent = self
            .path
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(parent).map_err(|source| self.io_error(source))?;

        let mut temp_name = self.path.file_name().unwrap_or_default().to_os_string();
        let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        temp_name.push(format!(".tmp-{}-{sequence}", std::process::id()));
        let temp_path = parent.join(temp_name);

        let write_result = (|| {
            let mut options = OpenOptions::new();
            options
                .write(true)
                .create_new(true)
                .mode(0o600)
                .custom_flags(libc::O_CLOEXEC | libc::O_NOFOLLOW);
            let mut file = options
                .open(&temp_path)
                .map_err(|source| self.io_error(source))?;
            file.set_permissions(fs::Permissions::from_mode(0o600))
                .map_err(|source| self.io_error(source))?;
            file.write_all(serialized.as_bytes())
                .map_err(|source| self.io_error(source))?;
            file.sync_all().map_err(|source| self.io_error(source))?;
            fs::rename(&temp_path, &self.path).map_err(|source| self.io_error(source))?;
            File::open(parent)
                .and_then(|directory| directory.sync_all())
                .map_err(|source| self.io_error(source))?;
            Ok(())
        })();

        if write_result.is_err() {
            let _ = fs::remove_file(&temp_path);
        }
        write_result
    }

    fn parse(mut file: File, path: &Path) -> Result<FontFaceIdRegistry, FontIdentityStoreError> {
        let mut bytes = Vec::new();
        file.take(MAX_REGISTRY_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|source| FontIdentityStoreError::Io {
                path: path.to_path_buf(),
                source,
            })?;
        if bytes.len() as u64 > MAX_REGISTRY_BYTES {
            return Err(FontIdentityStoreError::ResourceLimit);
        }
        let text =
            std::str::from_utf8(&bytes).map_err(|_| FontIdentityStoreError::InvalidFormat)?;
        let mut lines = text.lines();
        if lines.next() != Some(HEADER) {
            return Err(FontIdentityStoreError::InvalidFormat);
        }

        let mut entries = Vec::new();
        for line in lines {
            if line.is_empty() {
                continue;
            }
            if entries.len() >= MAX_REGISTRY_ENTRIES {
                return Err(FontIdentityStoreError::ResourceLimit);
            }
            let mut fields = line.split('\t');
            let id = fields
                .next()
                .and_then(|value| value.parse::<u64>().ok())
                .ok_or(FontIdentityStoreError::InvalidFormat)?;
            let face_index = fields
                .next()
                .and_then(|value| value.parse::<u32>().ok())
                .ok_or(FontIdentityStoreError::InvalidFormat)?;
            let encoded_source = fields.next().ok_or(FontIdentityStoreError::InvalidFormat)?;
            if fields.next().is_some() || encoded_source.is_empty() || encoded_source.len() % 2 != 0
            {
                return Err(FontIdentityStoreError::InvalidFormat);
            }
            let source_bytes = decode_hex(encoded_source)?;
            let source_id = String::from_utf8(source_bytes)
                .map_err(|_| FontIdentityStoreError::InvalidFormat)?;
            if !source_id.starts_with("file:/") {
                return Err(FontIdentityStoreError::InvalidFormat);
            }
            let key = FontFaceSourceKey::new(source_id, face_index)
                .ok_or(FontIdentityStoreError::InvalidFormat)?;
            entries.push((key, FontFaceId(id)));
        }

        FontFaceIdRegistry::from_entries(entries).map_err(FontIdentityStoreError::InvalidIdentity)
    }

    fn io_error(&self, source: std::io::Error) -> FontIdentityStoreError {
        FontIdentityStoreError::Io {
            path: self.path.clone(),
            source,
        }
    }
}

fn decode_hex(value: &str) -> Result<Vec<u8>, FontIdentityStoreError> {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks_exact(2) {
        let high = hex_digit(pair[0]).ok_or(FontIdentityStoreError::InvalidFormat)?;
        let low = hex_digit(pair[1]).ok_or(FontIdentityStoreError::InvalidFormat)?;
        decoded.push((high << 4) | low);
    }
    Ok(decoded)
}

fn hex_digit(value: u8) -> Option<u8> {
    match value {
        b'0'..=b'9' => Some(value - b'0'),
        b'a'..=b'f' => Some(value - b'a' + 10),
        b'A'..=b'F' => Some(value - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
#[path = "../tests/unit/identity_store_tests.rs"]
mod tests;
