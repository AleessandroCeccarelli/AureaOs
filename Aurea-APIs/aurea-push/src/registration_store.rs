// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Push
// Copyright (C) 2026 Alessandro Ceccarelli

//! Atomic storage of registrations and of the chosen server.

use std::io;
use std::path::{Path, PathBuf};

use crate::registration_file::{parse_registrations, render_registrations};
use crate::registrations::Registrations;
use crate::server::PushServer;

/// Files under one directory (normally `$XDG_STATE_HOME/aureaos/push`).
#[derive(Debug, Clone)]
pub struct RegistrationStore {
    dir: PathBuf,
}

impl RegistrationStore {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// The default location from the XDG environment.
    pub fn from_environment() -> Option<Self> {
        let base = std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))?;
        Some(Self::new(base.join("aureaos/push")))
    }

    fn registrations_path(&self) -> PathBuf {
        self.dir.join("registrations.tsv")
    }

    fn server_path(&self) -> PathBuf {
        self.dir.join("server")
    }

    /// Missing or unreadable files read as empty.
    pub fn load(&self) -> Registrations {
        std::fs::read_to_string(self.registrations_path())
            .map(|text| parse_registrations(&text))
            .unwrap_or_default()
    }

    pub fn save(&self, registrations: &Registrations) -> io::Result<()> {
        write_atomic(
            &self.registrations_path(),
            &render_registrations(registrations),
        )
    }

    /// The user's server, or the default when none is set or it is invalid.
    pub fn load_server(&self) -> PushServer {
        std::fs::read_to_string(self.server_path())
            .ok()
            .and_then(|text| PushServer::parse(&text).ok())
            .unwrap_or_default()
    }

    pub fn save_server(&self, server: &PushServer) -> io::Result<()> {
        write_atomic(&self.server_path(), server.as_str())
    }
}

fn write_atomic(path: &Path, contents: &str) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, contents)?;
    std::fs::rename(&tmp, path)
}
