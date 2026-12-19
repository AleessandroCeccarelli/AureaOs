// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — RPM catalog adapter tests
// Copyright (C) 2026 Alessandro Ceccarelli

use super::{RpmCatalogError, valid_lookup_path};

#[test]
fn rejects_relative_paths() {
    assert_eq!(
        valid_lookup_path(std::path::Path::new("usr/bin/example")),
        Err(RpmCatalogError::InvalidPath)
    );
}

#[test]
fn rejects_parent_traversal() {
    assert_eq!(
        valid_lookup_path(std::path::Path::new("/usr/bin/../bin/example")),
        Err(RpmCatalogError::InvalidPath)
    );
}

#[test]
fn accepts_absolute_normalized_paths() {
    assert_eq!(
        valid_lookup_path(std::path::Path::new("/usr/bin/example")),
        Ok("/usr/bin/example")
    );
}

#[test]
fn rejects_paths_with_non_utf8_components() {
    use std::os::unix::ffi::OsStrExt;
    let path = std::path::PathBuf::from(std::ffi::OsStr::from_bytes(b"/usr/bin/\xff"));
    assert_eq!(valid_lookup_path(&path), Err(RpmCatalogError::InvalidPath));
}

#[test]
fn rejects_missing_file_digest() {
    assert_eq!(
        super::validate_executable_file_metadata(128, 0o100755, 8, None, librpm::FileState::Normal),
        Err(RpmCatalogError::InvalidFileDigest)
    );
}

#[test]
fn rejects_zero_digest_algorithm() {
    assert_eq!(
        super::validate_executable_file_metadata(
            128,
            0o100755,
            0,
            Some(&[1; 32]),
            librpm::FileState::Normal
        ),
        Err(RpmCatalogError::InvalidFileDigest)
    );
}

#[test]
fn rejects_non_executable_regular_files() {
    assert_eq!(
        super::validate_executable_file_metadata(
            128,
            0o100644,
            8,
            Some(&[1; 32]),
            librpm::FileState::Normal
        ),
        Err(RpmCatalogError::InvalidPackageMetadata)
    );
}

#[test]
fn rejects_non_regular_file_entries() {
    assert_eq!(
        super::validate_executable_file_metadata(
            128,
            0o120755,
            8,
            Some(&[1; 32]),
            librpm::FileState::Normal
        ),
        Err(RpmCatalogError::InvalidPackageMetadata)
    );
}

#[test]
fn rejects_replaced_file_entries() {
    assert_eq!(
        super::validate_executable_file_metadata(
            128,
            0o100755,
            8,
            Some(&[1; 32]),
            librpm::FileState::Replaced
        ),
        Err(RpmCatalogError::InvalidPackageMetadata)
    );
}

#[test]
fn accepts_normal_executable_with_digest_metadata() {
    assert_eq!(
        super::validate_executable_file_metadata(
            128,
            0o100755,
            8,
            Some(&[1; 32]),
            librpm::FileState::Normal
        ),
        Ok(())
    );
}
