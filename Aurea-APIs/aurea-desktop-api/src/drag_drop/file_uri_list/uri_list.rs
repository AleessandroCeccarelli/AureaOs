// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{
    io::{self, Write},
    os::unix::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
};

use super::FileUriListError;
use crate::drag_drop::DragDataProvider;

/// MIME representation used for interoperable local file drags.
pub const FILE_URI_LIST_MIME: &str = "text/uri-list";
/// Maximum encoded URI-list payload accepted from one drag.
pub const MAX_FILE_URI_LIST_BYTES: usize = 4 * 1024 * 1024;
/// Maximum file references accepted in one drag.
pub const MAX_FILE_URI_LIST_ENTRIES: usize = 16_384;

/// A validated, local-only list of absolute filesystem paths.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileUriList {
    paths: Vec<PathBuf>,
}

impl FileUriList {
    pub fn new(paths: Vec<PathBuf>) -> Result<Self, FileUriListError> {
        if paths.is_empty() {
            return Err(FileUriListError::Empty);
        }
        if paths.len() > MAX_FILE_URI_LIST_ENTRIES {
            return Err(FileUriListError::TooManyEntries);
        }
        if paths.iter().any(|path| !path.is_absolute()) {
            return Err(FileUriListError::RelativePath);
        }
        let mut encoded_size = 0_usize;
        for path in &paths {
            let bytes = path.as_os_str().as_bytes();
            if bytes.contains(&0) {
                return Err(FileUriListError::InvalidUri);
            }
            let uri_size = bytes.iter().try_fold(9_usize, |size, byte| {
                size.checked_add(if uri_path_byte(*byte) { 1 } else { 3 })
            });
            encoded_size = encoded_size
                .checked_add(uri_size.ok_or(FileUriListError::TooLarge)?)
                .ok_or(FileUriListError::TooLarge)?;
            if encoded_size > MAX_FILE_URI_LIST_BYTES {
                return Err(FileUriListError::TooLarge);
            }
        }
        Ok(Self { paths })
    }

    /// Parses CRLF or LF separated local file URIs. RFC-style comment lines
    /// beginning with `#` are ignored; remote authorities are rejected.
    pub fn parse(bytes: &[u8]) -> Result<Self, FileUriListError> {
        if bytes.len() > MAX_FILE_URI_LIST_BYTES {
            return Err(FileUriListError::TooLarge);
        }
        let text = std::str::from_utf8(bytes).map_err(|_| FileUriListError::InvalidUtf8)?;
        let mut paths = Vec::new();
        for line in text.split('\n') {
            let line = line.strip_suffix('\r').unwrap_or(line);
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if paths.len() == MAX_FILE_URI_LIST_ENTRIES {
                return Err(FileUriListError::TooManyEntries);
            }
            paths.push(parse_file_uri(line)?);
        }
        Self::new(paths)
    }

    pub fn paths(&self) -> &[PathBuf] {
        &self.paths
    }

    pub fn into_paths(self) -> Vec<PathBuf> {
        self.paths
    }

    /// Writes each path as a percent-encoded `file:///` URI followed by CRLF.
    pub fn write_to(&self, writer: &mut dyn Write) -> io::Result<()> {
        for path in &self.paths {
            writer.write_all(b"file://")?;
            write_encoded_path(path, writer)?;
            writer.write_all(b"\r\n")?;
        }
        Ok(())
    }
}

impl DragDataProvider for FileUriList {
    fn mime_types(&self) -> Vec<String> {
        vec![FILE_URI_LIST_MIME.to_owned()]
    }

    fn write_representation(&self, mime_type: &str, writer: &mut dyn Write) -> io::Result<()> {
        if mime_type != FILE_URI_LIST_MIME {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "file URI list does not provide the requested MIME type",
            ));
        }
        self.write_to(writer)
    }
}

fn parse_file_uri(uri: &str) -> Result<PathBuf, FileUriListError> {
    let (scheme, remainder) = uri.split_once(':').ok_or(FileUriListError::InvalidUri)?;
    if !scheme.eq_ignore_ascii_case("file") {
        return Err(FileUriListError::UnsupportedScheme);
    }
    let authority_and_path = remainder
        .strip_prefix("//")
        .ok_or(FileUriListError::InvalidUri)?;
    let slash = authority_and_path
        .find('/')
        .ok_or(FileUriListError::InvalidUri)?;
    let authority = &authority_and_path[..slash];
    if !authority.is_empty() && !authority.eq_ignore_ascii_case("localhost") {
        return Err(FileUriListError::NonLocalHost);
    }
    let encoded_path = &authority_and_path[slash..];
    let decoded = percent_decode(encoded_path)?;
    if decoded.first() != Some(&b'/') {
        return Err(FileUriListError::RelativePath);
    }
    if decoded.contains(&0) {
        return Err(FileUriListError::InvalidUri);
    }
    Ok(PathBuf::from(std::ffi::OsString::from_vec(decoded)))
}

fn percent_decode(encoded: &str) -> Result<Vec<u8>, FileUriListError> {
    let bytes = encoded.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'%' => {
                let high = *bytes.get(index + 1).ok_or(FileUriListError::InvalidUri)?;
                let low = *bytes.get(index + 2).ok_or(FileUriListError::InvalidUri)?;
                decoded.push((hex_value(high)? << 4) | hex_value(low)?);
                index += 3;
            }
            byte if byte.is_ascii()
                && byte >= 0x21
                && byte <= 0x7e
                && !matches!(byte, b'\\' | b'?' | b'#') =>
            {
                decoded.push(byte);
                index += 1;
            }
            _ => return Err(FileUriListError::InvalidUri),
        }
    }
    Ok(decoded)
}

fn hex_value(byte: u8) -> Result<u8, FileUriListError> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err(FileUriListError::InvalidUri),
    }
}

fn write_encoded_path(path: &Path, writer: &mut dyn Write) -> io::Result<()> {
    if !path.is_absolute() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "file URI path must be absolute",
        ));
    }
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for byte in path.as_os_str().as_bytes() {
        if uri_path_byte(*byte) {
            writer.write_all(&[*byte])?;
        } else {
            writer.write_all(&[b'%', HEX[(byte >> 4) as usize], HEX[(byte & 0x0f) as usize]])?;
        }
    }
    Ok(())
}

fn uri_path_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~' | b'/')
}
