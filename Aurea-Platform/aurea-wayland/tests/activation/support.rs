// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Genuine client identities and token records for the activation tests.

use std::{os::unix::net::UnixStream, sync::Arc, time::Instant};

use aurea_wayland::{ActivationOrigin, ActivationTokenRecord, WaylandClientId};
use wayland_server::{Display, backend::ClientData};

struct NoData;
impl ClientData for NoData {}

/// `count` distinct client identities, all from one display (identities from
/// different displays can compare equal).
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

pub fn record(origin: ActivationOrigin, trusted: bool) -> ActivationTokenRecord {
    ActivationTokenRecord {
        origin,
        app_id: Some("org.aurea.Terminal".to_owned()),
        origin_surface: None,
        trusted,
        issued_at: Instant::now(),
    }
}
