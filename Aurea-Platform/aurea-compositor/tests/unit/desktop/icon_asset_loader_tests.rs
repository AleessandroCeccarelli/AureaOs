// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/desktop/icon_asset_loader.rs.
use std::{
        fs,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };

    use super::{DesktopIconAssetLoadError, load_desktop_icon_snapshot};
    use crate::desktop::{DesktopIconAssetDescriptor, DesktopIconTextureKey};

    fn temporary_root() -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock")
            .as_nanos();
        std::env::temp_dir().join(format!("aurea-icon-loader-{nonce}"))
    }

    fn descriptor(path: &str) -> DesktopIconAssetDescriptor {
        DesktopIconAssetDescriptor {
            key: DesktopIconTextureKey {
                asset_id: "test:icon",
                revision: 1,
                pixel_size: 1,
            },
            relative_path: path.to_owned(),
        }
    }

    #[test]
    fn bounded_reader_rejects_a_payload_larger_than_the_descriptor() {
        let root = temporary_root();
        fs::create_dir_all(&root).expect("create root");
        let path = root.join("growing.rgba");
        fs::write(&path, [1_u8, 2, 3, 4, 5]).expect("write fixture");

        let result = super::read_asset_bytes(fs::File::open(path).expect("open fixture"), 4);
        assert!(matches!(
            result,
            Err(DesktopIconAssetLoadError::UnexpectedFileLength {
                expected: 4,
                actual: 5
            })
        ));
        fs::remove_dir_all(root).expect("remove root");
    }

    #[test]
    fn bounded_reader_rejects_a_truncated_payload() {
        let root = temporary_root();
        fs::create_dir_all(&root).expect("create root");
        let path = root.join("truncated.rgba");
        fs::write(&path, [1_u8, 2, 3]).expect("write fixture");

        let result = super::read_asset_bytes(fs::File::open(path).expect("open fixture"), 4);
        assert!(matches!(
            result,
            Err(DesktopIconAssetLoadError::UnexpectedFileLength {
                expected: 4,
                actual: 3
            })
        ));
        fs::remove_dir_all(root).expect("remove root");
    }

    #[test]
    fn loads_only_an_exact_rgba8_payload() {
        let root = temporary_root();
        fs::create_dir_all(&root).expect("create root");
        fs::write(root.join("icon.rgba"), [1_u8, 2, 3, 4]).expect("write asset");

        let loaded = load_desktop_icon_snapshot(&root, &descriptor("icon.rgba"));
        assert!(loaded.is_ok());

        fs::remove_dir_all(root).expect("remove root");
    }

    #[test]
    fn rejects_parent_traversal_before_filesystem_access() {
        let root = temporary_root();
        fs::create_dir_all(&root).expect("create root");

        let result = load_desktop_icon_snapshot(&root, &descriptor("../icon.rgba"));
        assert!(matches!(
            result,
            Err(DesktopIconAssetLoadError::InvalidRelativePath)
        ));

        fs::remove_dir_all(root).expect("remove root");
    }

    #[test]
    fn rejects_files_larger_or_smaller_than_the_descriptor() {
        let root = temporary_root();
        fs::create_dir_all(&root).expect("create root");
        fs::write(root.join("icon.rgba"), [1_u8, 2, 3, 4, 5]).expect("write asset");

        let result = load_desktop_icon_snapshot(&root, &descriptor("icon.rgba"));
        assert!(matches!(
            result,
            Err(DesktopIconAssetLoadError::UnexpectedFileLength {
                expected: 4,
                actual: 5
            })
        ));

        fs::remove_dir_all(root).expect("remove root");
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinks_that_escape_the_asset_root() {
        use std::os::unix::fs::symlink;

        let root = temporary_root();
        let outside = temporary_root();
        fs::create_dir_all(&root).expect("create root");
        fs::create_dir_all(&outside).expect("create outside");
        fs::write(outside.join("icon.rgba"), [1_u8, 2, 3, 4]).expect("write outside asset");
        symlink(outside.join("icon.rgba"), root.join("icon.rgba")).expect("create symlink");

        let result = load_desktop_icon_snapshot(&root, &descriptor("icon.rgba"));
        assert!(matches!(
            result,
            Err(DesktopIconAssetLoadError::AssetOutsideRoot)
        ));

        fs::remove_dir_all(root).expect("remove root");
        fs::remove_dir_all(outside).expect("remove outside");
    }
