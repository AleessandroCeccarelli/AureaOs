// SPDX-License-Identifier: GPL-3.0-or-later
// AureaOS — Linux Fontconfig Backend

use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use crate::user_fonts::UserFontManager;

static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(1);

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new() -> Self {
        let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "aurea-user-fonts-{}-{sequence}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create isolated test directory");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn approved_roots_are_canonical_deduplicated_and_sorted() {
    let directory = TestDirectory::new();
    let first = directory.path().join("first");
    let second = directory.path().join("second");
    let regular_file = directory.path().join("not-a-directory");
    fs::create_dir_all(&first).unwrap();
    fs::create_dir_all(&second).unwrap();
    fs::write(&regular_file, b"not a font directory").unwrap();

    let manager = UserFontManager::from_candidates([
        second.clone(),
        first.clone(),
        first.clone(),
        regular_file,
        directory.path().join("missing"),
    ])
    .unwrap();

    let mut expected = vec![fs::canonicalize(first).unwrap(), fs::canonicalize(second).unwrap()];
    expected.sort();
    assert_eq!(manager.roots().unwrap(), expected);
}

#[test]
fn only_files_below_an_approved_root_are_eligible() {
    let directory = TestDirectory::new();
    let fonts = directory.path().join("home/.local/share/fonts");
    let outside = directory.path().join("outside");
    fs::create_dir_all(&fonts).unwrap();
    fs::create_dir_all(&outside).unwrap();
    let accepted = fonts.join("user-font.ttf");
    let rejected = outside.join("system-font.ttf");
    fs::write(&accepted, b"font").unwrap();
    fs::write(&rejected, b"font").unwrap();

    let manager = UserFontManager::from_candidates([fonts]).unwrap();

    assert!(manager.is_eligible(&accepted).unwrap());
    assert!(!manager.is_eligible(&rejected).unwrap());
}

#[cfg(unix)]
#[test]
fn symlink_inside_user_root_cannot_import_a_file_from_outside() {
    use std::os::unix::fs::symlink;

    let directory = TestDirectory::new();
    let fonts = directory.path().join("home/.local/share/fonts");
    let outside = directory.path().join("system-font.ttf");
    fs::create_dir_all(&fonts).unwrap();
    fs::write(&outside, b"font").unwrap();
    let escape = fonts.join("external-font.ttf");
    symlink(&outside, &escape).unwrap();

    let manager = UserFontManager::from_candidates([fonts]).unwrap();

    assert!(!manager.is_eligible(&escape).unwrap());
}

#[test]
fn refresh_roots_picks_up_a_directory_created_after_startup() {
    let directory = TestDirectory::new();
    let fonts = directory.path().join("home/.local/share/fonts");
    let manager = UserFontManager::from_candidates([fonts.clone()]).unwrap();

    assert!(manager.roots().unwrap().is_empty());

    fs::create_dir_all(&fonts).unwrap();
    manager.replace_roots([fonts.clone()]).unwrap();

    assert_eq!(manager.roots().unwrap(), vec![fs::canonicalize(fonts).unwrap()]);
}

#[test]
fn refresh_roots_removes_directories_that_no_longer_exist() {
    let directory = TestDirectory::new();
    let fonts = directory.path().join("fonts");
    fs::create_dir_all(&fonts).unwrap();
    let manager = UserFontManager::from_candidates([fonts.clone()]).unwrap();

    assert_eq!(manager.roots().unwrap().len(), 1);
    fs::remove_dir(&fonts).unwrap();
    manager.replace_roots([fonts]).unwrap();

    assert!(manager.roots().unwrap().is_empty());
}
