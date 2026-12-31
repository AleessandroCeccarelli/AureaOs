// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — App Window (Wayland)
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{
    path::PathBuf,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

/// A `weston` that draws nowhere, on a private socket and runtime directory.
pub struct Headless {
    child: Child,
    pub runtime_dir: PathBuf,
    pub socket: &'static str,
}

impl Headless {
    /// `None` when `weston` is missing or does not come up.
    pub fn start() -> Option<Self> {
        let runtime_dir =
            std::env::temp_dir().join(format!("aurea-app-window-{}", std::process::id()));
        std::fs::create_dir_all(&runtime_dir).ok()?;
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&runtime_dir, std::fs::Permissions::from_mode(0o700)).ok()?;
        let socket = "aurea-test";
        let child = Command::new("weston")
            .args([
                "--backend=headless",
                "--renderer=noop",
                "--no-config",
                "--width=800",
                "--height=600",
            ])
            .arg(format!("--socket={socket}"))
            .env("XDG_RUNTIME_DIR", &runtime_dir)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let mut headless = Self {
            child,
            runtime_dir,
            socket,
        };
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline {
            if headless.runtime_dir.join(socket).exists() {
                return Some(headless);
            }
            if headless.child.try_wait().ok()?.is_some() {
                return None;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        None
    }
}

impl Drop for Headless {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.runtime_dir);
    }
}
