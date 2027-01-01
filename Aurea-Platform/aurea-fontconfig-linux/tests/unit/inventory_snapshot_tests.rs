// SPDX-License-Identifier: GPL-3.0-or-later
// AureaOS — Linux Fontconfig Backend

use std::path::PathBuf;

use crate::source::{FontconfigInventoryEntry, FontconfigInventorySnapshot};

fn entry(
    path: &str,
    face_index: u32,
    file_size: u64,
    modified_seconds: u64,
) -> FontconfigInventoryEntry {
    FontconfigInventoryEntry {
        canonical_path: PathBuf::from(path),
        face_index,
        file_size,
        modified_seconds,
        modified_nanoseconds: 0,
        device_id: 1,
        inode: 10,
        changed_seconds: 100,
        changed_nanoseconds: 0,
    }
}

#[test]
fn identical_inventory_snapshots_compare_equal() {
    let first = FontconfigInventorySnapshot {
        entries: vec![
            entry("/usr/share/fonts/a.ttf", 0, 1024, 100),
            entry("/home/user/.fonts/b.ttc", 1, 2048, 200),
        ],
    };
    let second = first.clone();

    assert_eq!(first, second);
    assert_eq!(first.face_count(), 2);
}

#[test]
fn inventory_snapshot_detects_added_and_removed_faces() {
    let before = FontconfigInventorySnapshot {
        entries: vec![entry("/usr/share/fonts/a.ttf", 0, 1024, 100)],
    };
    let after = FontconfigInventorySnapshot {
        entries: vec![
            entry("/usr/share/fonts/a.ttf", 0, 1024, 100),
            entry("/usr/share/fonts/b.ttf", 0, 4096, 200),
        ],
    };

    assert_ne!(before, after);
}

#[test]
fn inventory_snapshot_detects_file_replacement_and_collection_changes() {
    let original = FontconfigInventorySnapshot {
        entries: vec![entry("/usr/share/fonts/a.ttc", 0, 1024, 100)],
    };
    let replaced = FontconfigInventorySnapshot {
        entries: vec![entry("/usr/share/fonts/a.ttc", 0, 2048, 101)],
    };
    let changed_face = FontconfigInventorySnapshot {
        entries: vec![entry("/usr/share/fonts/a.ttc", 1, 1024, 100)],
    };
    let replaced_inode = FontconfigInventorySnapshot {
        entries: vec![FontconfigInventoryEntry {
            device_id: 1,
            inode: 11,
            ..entry("/usr/share/fonts/a.ttc", 0, 1024, 100)
        }],
    };
    let changed_in_place = FontconfigInventorySnapshot {
        entries: vec![FontconfigInventoryEntry {
            changed_seconds: 101,
            ..entry("/usr/share/fonts/a.ttc", 0, 1024, 100)
        }],
    };

    assert_ne!(original, replaced);
    assert_ne!(original, changed_face);
    assert_ne!(original, replaced_inode);
    assert_ne!(original, changed_in_place);
}
