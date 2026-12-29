// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

use std::io::{Read, Seek, SeekFrom};

use aurea_wayland::{KeymapFile, MAX_KEYMAP_BYTES, SeatError};

#[test]
fn the_keymap_file_holds_the_text_and_a_terminating_nul() {
    let keymap = KeymapFile::new("xkb_keymap { };").unwrap();
    assert_eq!(keymap.size() as usize, "xkb_keymap { };".len() + 1);
    let mut file = keymap.file().try_clone().unwrap();
    file.seek(SeekFrom::Start(0)).unwrap();
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes.last(), Some(&0));
    assert_eq!(&bytes[..bytes.len() - 1], b"xkb_keymap { };");
}

#[test]
fn an_empty_oversized_or_nul_containing_keymap_is_refused() {
    assert!(matches!(KeymapFile::new(""), Err(SeatError::InvalidKeymap)));
    assert!(matches!(
        KeymapFile::new(&"a".repeat(MAX_KEYMAP_BYTES)),
        Err(SeatError::InvalidKeymap)
    ));
    assert!(matches!(
        KeymapFile::new("a\0b"),
        Err(SeatError::InvalidKeymap)
    ));
}

#[test]
fn keymap_files_do_not_stay_on_disk() {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let before = count_keymap_files(&dir);
    let _keymap = KeymapFile::new("xkb_keymap { };").unwrap();
    assert_eq!(count_keymap_files(&dir), before);
}

fn count_keymap_files(dir: &std::path::Path) -> usize {
    std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter(|entry| {
                    entry
                        .file_name()
                        .to_string_lossy()
                        .starts_with("aurea-keymap-")
                })
                .count()
        })
        .unwrap_or(0)
}
