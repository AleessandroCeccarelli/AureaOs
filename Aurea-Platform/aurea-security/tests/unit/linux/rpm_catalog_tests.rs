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
