// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Atomic persistence for the user's active keyboard layout.

use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::PathBuf,
};
use aurea_desktop_api::input::keyboard::KeyboardLayoutId;

/// Stores the explicit keyboard layout in the per-user AureaOS configuration.
pub struct KeyboardLayoutStore {
    path: PathBuf,
}

impl KeyboardLayoutStore {
    pub fn new() -> io::Result<Self> {
        let config_home = match std::env::var_os("XDG_CONFIG_HOME") {
            Some(path) if !path.is_empty() => PathBuf::from(path),
            _ => {
                let home = std::env::var_os("HOME").filter(|value| !value.is_empty()).ok_or_else(|| {
                    io::Error::new(io::ErrorKind::NotFound, "neither XDG_CONFIG_HOME nor HOME is set")
                })?;
                PathBuf::from(home).join(".config")
            }
        };
        Ok(Self { path: config_home.join("aureaos").join("keyboard.conf") })
    }

    pub fn save(&self, layout: &KeyboardLayoutId) -> io::Result<()> {
        let parent = self.path.parent().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "keyboard config path has no parent"))?;
        fs::create_dir_all(parent)?;
        let temporary = self.path.with_extension(format!("conf.{}.tmp", std::process::id()));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temporary)?;
        let variant = layout.variant().unwrap_or("");
        let result = writeln!(file, "layout={}\nvariant={variant}", layout.layout()).and_then(|()| file.sync_all());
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
