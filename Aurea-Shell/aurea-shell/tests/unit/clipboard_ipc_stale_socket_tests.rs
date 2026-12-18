// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;
use std::os::unix::net::UnixListener;

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("aurea-stale-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_socket_without_listener_is_removed() {
    let dir = scratch("dead");
    let path = dir.join("clipboard.sock");
    drop(UnixListener::bind(&path).unwrap());
    assert!(path.exists());
    remove_if_stale(&path).unwrap();
    assert!(!path.exists());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_live_listener_is_never_removed() {
    let dir = scratch("live");
    let path = dir.join("clipboard.sock");
    let _listener = UnixListener::bind(&path).unwrap();
    remove_if_stale(&path).unwrap();
    assert!(path.exists());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_regular_file_is_left_alone() {
    let dir = scratch("file");
    let path = dir.join("clipboard.sock");
    fs::write(&path, b"x").unwrap();
    remove_if_stale(&path).unwrap();
    assert!(path.exists());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_missing_path_is_fine() {
    remove_if_stale(Path::new("/nonexistent-aurea-dir/clipboard.sock")).unwrap();
}
