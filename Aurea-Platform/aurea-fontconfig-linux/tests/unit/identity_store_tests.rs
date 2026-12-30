// SPDX-License-Identifier: GPL-3.0-or-later
// AureaOS — Linux Fontconfig Backend

use std::{
    fs,
    os::unix::{fs::{symlink, PermissionsExt},},
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

use aurea_font_services::{FontFaceIdRegistry, FontFaceSourceKey};

use crate::identity_store::{FontIdentityStore, FontIdentityStoreError};

static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(1);

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new() -> Self {
        let sequence = NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "aurea-font-identity-{}-{sequence}",
            std::process::id()
        ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn identity_store_round_trip_preserves_ids_and_next_allocation() {
    let directory = TestDirectory::new();
    let path = directory.path().join("font-identities.v1");
    let store = FontIdentityStore::new(&path);

    let alpha = FontFaceSourceKey::new("file:/usr/share/fonts/alpha.ttf", 0).unwrap();
    let beta = FontFaceSourceKey::new("file:/usr/share/fonts/beta.ttc", 2).unwrap();
    let mut original = FontFaceIdRegistry::new();
    let alpha_id = original.resolve(alpha.clone()).unwrap();
    let beta_id = original.resolve(beta.clone()).unwrap();

    store.save(&original).unwrap();
    let mut restored = store.load().unwrap();

    assert_eq!(restored.resolve(alpha).unwrap(), alpha_id);
    assert_eq!(restored.resolve(beta).unwrap(), beta_id);
    let gamma = FontFaceSourceKey::new("file:/usr/share/fonts/gamma.ttf", 0).unwrap();
    assert!(restored.resolve(gamma).unwrap().0 > alpha_id.0.max(beta_id.0));
    assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o077, 0);
}

#[test]
fn identity_store_rejects_malformed_file_without_replacing_it() {
    let directory = TestDirectory::new();
    let path = directory.path().join("font-identities.v1");
    fs::write(&path, "not-a-font-registry\n").unwrap();

    let error = FontIdentityStore::new(&path).load().unwrap_err();
    assert!(matches!(error, FontIdentityStoreError::InvalidFormat));
    assert_eq!(fs::read_to_string(path).unwrap(), "not-a-font-registry\n");
}

#[test]
fn identity_store_rejects_final_symlink() {
    let directory = TestDirectory::new();
    let target = directory.path().join("target");
    let link = directory.path().join("font-identities.v1");
    fs::write(&target, "AUREA-FONT-FACE-REGISTRY\t1\n").unwrap();
    symlink(&target, &link).unwrap();

    let error = FontIdentityStore::new(&link).load().unwrap_err();
    assert!(matches!(error, FontIdentityStoreError::InvalidFormat));
    assert!(link.symlink_metadata().unwrap().file_type().is_symlink());
}
