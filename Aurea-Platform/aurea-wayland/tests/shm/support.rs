// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

use std::fs::File;
use std::io::Write;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use wayland_server::{Display, backend::ClientData};

use aurea_wayland::WaylandClientId;

struct NoData;
impl ClientData for NoData {}

/// `count` distinct, genuine client identities. They come from one display:
/// identities from different displays can compare equal.
pub fn clients(count: usize) -> Vec<WaylandClientId> {
    let display = Display::<()>::new().unwrap();
    (0..count)
        .map(|_| {
            let (server_side, _client_side) = UnixStream::pair().unwrap();
            let client = display
                .handle()
                .insert_client(server_side, Arc::new(NoData))
                .unwrap();
            WaylandClientId::from_client(&client)
        })
        .collect()
}

/// One genuine client identity.
pub fn client_id() -> WaylandClientId {
    clients(1).remove(0)
}

static NEXT: AtomicU32 = AtomicU32::new(0);

/// A temporary file holding `bytes`, as the descriptor a client would send.
/// The path is removed immediately; the descriptor keeps the file alive.
pub fn pool_fd(bytes: &[u8]) -> (OwnedFd, File) {
    let path = std::env::temp_dir().join(format!(
        "aurea-shm-test-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&path)
        .unwrap();
    std::fs::remove_file(&path).unwrap();
    file.write_all(bytes).unwrap();
    let handle = file.try_clone().unwrap();
    (OwnedFd::from(file), handle)
}
