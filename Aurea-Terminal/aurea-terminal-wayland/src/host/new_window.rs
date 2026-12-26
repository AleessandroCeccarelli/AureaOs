// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

//! Opening another Terminal window: a new process of this executable.

use std::path::{Path, PathBuf};
use std::process::{Child, Command};

/// Start another Terminal in `directory` (the active tab's, when known).
pub fn open(directory: Option<PathBuf>) -> std::io::Result<()> {
    let executable = std::env::current_exe()?;
    let child = spawn(&executable, directory.as_deref())?;
    // Reap the child when it exits; the new window lives on its own.
    std::thread::Builder::new()
        .name("aurea-terminal-window-reaper".into())
        .spawn(move || {
            let mut child = child;
            let _ = child.wait();
        })?;
    Ok(())
}

fn spawn(executable: &Path, directory: Option<&Path>) -> std::io::Result<Child> {
    let mut command = Command::new(executable);
    if let Some(directory) = directory.filter(|path| path.is_dir()) {
        command.current_dir(directory);
    }
    command.spawn()
}
