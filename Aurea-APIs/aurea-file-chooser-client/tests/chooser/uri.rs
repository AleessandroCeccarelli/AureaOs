// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — File Chooser Client
// Copyright (C) 2026 Alessandro Ceccarelli

use std::path::PathBuf;

use aurea_file_chooser_client::file_uri_to_path;

#[test]
fn a_file_uri_becomes_its_path() {
    assert_eq!(
        file_uri_to_path("file:///home/ada/Documents/a.pdf"),
        Some(PathBuf::from("/home/ada/Documents/a.pdf"))
    );
    assert_eq!(
        file_uri_to_path("file://localhost/tmp/x"),
        Some(PathBuf::from("/tmp/x"))
    );
}

#[test]
fn escapes_are_decoded_including_non_ascii_bytes() {
    assert_eq!(
        file_uri_to_path("file:///tmp/my%20file%23.pdf"),
        Some(PathBuf::from("/tmp/my file#.pdf"))
    );
    assert_eq!(
        file_uri_to_path("file:///tmp/citt%C3%A0.txt"),
        Some(PathBuf::from("/tmp/città.txt"))
    );
}

#[test]
fn anything_that_is_not_a_local_absolute_file_uri_is_refused() {
    for bad in [
        "",
        "/tmp/plain",
        "https://example.org/a.pdf",
        "file://otherhost/tmp/x",
        "file://relative/path",
        "file:///tmp/%",
        "file:///tmp/%zz",
        "file:///tmp/a%00b",
    ] {
        assert_eq!(file_uri_to_path(bad), None, "{bad:?}");
    }
}
