// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_wayland::shm::storage::{ShmStorage, StorageError};
use std::fs::File;
use std::os::fd::OwnedFd;

use crate::support;

#[test]
fn reads_exactly_the_requested_bytes() {
    let (fd, _handle) = support::pool_fd(b"0123456789");
    let storage = ShmStorage::new(fd, 10).unwrap();
    let mut buffer = [0_u8; 4];
    storage.read_exact_at(3, &mut buffer).unwrap();
    assert_eq!(&buffer, b"3456");
}

#[test]
fn a_file_shorter_than_announced_is_refused_up_front() {
    let (fd, _handle) = support::pool_fd(b"short");
    assert_eq!(ShmStorage::new(fd, 6).unwrap_err(), StorageError::TooSmall);
}

#[test]
fn only_regular_files_are_accepted() {
    let device = OwnedFd::from(File::open("/dev/null").unwrap());
    assert_eq!(
        ShmStorage::new(device, 1).unwrap_err(),
        StorageError::NotRegularFile
    );
}

#[test]
fn truncation_after_sharing_is_an_error_not_a_crash() {
    let (fd, handle) = support::pool_fd(&[7_u8; 64]);
    let storage = ShmStorage::new(fd, 64).unwrap();
    handle.set_len(16).unwrap();
    let mut buffer = [0_u8; 8];
    storage.read_exact_at(8, &mut buffer).unwrap();
    assert_eq!(
        storage.read_exact_at(40, &mut buffer),
        Err(StorageError::Truncated)
    );
    assert_eq!(storage.ensure_len(64), Err(StorageError::TooSmall));
}
