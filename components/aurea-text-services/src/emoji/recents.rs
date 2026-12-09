// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Text Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded, atomically persisted recent emoji state shared by all clients.

use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::PathBuf,
    sync::{Arc, Mutex},
};

const MAX_RECENTS: usize = 24;
const FILE_NAME: &str = "emoji-recents.txt";

#[derive(Clone)]
pub struct EmojiRecents {
    inner: Arc<Mutex<EmojiRecentsState>>,
}

struct EmojiRecentsState {
    path: PathBuf,
    entries: Vec<String>,
}

impl Default for EmojiRecents {
    fn default() -> Self {
        Self::load()
    }
}

impl EmojiRecents {
    /// Loads the single shared recent-use store.
    pub fn load() -> Self {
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
        Self {
            inner: Arc::new(Mutex::new(EmojiRecentsState { path, entries })),
        }
    }

    /// Returns an owned, consistent snapshot.
    pub fn snapshot(&self) -> Vec<String> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .entries
            .clone()
    }

    /// Moves a known catalog glyph to the front and atomically persists it.
    pub fn record(&self, glyph: &str) -> io::Result<()> {
        if !aurea_desktop_api::emoji::EMOJI_CATALOG
            .iter()
            .any(|entry| entry.glyph == glyph)
        {
            return Ok(());
        }
        let mut state = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.entries.retain(|entry| entry != glyph);
        state.entries.insert(0, glyph.to_owned());
        state.entries.truncate(MAX_RECENTS);
        persist(&state)
    }
}

fn persist(state: &EmojiRecentsState) -> io::Result<()> {
    let parent = state.path.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "emoji history path has no parent",
        )
    })?;
    fs::create_dir_all(parent)?;
    let temporary = state
        .path
        .with_extension(format!("tmp-{}", std::process::id()));
    let mut options = OpenOptions::new();
    options.create(true).truncate(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&temporary)?;
    for glyph in &state.entries {
        writeln!(file, "{glyph}")?;
    }
    file.sync_all()?;
    drop(file);
    fs::rename(&temporary, &state.path)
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
