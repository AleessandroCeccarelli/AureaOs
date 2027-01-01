// SPDX-License-Identifier: GPL-3.0-or-later
// AureaOS — Aurea Shell

use std::{
    io::{Read, Seek, SeekFrom, Write},
    os::fd::AsRawFd,
};

use crate::runtime::font_catalog::memfd::create_sealed_font_memfd;

#[test]
fn creates_a_complete_immutable_font_descriptor() {
    let payload = b"AureaOS font payload";
    let sealed = create_sealed_font_memfd(payload).unwrap();
    assert_eq!(sealed.byte_length(), payload.len() as u64);

    let descriptor = sealed.try_clone_descriptor().unwrap();
    let mut file = std::fs::File::from(descriptor);
    let access_mode = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETFL) } & libc::O_ACCMODE;
    assert_eq!(access_mode, libc::O_RDONLY);
    let seals = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GET_SEALS) };
    assert!(seals & libc::F_SEAL_WRITE != 0);
    assert!(seals & libc::F_SEAL_GROW != 0);
    assert!(seals & libc::F_SEAL_SHRINK != 0);
    assert!(seals & libc::F_SEAL_SEAL != 0);

    file.seek(SeekFrom::Start(0)).unwrap();
    let mut readback = Vec::new();
    file.read_to_end(&mut readback).unwrap();
    assert_eq!(readback, payload);

    file.seek(SeekFrom::Start(0)).unwrap();
    assert!(file.write_all(b"X").is_err());
}

#[test]
fn rejects_empty_font_payloads() {
    assert_eq!(
        create_sealed_font_memfd(&[]).unwrap_err().kind(),
        std::io::ErrorKind::InvalidInput
    );
}
