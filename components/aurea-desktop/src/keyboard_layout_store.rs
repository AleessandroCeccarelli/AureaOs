// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Desktop
// Copyright (C) 2026 Alessandro Ceccarelli

//! Persistent user selection for the session keyboard layout.

use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::PathBuf,
};

use aurea_desktop_api::keyboard::KeyboardLayoutId;

/// Reads and atomically persists the user's keyboard layout preference.
pub struct KeyboardLayoutStore {
    path: PathBuf,
}

impl KeyboardLayoutStore {
    /// Resolves the per-user configuration path.
    pub fn new() -> io::Result<Self> {
        let config_home = match std::env::var_os("XDG_CONFIG_HOME") {
            Some(path) if !path.is_empty() => PathBuf::from(path),
            _ => {
                let home = std::env::var_os("HOME")
                    .filter(|value| !value.is_empty())
                    .ok_or_else(|| {
                        io::Error::new(
                            io::ErrorKind::NotFound,
                            "neither XDG_CONFIG_HOME nor HOME is set",
                        )
                    })?;
                PathBuf::from(home).join(".config")
            }
        };

        Ok(Self {
            path: config_home.join("aureaos").join("keyboard.conf"),
        })
    }

    /// Loads a saved selection. Missing files mean that XKB defaults remain active.
    pub fn load(&self) -> io::Result<Option<KeyboardLayoutId>> {
        let content = match fs::read_to_string(&self.path) {
            Ok(content) => content,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };

        parse_layout(&content).map(Some).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid keyboard layout configuration",
            )
        })
    }

    /// Saves the selected layout using a same-directory atomic rename.
    pub fn save(&self, layout: &KeyboardLayoutId) -> io::Result<()> {
        let parent = self.path.parent().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "keyboard config path has no parent",
            )
        })?;
        fs::create_dir_all(parent)?;

        let temporary = self
            .path
            .with_extension(format!("conf.{}.tmp", std::process::id()));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);

        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }

        let mut file = options.open(&temporary)?;
        let variant = layout.variant().unwrap_or("");
        let result = writeln!(file, "layout={}\nvariant={variant}", layout.layout())
            .and_then(|()| file.sync_all());

        if let Err(error) = result {
            let _ = fs::remove_file(&temporary);
            return Err(error);
        }

        drop(file);
        if let Err(error) = fs::rename(&temporary, &self.path) {
            let _ = fs::remove_file(&temporary);
            return Err(error);
        }

        Ok(())
    }
}

fn parse_layout(content: &str) -> Option<KeyboardLayoutId> {
    let mut layout = None;
    let mut variant = None;

    for line in content.lines() {
        let (key, value) = line.split_once('=')?;
        match key {
            "layout" if layout.is_none() => layout = Some(value.to_owned()),
            "variant" if variant.is_none() => {
                variant = (!value.is_empty()).then(|| value.to_owned());
            }
            _ => return None,
        }
    }

    KeyboardLayoutId::new(layout?, variant)
}


#[cfg(test)]
mod tests {
    use super::{KeyboardLayoutStore, parse_layout};
    use aurea_desktop_api::keyboard::KeyboardLayoutId;
    use std::{fs, path::PathBuf, sync::atomic::{AtomicU64, Ordering}};

    static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);

    struct TestDirectory(PathBuf);

    impl TestDirectory {
        fn new() -> Self {
            let id = NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "aurea-keyboard-store-{}-{id}", std::process::id()
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn parses_layout_with_and_without_variant() {
        let italian = parse_layout("layout=it\nvariant=\n").unwrap();
        assert_eq!(italian.layout(), "it");
        assert_eq!(italian.variant(), None);

        let international = parse_layout("layout=us\nvariant=intl\n").unwrap();
        assert_eq!(international.layout(), "us");
        assert_eq!(international.variant(), Some("intl"));
    }

    #[test]
    fn rejects_missing_duplicate_unknown_and_invalid_fields() {
        assert!(parse_layout("").is_none());
        assert!(parse_layout("variant=intl\n").is_none());
        assert!(parse_layout("layout=us\nlayout=it\n").is_none());
        assert!(parse_layout("layout=us\nunknown=value\n").is_none());
        assert!(parse_layout("layout=us\nvariant=bad variant\n").is_none());
    }

    #[test]
    fn missing_file_keeps_system_xkb_default() {
        let directory = TestDirectory::new();
        let store = KeyboardLayoutStore {
            path: directory.0.join("keyboard.conf"),
        };
        assert_eq!(store.load().unwrap(), None);
    }

    #[test]
    fn saves_and_reloads_layout_and_variant() {
        let directory = TestDirectory::new();
        let path = directory.0.join("aureaos").join("keyboard.conf");
        let store = KeyboardLayoutStore { path };
        let layout = KeyboardLayoutId::new("us", Some("intl".to_owned())).unwrap();

        store.save(&layout).unwrap();
        assert_eq!(store.load().unwrap(), Some(layout));
    }

    #[test]
    fn saved_layout_without_variant_round_trips_as_none() {
        let directory = TestDirectory::new();
        let store = KeyboardLayoutStore {
            path: directory.0.join("keyboard.conf"),
        };
        let layout = KeyboardLayoutId::new("it", None).unwrap();

        store.save(&layout).unwrap();
        assert_eq!(store.load().unwrap(), Some(layout));
    }

    #[test]
    fn malformed_persisted_layout_is_reported_as_invalid_data() {
        let directory = TestDirectory::new();
        let path = directory.0.join("keyboard.conf");
        fs::write(&path, "layout=us\nvariant=bad variant\n").unwrap();
        let store = KeyboardLayoutStore { path };

        assert_eq!(store.load().unwrap_err().kind(), std::io::ErrorKind::InvalidData);
    }
}
