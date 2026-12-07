    use super::{IccProfileStore, ProfileStoreError};
    use crate::{IccProfileFingerprint, MAX_PROFILE_SIZE};
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };

    static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);

    struct TestDirectory(PathBuf);

    impl TestDirectory {
        fn new() -> Self {
            let sequence = NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "aurea-icc-store-test-{}-{sequence}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&path);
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

    fn valid_profile(marker: u8) -> Vec<u8> {
        let mut bytes = vec![0_u8; 132];
        bytes[0..4].copy_from_slice(&132_u32.to_be_bytes());
        bytes[8..12].copy_from_slice(&[4, 0x30, 0, 0]);
        bytes[12..16].copy_from_slice(b"mntr");
        bytes[16..20].copy_from_slice(b"RGB ");
        bytes[20..24].copy_from_slice(b"XYZ ");
        bytes[36..40].copy_from_slice(b"acsp");
        bytes[48] = marker;
        bytes
    }

    #[test]
    fn stores_and_reads_exact_profile_bytes() {
        let directory = TestDirectory::new();
        let store = IccProfileStore::open(directory.path()).unwrap();
        let bytes = valid_profile(1);
        let stored = store.store(&bytes).unwrap();

        assert_eq!(store.read_bytes(&stored.fingerprint).unwrap(), bytes);
        assert_eq!(store.load(&stored.fingerprint).unwrap(), stored);
    }

    #[test]
    fn identical_content_is_deduplicated() {
        let directory = TestDirectory::new();
        let store = IccProfileStore::open(directory.path()).unwrap();
        let bytes = valid_profile(2);

        let first = store.store(&bytes).unwrap();
        let second = store.store(&bytes).unwrap();

        assert_eq!(first, second);
        assert_eq!(
            fs::read(directory.path().join(format!("{}.icc", first.fingerprint.to_hex()))).unwrap(),
            bytes
        );
    }

    #[test]
    fn distinct_content_receives_distinct_fingerprints() {
        let directory = TestDirectory::new();
        let store = IccProfileStore::open(directory.path()).unwrap();

        let first = store.store(&valid_profile(3)).unwrap();
        let second = store.store(&valid_profile(4)).unwrap();

        assert_ne!(first.fingerprint, second.fingerprint);
    }

    #[test]
    fn rejects_invalid_and_oversized_profile_payloads() {
        let directory = TestDirectory::new();
        let store = IccProfileStore::open(directory.path()).unwrap();

        assert!(matches!(store.store(b"not an ICC profile"), Err(ProfileStoreError::InvalidProfile)));
        assert!(matches!(
            store.store(&vec![0_u8; MAX_PROFILE_SIZE + 1]),
            Err(ProfileStoreError::ProfileTooLarge)
        ));
    }

    #[test]
    fn detects_content_tampering_after_storage() {
        let directory = TestDirectory::new();
        let store = IccProfileStore::open(directory.path()).unwrap();
        let stored = store.store(&valid_profile(5)).unwrap();
        let path = directory.path().join(format!("{}.icc", stored.fingerprint.to_hex()));
        fs::write(path, valid_profile(6)).unwrap();

        assert!(matches!(
            store.read_bytes(&stored.fingerprint),
            Err(ProfileStoreError::InvalidProfile)
        ));
    }

    #[test]
    fn reports_missing_fingerprints_without_creating_files() {
        let directory = TestDirectory::new();
        let store = IccProfileStore::open(directory.path()).unwrap();
        let missing = IccProfileFingerprint::from_bytes(b"unknown profile");

        assert!(matches!(store.load(&missing), Err(ProfileStoreError::ProfileNotFound)));
        assert!(matches!(store.remove(&missing), Err(ProfileStoreError::ProfileNotFound)));
    }

    #[test]
    fn removes_only_the_requested_profile() {
        let directory = TestDirectory::new();
        let store = IccProfileStore::open(directory.path()).unwrap();
        let first = store.store(&valid_profile(7)).unwrap();
        let second = store.store(&valid_profile(8)).unwrap();

        store.remove(&first.fingerprint).unwrap();

        assert!(matches!(store.read_bytes(&first.fingerprint), Err(ProfileStoreError::ProfileNotFound)));
        assert_eq!(store.read_bytes(&second.fingerprint).unwrap(), valid_profile(8));
    }

    #[cfg(unix)]
    #[test]
    fn rejects_a_symlink_as_the_storage_root() {
        use std::os::unix::fs::symlink;

        let directory = TestDirectory::new();
        let target = directory.path().join("target");
        let link = directory.path().join("link");
        fs::create_dir(&target).unwrap();
        symlink(&target, &link).unwrap();

        assert!(matches!(IccProfileStore::open(&link), Err(ProfileStoreError::UnsafeStorageEntry)));
    }

    #[cfg(unix)]
    #[test]
    fn refuses_to_read_a_symlink_instead_of_a_profile_file() {
        use std::os::unix::fs::symlink;

        let directory = TestDirectory::new();
        let store = IccProfileStore::open(directory.path()).unwrap();
        let bytes = valid_profile(9);
        let fingerprint = crate::fingerprint_profile(&bytes).unwrap();
        let destination = directory.path().join(format!("{}.icc", fingerprint.to_hex()));
        let external = directory.path().join("external.icc");
        fs::write(&external, &bytes).unwrap();
        symlink(&external, &destination).unwrap();

        assert!(matches!(
            store.read_bytes(&fingerprint),
            Err(ProfileStoreError::UnsafeStorageEntry)
        ));
    }