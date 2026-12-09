// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Small, bounded local history for the Emoji Picker.

use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::PathBuf,
};

const MAX_RECENTS: usize = 24;
const FILE_NAME: &str = "emoji-recents.txt";

/// Persists recently inserted emoji in the user's local AureaOS configuration.
#[derive(Debug, Clone)]
pub(crate) struct EmojiRecentsStore {
    path: PathBuf,
    entries: Vec<String>,
}

impl EmojiRecentsStore {
    pub(crate) fn load() -> Self {
        let path = config_directory().join(FILE_NAME);
        let entries = fs::read_to_string(&path)
            .ok()
            .map(|contents| {
                contents
                    .lines()
                    .filter(|glyph| {
                        aurea_desktop_api::emoji::EMOJI_CATALOG
                            .iter()
                            .any(|entry| entry.glyph == *glyph)
                    })
                    .map(str::to_owned)
                    .fold(Vec::new(), |mut entries, glyph| {
                        if !entries.contains(&glyph) && entries.len() < MAX_RECENTS {
                            entries.push(glyph);
                        }
                        entries
                    })
            })
            .unwrap_or_default();
        Self { path, entries }
    }

    /// Returns most-recently-used emoji first.
    pub(crate) fn entries(&self) -> &[String] {
        &self.entries
    }

    /// Moves a known catalog glyph to the front and atomically persists it.
    pub(crate) fn record(&mut self, glyph: &str) -> io::Result<()> {
        if !aurea_desktop_api::emoji::EMOJI_CATALOG
            .iter()
            .any(|entry| entry.glyph == glyph)
        {
            return Ok(());
        }
        self.entries.retain(|entry| entry != glyph);
        self.entries.insert(0, glyph.to_owned());
        self.entries.truncate(MAX_RECENTS);
        self.persist()
    }

    fn persist(&self) -> io::Result<()> {
        let parent = self.path.parent().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "emoji history path has no parent")
        })?;
        fs::create_dir_all(parent)?;
        let temporary = self.path.with_extension(format!("tmp-{}", std::process::id()));
        let mut options = OpenOptions::new();
        options.create(true).truncate(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temporary)?;
        for glyph in &self.entries {
            writeln!(file, "{glyph}")?;
        }
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, &self.path)
    }
}

fn config_directory() -> PathBuf {
    if let Some(path) = std::env::var_os("XDG_CONFIG_HOME").filter(|value| !value.is_empty()) {
        return PathBuf::from(path).join("aureaos");
    }
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".config")
        .join("aureaos")
}
